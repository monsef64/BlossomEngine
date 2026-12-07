# Editor assets

| Path | Contents |
| --- | --- |
| `scenes/` | Saved scenes (`*.blossom`, RON) |
| `editor_settings.json` | Window/panel/theme state, written at runtime (git-ignored) |

Materials are generated procedurally at start-up from the presets in
`src/entities.rs`, so this folder stays small.
