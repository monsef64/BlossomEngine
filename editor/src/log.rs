//! Console mirror of `tracing` output.
//!
//! The binary installs a tiny `tracing_subscriber::Layer` that forwards every event to
//! [`push`]. The UI drains [`ConsoleLogs`] each frame.

use bevy::prelude::*;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many entries the console keeps around.
const MAX_ENTRIES: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl Severity {
    pub fn label(&self) -> &'static str {
        match self {
            Severity::Error => "ERROR",
            Severity::Warn => "WARN",
            Severity::Info => "INFO",
            Severity::Debug => "DEBUG",
            Severity::Trace => "TRACE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub severity: Severity,
    pub target: String,
    pub message: String,
    pub timestamp: String,
    pub repeat: u32,
}

static PENDING: Mutex<Vec<ConsoleEntry>> = Mutex::new(Vec::new());

fn now_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!(
        "{:02}:{:02}:{:02}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60
    )
}

/// Called from the tracing layer installed in `main.rs`.
pub fn push(level: tracing::Level, target: &str, message: &str) {
    let severity = match level {
        tracing::Level::ERROR => Severity::Error,
        tracing::Level::WARN => Severity::Warn,
        tracing::Level::INFO => Severity::Info,
        tracing::Level::DEBUG => Severity::Debug,
        tracing::Level::TRACE => Severity::Trace,
    };
    // Trim the noisy module path to the leaf crate name.
    let target = target.split("::").next().unwrap_or(target).to_string();
    if let Ok(mut queue) = PENDING.lock() {
        if queue.len() >= 512 {
            queue.remove(0);
        }
        queue.push(ConsoleEntry {
            severity,
            target,
            message: message.to_string(),
            timestamp: now_hms(),
            repeat: 1,
        });
    }
}

/// Drains entries recorded outside of the ECS into the Bevy resource.
pub fn drain_logs(mut logs: ResMut<ConsoleLogs>) {
    let Ok(mut queue) = PENDING.lock() else {
        return;
    };
    if queue.is_empty() {
        return;
    }
    for entry in queue.drain(..) {
        logs.push(entry);
    }
}

/// The console buffer shown in the bottom panel.
#[derive(Resource)]
pub struct ConsoleLogs {
    pub entries: Vec<ConsoleEntry>,
    /// Entries added since the UI last looked, used for the "new logs" badge.
    pub unread: usize,
    pub filter: String,
    pub show_info: bool,
    pub show_warn: bool,
    pub show_error: bool,
}

impl Default for ConsoleLogs {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            unread: 0,
            filter: String::new(),
            show_info: true,
            show_warn: true,
            show_error: true,
        }
    }
}

impl ConsoleLogs {
    pub fn push(&mut self, entry: ConsoleEntry) {
        // Collapse consecutive duplicates into an "x N" counter like most consoles do.
        if let Some(last) = self.entries.last_mut() {
            if last.message == entry.message && last.severity == entry.severity {
                last.repeat += 1;
                last.timestamp = entry.timestamp;
                return;
            }
        }
        self.entries.push(entry);
        self.unread += 1;
        if self.entries.len() > MAX_ENTRIES {
            self.entries.remove(0);
        }
    }

    /// Editor-authored console lines (not from tracing).
    pub fn info(&mut self, message: impl Into<String>) {
        self.push(ConsoleEntry {
            severity: Severity::Info,
            target: "editor".into(),
            message: message.into(),
            timestamp: now_hms(),
            repeat: 1,
        });
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.unread = 0;
    }

    pub fn matches_filters(&self, entry: &ConsoleEntry) -> bool {
        let sev_ok = match entry.severity {
            Severity::Error => self.show_error,
            Severity::Warn => self.show_warn,
            _ => self.show_info,
        };
        if !sev_ok {
            return false;
        }
        if self.filter.is_empty() {
            return true;
        }
        let needle = self.filter.to_lowercase();
        entry.message.to_lowercase().contains(&needle)
            || entry.target.to_lowercase().contains(&needle)
    }

    pub fn error_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.severity == Severity::Error)
            .count()
    }

    pub fn warn_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.severity == Severity::Warn)
            .count()
    }
}
