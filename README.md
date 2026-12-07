# BlossomEngine

Blossom Engine is a lightweight 2D/3D game engine for building colorful, responsive games.
It combines flexible 2D tools with real-time 3D rendering, giving creators one simple
workspace to bring their ideas to life.

## Demo scene

The current scene is the base playground for the engine:

- a **60 × 60 unit grid** (`GridHelper`, one cell per unit) with a highlighted border
- a **box** standing at the world origin with soft shadows
- a **camera looking at the box** using orbit controls
- **freecam mode** toggled with <kbd>F</kbd> — the mouse is captured with Pointer Lock
  for first-person look, plus a drag-to-look fallback when pointer lock is unavailable

## Controls

| Input | Orbit view (default) | Freecam (press <kbd>F</kbd>) |
| --- | --- | --- |
| Left mouse | orbit around the box | captured mouse look |
| Right mouse | pan | — |
| Wheel | zoom | — |
| <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> | — | fly / strafe |
| <kbd>Space</kbd> / <kbd>C</kbd> | — | move up / down |
| <kbd>Shift</kbd> | — | speed boost |
| <kbd>F</kbd> | enter freecam | back to orbit |
| <kbd>Esc</kbd> | — | release mouse / exit freecam |

## Getting started

```bash
npm install
npm run dev      # dev server on http://localhost:5173
npm run build    # production build into dist/
npm run preview  # serve the production build
```

## Project layout

```
index.html            canvas + HUD
src/main.js           renderer, cameras, mode switching, loop
src/world/scene.js    lighting, 60x60 grid, border, box
src/camera/freecam.js pointer-locked freecam controller
src/styles.css        HUD styling
```
