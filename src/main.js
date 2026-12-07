import { raylib_run } from './vendor/raylib/raylib.js';
// Vite resolves this to a hashed asset in the build, so the wasm loads from any
// host or sub-path instead of raylib's hardcoded /raylib/raylib.wasm.
import raylibWasmUrl from './vendor/raylib/raylib.wasm?url';
import { buildScene, rotateCornersY, GRID_SIZE } from './scene.js';
import { LightingRig } from './lighting.js';
import { Renderer } from './renderer.js';
import { CameraRig } from './cameras.js';
import { formatHours, sunElevation } from './math.js';
import './styles.css';

const canvas = document.getElementById('viewport');

// HUD elements (native DOM, drawn on top of the raylib canvas).
const ui = {
  loading: document.getElementById('loading'),
  modeLabel: document.getElementById('modeLabel'),
  clock: document.getElementById('clock'),
  sunLabel: document.getElementById('sunLabel'),
  positionLabel: document.getElementById('positionLabel'),
  crosshair: document.getElementById('crosshair'),
  capture: document.getElementById('capture'),
  freeHelp: document.getElementById('freeHelp'),
  orbitHelp: document.getElementById('orbitHelp'),
  fps: document.getElementById('fps'),
  tod: document.getElementById('tod'),
  autoCycle: document.getElementById('autoCycle'),
  shadows: document.getElementById('shadows'),
  quality: document.getElementById('quality'),
  qualityValue: document.getElementById('qualityValue'),
  warning: document.getElementById('warning'),
};

const scene = buildScene();
const lighting = new LightingRig();
const renderer = new Renderer(scene, lighting);
const rig = new CameraRig(canvas);

let activeCamera = null; // raylib Camera3D
let qualityIndex = 3;
const QUALITIES = ['off', 'low', 'medium', 'high'];

// ---------------------------------------------------------------------------
// HUD / UI wiring
// ---------------------------------------------------------------------------
function formatDegrees(deg) {
  const dirs = ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'];
  return `${dirs[Math.round(((deg % 360) / 360) * 8) % 8]} ${Math.round(deg)}°`;
}

function syncPanel() {
  const hours = lighting.timeOfDay * 24;
  ui.tod.value = hours.toFixed(2);
  ui.clock.textContent = formatHours(hours);
  const elevation = Math.round(sunElevation(lighting.timeOfDay));
  ui.sunLabel.textContent = elevation > 0 ? `Sun ${elevation}°` : `Sun ${elevation}° (below horizon)`;
  ui.autoCycle.checked = lighting.autoAdvance;
  ui.shadows.checked = lighting.shadows;
  ui.quality.value = String(qualityIndex);
  ui.qualityValue.textContent = QUALITIES[qualityIndex].replace(/^\w/, (c) => c.toUpperCase());
}

function syncModeUi() {
  const free = rig.mode === 'free';
  ui.modeLabel.textContent = free
    ? rig.locked
      ? 'Freecam · mouse captured'
      : 'Freecam · drag to look'
    : 'Orbit view';
  ui.modeLabel.classList.toggle('free', free);
  ui.crosshair.classList.toggle('hidden', !free);
  ui.freeHelp.classList.toggle('hidden', !free);
  ui.orbitHelp.classList.toggle('hidden', free);
  document.body.classList.toggle('freecam', free);
  ui.capture.classList.toggle('hidden', !(free && !rig.locked));
}

rig.onLockError = () => {
  ui.warning.textContent =
    'Pointer lock is blocked in this frame — hold the left mouse button and drag to look.';
  ui.warning.classList.remove('hidden');
  syncModeUi();
};

ui.tod.addEventListener('input', () => {
  lighting.autoAdvance = false;
  lighting.setTimeOfDayHours(Number(ui.tod.value));
  syncPanel();
});

document.querySelectorAll('.presets button').forEach((button) => {
  button.addEventListener('click', () => {
    lighting.autoAdvance = false;
    lighting.setTimeOfDayHours(Number(button.dataset.tod));
    syncPanel();
  });
});

ui.autoCycle.addEventListener('change', () => {
  lighting.autoAdvance = ui.autoCycle.checked;
});

ui.shadows.addEventListener('change', () => {
  lighting.shadows = ui.shadows.checked;
  if (!lighting.shadows) {
    qualityIndex = 0;
  } else if (qualityIndex === 0) {
    qualityIndex = 3;
  }
  renderer.setQuality(QUALITIES[qualityIndex]);
  syncPanel();
});

ui.quality.addEventListener('input', () => {
  qualityIndex = Number(ui.quality.value);
  lighting.shadows = qualityIndex > 0;
  renderer.setQuality(QUALITIES[qualityIndex]);
  syncPanel();
});

ui.capture.addEventListener('click', () => rig.requestLock());
canvas.addEventListener('pointerdown', () => {
  if (rig.mode === 'free' && !rig.locked) rig.requestLock();
});

window.addEventListener('keydown', (event) => {
  if (event.code === 'KeyF' && !event.repeat) {
    event.preventDefault();
    rig.toggleMode();
    syncModeUi();
  } else if (event.code === 'Escape' && rig.mode === 'free') {
    rig.setMode('orbit');
    syncModeUi();
  }
});

document.addEventListener('pointerlockchange', syncModeUi);

// ---------------------------------------------------------------------------
// Frame loop
// ---------------------------------------------------------------------------
const input = { forward: 0, right: 0, up: 0, boost: false };
let uiAccumulator = 0;
let hoverPhase = 0;

