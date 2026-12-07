# BlossomEngine

Blossom Engine is a lightweight 2D/3D game engine for building colorful, responsive games.
It combines flexible 2D tools with real-time 3D rendering, giving creators one simple
workspace to bring their ideas to life.

The engine runs on **[raylib 5.5](https://www.raylib.com/) compiled to WebAssembly**, so the
same C-grade renderer runs in the browser. (The earlier three.js prototype was replaced.)

## Demo scene

- a **60 × 60 unit grid** (1 cell = 1 unit) with a highlighted border and distance-based line thinning
- a **box** spinning at the origin, lit per-face by the sun
- a **camera looking at the box** (orbit controls by default)
- **freecam** toggled with <kbd>F</kbd> — the mouse is captured with Pointer Lock directly on the
  raylib canvas (native `requestPointerLock`), with a drag-to-look fallback when blocked
- **realtime lighting and shadows** — see below

Everything is drawn with raylib: `DrawRectangleGradientV`/`DrawCircle` for the sky and sun,
`DrawLine3D` for the grid, `DrawTriangle3D` for lit faces, `DrawPlane`/`DrawSphereEx`/`DrawLine3D`
for ground, props and cast shadows.

## Realtime lighting & shadows

raylib 5.5's wasm build does not expose `rlgl`, so there is no render-to-texture shadow pass
available. Instead the engine uses **real-time projected shadows**:

| Feature | How |
| --- | --- |
| Sun | direction + colour + intensity derived from the time of day, updated every frame |
| Sky | vertical gradient + drifts of stars at night + a sun disc projected through the camera |
| Face shading | per-face lambert with a warm/neutral sun, sky ambient and ground bounce, plus a specular term for metal-ish props |
| Cast shadows | each shape's silhouette (convex hull of its corners) is projected along the sun onto the ground every frame; spheres use a projected silhouette ring, and every shape gets a contact-shadow blob |
| Time of day | 0–24 h slider, Dawn / Noon / Dusk / Night presets, or an animated day/night cycle (2.5 min per day) |
| Shadow detail | Off / Low / Medium / High — controls grid line thinning and whether shadows draw |

Shadows stretch, slide and shorten as the sun moves, and vanish at night when the sun drops
below the horizon — all recomputed each frame, no baked textures.

## Controls

| Input | Orbit view (default) | Freecam (press <kbd>F</kbd>) |
| --- | --- | --- |
| Left mouse drag | orbit around the box | captured mouse look |
| Wheel | zoom | — |
| <kbd>F</kbd> | enter freecam | back to orbit |
| <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> | — | fly / strafe |
| <kbd>Space</kbd> / <kbd>C</kbd> | — | up / down |
| <kbd>Shift</kbd> | — | speed boost |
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
index.html                  raylib canvas + DOM HUD
src/main.js                 raylib boot, frame loop, HUD wiring
src/scene.js                grid, hero box, props, silhouette projection + convex hull
src/lighting.js             sun model, sky colours, per-face shading, time of day
src/renderer.js             raylib draw calls: sky, grid, shapes, projected shadows
src/cameras.js              orbit + pointer-locked freecam rig
src/math.js                 vector helpers, sun direction, colour mixing
src/vendor/raylib/          raylib 5.5 wasm build + JS bindings (MIT, license included)
```
