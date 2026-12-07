//! Console specifics that aren't pure UI: the log counter used for badges.

use bevy::prelude::*;

use crate::log::ConsoleLogs;

/// Marks entries as seen so the "new logs" badge can reset.
pub fn mark_seen(logs: &mut ConsoleLogs) {
    logs.unread = 0;
}

/// Resource used by the status bar to show an error counter.
#[derive(Resource, Default)]
pub struct ConsoleSummary {
    pub errors: usize,
    pub warnings: usize,
    pub entries: usize,
}

/// Keeps [`ConsoleSummary`] in sync with the console buffer.
pub fn sync_summary(logs: Res<ConsoleLogs>, mut summary: ResMut<ConsoleSummary>) {
    if !logs.is_changed() {
        return;
    }
    summary.errors = logs.error_count();
    summary.warnings = logs.warn_count();
    summary.entries = logs.entries.len();
}