function readFreecamInput(dt) {
  const canMove = rig.locked || rig.dragging || rig.pointerLockBlocked;
  input.forward = 0;
  input.right = 0;
  input.up = 0;
  input.boost = false;
  if (!canMove) return;

  if (IsKeyDown(KEY_W) || IsKeyDown(KEY_UP)) input.forward += 1;
  if (IsKeyDown(KEY_S) || IsKeyDown(KEY_DOWN)) input.forward -= 1;
  if (IsKeyDown(KEY_D) || IsKeyDown(KEY_RIGHT)) input.right += 1;
  if (IsKeyDown(KEY_A) || IsKeyDown(KEY_LEFT)) input.right -= 1;
  if (IsKeyDown(KEY_SPACE)) input.up += 1;
  if (IsKeyDown(KEY_C) || IsKeyDown(KEY_LEFT_CONTROL)) input.up -= 1;
  input.boost = IsKeyDown(KEY_LEFT_SHIFT) || IsKeyDown(KEY_RIGHT_SHIFT);
  rig.moveFree(input, dt);
}

function updateScene(dt) {
  hoverPhase += dt;

  // The hero box spins slowly; its corners are recomputed so both the shading
  // and the projected shadow follow the rotation.
  scene.box.liveCorners = rotateCornersY(scene.box.baseCorners, hoverPhase * 0.35, [0, 2, 0]);

  // The floating sphere bobs, dragging its shadow across the grid with it.
  const hoverHeight = 3.0 + Math.sin(hoverPhase * 1.1) * 0.9;
  scene.hover.y = hoverHeight;
  scene.hover.height = hoverHeight + scene.hover.radiusXZ;

  lighting.update(dt);
}

function drawCrosshair() {
  if (rig.mode !== 'free') return;
  const w = GetScreenWidth();
  const h = GetScreenHeight();
  const col = { r: 255, g: 219, b: 240, a: 220 };
  DrawRectangle(w / 2 - 7, h / 2, 5, 1, col);
  DrawRectangle(w / 2 + 3, h / 2, 5, 1, col);
  DrawRectangle(w / 2, h / 2 - 7, 1, 5, col);
  DrawRectangle(w / 2, h / 2 + 3, 1, 5, col);
}

function drawSelectionHint() {
  const text =
    rig.mode === 'free'
      ? 'WASD move · SPACE/C up-down · SHIFT boost · F orbit · ESC release mouse'
      : 'F freecam · drag orbit · wheel zoom';
  DrawText(text, 22, GetScreenHeight() - 34, 16, { r: 176, g: 190, b: 222, a: 220 });
}

function frame(dt) {
  updateScene(dt);

  // Camera3D struct for this frame.
  const view = rig.view();
  activeCamera = {
    position: { x: view.position.x, y: view.position.y, z: view.position.z },
    target: { x: view.target.x, y: view.target.y, z: view.target.z },
    up: { x: 0, y: 1, z: 0 },
    fovy: view.fovy,
    projection: CAMERA_PERSPECTIVE,
  };

  const items = scene.shapes.map((shape) => ({
    shape,
    corners: shape === scene.box ? scene.box.liveCorners : shape.corners,
  }));

  BeginDrawing();
  renderer.drawSky(activeCamera);
  ClearBackground({ r: 0, g: 0, b: 0, a: 0 });

  BeginMode3D(activeCamera);
  renderer.drawGround();
  renderer.drawGrid(activeCamera);
  renderer.drawShadows(items);
  for (const item of items) {
    renderer.drawShape(item.shape, item.corners);
  }
  EndMode3D();

  // The crosshair is drawn with raylib so it lines up with the captured mouse.
  drawCrosshair();
  drawSelectionHint();
  EndDrawing();

  // ---- HUD ---------------------------------------------------------------
  uiAccumulator += dt;
  if (uiAccumulator > 0.15) {
    uiAccumulator = 0;
    ui.fps.textContent = `${GetFPS()} fps`;
    ui.positionLabel.textContent = `${rig.mode === 'free' ? 'Free' : 'Orbit'} · ${formatDegrees(rig.headingDeg)} · y ${rig.eyeHeight.toFixed(1)}`;
    if (lighting.autoAdvance) syncPanel();
  }
}

// ---------------------------------------------------------------------------
// Boot
// ---------------------------------------------------------------------------
async function start(rl) {
  rl.globalize();
  SetTraceLogLevel(LOG_WARNING);
  SetConfigFlags(FLAG_MSAA_4X_HINT);
  InitWindow(window.innerWidth, window.innerHeight, 'BlossomEngine');
  SetWindowSize(window.innerWidth, window.innerHeight);
  SetTargetFPS(0);

  window.addEventListener('resize', () => {
    SetWindowSize(window.innerWidth, window.innerHeight);
  });

  ui.loading.classList.add('hidden');
  syncPanel();
  syncModeUi();
  syncModeUi();

  // ESC must not close the game: it releases the mouse / leaves freecam.
  SetExitKey(KEY_NULL);
  const loop = () => {
    if (WindowShouldClose()) return;
    const dt = Math.min(GetFrameTime(), 0.1) || 0.016;
    frame(dt);
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

const wasmBinary = await fetch(raylibWasmUrl)
  .then((response) => response.arrayBuffer())
  .then((buffer) => new Uint8Array(buffer));

raylib_run(canvas, async (rl) => {
  await start(rl);
}, null, wasmBinary).catch((error) => {
  console.error(error);
  ui.loading.innerHTML = `<strong>Could not start the raylib runtime</strong><span>${error?.message ?? error}</span>`;
});
