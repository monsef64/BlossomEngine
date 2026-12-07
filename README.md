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
- **realtime lighting and shadows** (see below)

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

## Realtime lighting & shadows

`src/world/lighting.js` implements a `LightingRig`:

| Feature | Notes |
| --- | --- |
| Procedural sky | three.js `Sky` (Preetham atmospheric scattering), sun-synced |
| Sun light | Directional light with a 2048² shadow map, **re-rendered every frame** |
| Shadow fitting | the ortho shadow frustum is refit to the world bounds so texels stay dense; light position snapped to texel increments to avoid shimmer |
| Environment lighting | HDR env map baked from the sky with `PMREMGenerator` (throttled, rebaked as the sun moves) for PBR reflections/ambient |
| Ambient | hemisphere light blended by sun elevation, sky/ground tints, ground bounce light |
| Extra shadow casters | runtime `addPointLight()` / `addSpotLight()` — a point lamp and a sweeping spot light both cast shadows |
| Time of day | 0–24 h slider with Dawn / Noon / Dusk / Night presets, or an animated cycle (2 min per day) |
| Shadow quality | Off / Low (512²) / Medium (1024²) / High (2048², PCFSoft) switchable at runtime |

Sun colour and intensity blend from warm sunrise to white noon; scene fog/background
follow the horizon so the grid fades into the sky. Toggle the panel (top right) to see
all of it live.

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
src/world/scene.js    60x60 grid, box, props, ground
src/world/lighting.js realtime sky, sun, shadow rig, runtime lights
src/errors.js         on-screen runtime error overlay
src/camera/freecam.js pointer-locked freecam controller
src/styles.css        HUD styling
```
