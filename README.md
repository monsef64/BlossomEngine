# ❀ BlossomEngine

A **game engine editor** built on [Bevy](https://bevy.org) with an
[egui](https://github.com/emilk/egui) interface — a desktop app in the spirit of Unity and
Godot: scene hierarchy, inspector, 3D viewport with transform gizmos, asset browser,
console and play controls.

> The editor is a native Rust application (Bevy 0.16 + `bevy_egui` 0.36). It is not a
> browser app; build and run it with Cargo.

## Quick start

```bash
# System packages (Linux, Debian/Ubuntu)
sudo apt install libasound2-dev libudev-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev

# Run the editor (from the repository root)
cargo run

# …or from the editor crate
cd editor && cargo run
```

The first build compiles Bevy and takes a few minutes. After that, start-up is instant.

Release build:

```bash
cargo build --release -p blossom-editor
```

## What's in it

```
┌──────────────────────────── menu bar ────────────────────────────────┐
│ File · Edit · Create · View · Tools · Help        scene · fps · mode │
├──────────────────────────────────────────────────────────────────────┤
│ toolbar: tools · snap · grid · frame · play/stop · fly · theme        │
├──────────────┬──────────────────────────────────────┬────────────────┤
│ Hierarchy    │                                      │ Inspector      │
│ Assets       │           3D viewport                │  components    │
│              │        (orbit / fly camera)          │  World settings│
├──────────────┴──────────────────────────────────────┴────────────────┤
│ Console: errors · warnings · info · filter · copy                     │
├──────────────────────────────────────────────────────────────────────┤
│ status bar: tool · snapping · selection · cursor · scene             │
└──────────────────────────────────────────────────────────────────────┘
```

* **Menu bar** — file open/save, undo/redo, create meshes/lights/cameras, view toggles,
  themes and help.
* **Hierarchy** — searchable scene tree with inline rename (double-click), drag-and-drop
  reparenting, per-entity visibility and a context menu (frame, duplicate, delete).
* **Assets** — saved scenes, material presets, primitive prefabs and lights; click to spawn.
* **Inspector** — generated from Bevy's reflection registry: *any* component registered with
  `#[derive(Reflect)] #[reflect(Component)]` gets editable fields, plus hand-written widgets
  for `Transform`, procedural shapes, materials, lights, cameras and visibility.
* **Viewport** — the Bevy render target sits behind the egui layer. Click to select,
  orbit with right-drag, pan with middle-drag, zoom with the wheel, fly mode with WASD.
* **Viewport gizmos** — axis arrows/rings/handles drawn with `bevy_gizmos`, with axis
  snapping, a world grid, an axis compass and a top-down minimap.
* **Play controls** — Play / Pause / Stop switch the editor between editing and running modes.
* **Console** — a live mirror of `tracing` output with severity filters, search and copy.
* **World settings** — sky color, ambient light, camera FOV, overlays and snapping values.
* **Scenes** — saved as readable RON (`*.blossom`) into `editor/assets/scenes/`. Every
  reflected component is written and restored, so unknown/plugin components round-trip.

## Controls

| Action | Key |
| --- | --- |
| Select / Move / Rotate / Scale tool | `Q` `W` `E` `R` |
| Frame selection | `F` |
| Toggle grid | `G` |
| Toggle snapping | `X` |
| Orbit / pan / zoom | right-drag / middle-drag / wheel |
| Move camera | `WASD` in fly mode, or with `Alt` held |
| Duplicate / copy / paste / delete | `Ctrl+D` / `Ctrl+C` / `Ctrl+V` / `Del` |
| Undo / redo | `Ctrl+Z` / `Ctrl+Shift+Z` |
| Save / save as / new scene | `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+N` |
| Play / stop playback | `Space` or `F5` |
| Toggle fly / orbit camera | toolbar button (✈) |

## Project layout

```
Cargo.toml                 workspace (default member: editor)
editor/
  Cargo.toml               blossom-editor: lib blossom_editor + bin blossom-editor
  assets/scenes/           saved scenes (*.blossom)
  src/
    main.rs                window + bevy_egui + console log layer
    lib.rs                 EditorPlugin: resources, schedules, startup scene
    core.rs                tool/play mode state and selection
    scene.rs               hierarchy mirror, reparenting, focusing
    camera.rs              orbit/fly rig, viewport rect, screen rays
    entities.rs            procedural meshes, material presets, starter scene
    gizmo_tools.rs         transform gizmos, grid, drag math
    inspector.rs           reflection-driven component editors
    persistence.rs         RON scene save/load, clipboard, settings
    editor.rs              commands, undo stack, shortcuts
    ui/                    egui shell: menu, toolbar, outliner, panels, viewport, console
    assets.rs / theme.rs / world.rs / minimap.rs / console.rs / registry.rs / log.rs
```

## Writing components for the editor

```rust
#[derive(Component, Reflect)]
#[reflect(Component, Default)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}
```

Register the type with `app.register_type::<Health>()` and it shows up in the inspector,
can be added from the *Add component* menu, and is saved with the scene.

## Legacy web prototype

The repository previously contained a small Vite/Three.js prototype
(`index.html`, `src/`, `package.json`). It is kept for reference; the editor is the Rust
project described above.

```bash
npm install && npm run dev   # legacy prototype, not the editor
```

## License

MIT — see [LICENSE](LICENSE).

## Contributing / notes

* `cargo fmt` and `cargo clippy -p blossom-editor` keep the crate tidy.
* `editor/src/lib.rs` wires everything in one `EditorPlugin`; the egui shell lives behind
  the `ui` module and is the only part that needs `bevy_egui`.
* The inspector never hard-codes editor components: it walks
  `AppTypeRegistry`, so plugin components get an editor for free. Add a `match` arm in
  `inspector::draw_component` only when a component deserves a richer widget.
* Scene files store components through `TypedReflectSerializer`; handles, hierarchy and
  editor-only markers are skipped and rebuilt on load (`persistence::rebuild_render_components`).
* Editing commands (spawn, delete, duplicate, paste, undo/redo, renames, gizmo drags) are
  refused while playback is running, and the Create/Edit menus plus the outliner's Create
  button are disabled, so a running scene can't be edited out from under itself.
* Every mutating command pushes a `SnapshotSave` first; gizmo drags do the same when the
  drag starts, so one drag is one undo step.
* `.github/workflows/ci.yml` is Linux x86_64 only (`ubuntu-24.04`, target
  `x86_64-unknown-linux-gnu`): it installs the Bevy system libraries, runs
  `cargo build --all-targets` and `cargo clippy --all-targets`, then uploads the
  `blossom-editor` binary as `blossom-editor-linux-x86_64`. `cargo fmt --check` is
  reported as a warning and never fails the build. Run build + clippy locally before
  opening a pull request.
