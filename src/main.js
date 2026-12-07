import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { buildWorld, GRID_SIZE } from './world/scene.js';
import { LightingRig } from './world/lighting.js';
import { Freecam } from './camera/freecam.js';
import { installErrorOverlay } from './errors.js';
import './styles.css';

installErrorOverlay();

// ---- Renderer -------------------------------------------------------------
const canvas = document.getElementById('viewport');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.shadowMap.autoUpdate = true; // realtime: shadow maps re-render each frame
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.05;

// ---- Scene ----------------------------------------------------------------
const scene = new THREE.Scene();
// Builds the 60 x 60 grid, the hero box and shadow-catching props.
const world = buildWorld(scene);

// Realtime lighting: procedural sky, animated sun and dynamic shadow maps.
const lighting = new LightingRig(scene, renderer, { worldRadius: 44 });
lighting.setTimeOfDayHours(8.64);

// Two runtime lights (one point, one spot) so dynamic shadows are visible
// even at night — both cast shadows from the same renderer pass.
const nightLamp = lighting.addPointLight({
  position: [-6, 5, -4],
  color: '#7dd3fc',
  intensity: 55,
  distance: 45,
});
const spot = lighting.addSpotLight({
  position: [10, 14, 8],
  target: [0, 0, 0],
  color: '#ffe2a8',
  intensity: 320,
  distance: 70,
  angle: THREE.MathUtils.degToRad(34),
  penumbra: 0.5,
});

// ---- Cameras --------------------------------------------------------------
const aspect = window.innerWidth / window.innerHeight;
const orbitCamera = new THREE.PerspectiveCamera(50, aspect, 0.1, 5000);
orbitCamera.position.set(GRID_SIZE * 0.62, GRID_SIZE * 0.5, GRID_SIZE * 0.78);

const freeCamera = new THREE.PerspectiveCamera(70, aspect, 0.1, 5000);
freeCamera.position.copy(orbitCamera.position);

// ---- Orbit controls (default "camera looking at the box") -----------------
const controls = new OrbitControls(orbitCamera, canvas);
controls.target.set(0, 1.5, 0);
controls.enableDamping = true;
controls.dampingFactor = 0.08;
controls.minDistance = 4;
controls.maxDistance = 140;
controls.maxPolarAngle = Math.PI / 2 - 0.02; // don't dive under the grid
controls.update();

// ---- Freecam (F to toggle, pointer lock) ----------------------------------
const freecam = new Freecam(freeCamera, canvas);

// ---- UI -------------------------------------------------------------------
const ui = {
  modeLabel: document.getElementById('modeLabel'),
  mode: document.getElementById('mode'),
  capture: document.getElementById('capture'),
  crosshair: document.getElementById('crosshair'),
  orbitHelp: document.querySelector('.orbit-help'),
  freeHelp: document.querySelector('.free-help'),
};

let activeCamera = orbitCamera;
let mode = 'orbit'; // 'orbit' | 'free'

function setMode(next) {
  mode = next;
  const isFree = mode === 'free';

  controls.enabled = !isFree;
  activeCamera = isFree ? freeCamera : orbitCamera;

  ui.modeLabel.textContent = isFree ? 'Freecam' : 'Orbit view';
  ui.mode.classList.toggle('free', isFree);
  ui.crosshair.classList.toggle('hidden', !isFree);
  ui.orbitHelp.classList.toggle('hidden', isFree);
  ui.freeHelp.classList.toggle('hidden', !isFree);

  document.body.classList.toggle('freecam', isFree);

  if (isFree) {
    // Start the freecam exactly where the orbit camera was looking from.
    freeCamera.position.copy(orbitCamera.position);
    freeCamera.quaternion.copy(orbitCamera.quaternion);
    freecam.enter();
  } else {
    freecam.exit();
    ui.capture.classList.add('hidden');
  }

  updateCaptureOverlay();
}

function updateCaptureOverlay() {
  ui.capture.classList.toggle('hidden', !(freecam.enabled && !freecam.locked));
}

freecam.onLockChange = () => {
  updateCaptureOverlay();
};

// Pointer lock can be refused (sandboxed preview iframes, some browsers).
// Fall back to click-and-drag look so freecam still works everywhere.
freecam.onLockError = () => {
  ui.capture.classList.add('hidden');
  ui.modeLabel.textContent = 'Freecam · drag to look';
  document.querySelector('.free-help')?.classList.add('drag-fallback');
};

document.getElementById('capture').addEventListener('click', () => freecam.requestLock());

function toggleFreecam() {
  setMode(mode === 'free' ? 'orbit' : 'free');
}

// ---- Input ----------------------------------------------------------------
window.addEventListener('keydown', (event) => {
  if (event.code === 'KeyF' && !event.repeat) {
    event.preventDefault();
    toggleFreecam();
  } else if (event.code === 'Escape' && mode === 'free') {
    setMode('orbit');
  }
});

// Clicking the canvas while in freecam (but not captured) grabs the mouse.
canvas.addEventListener('click', () => {
  if (mode === 'free' && !freecam.locked) freecam.requestLock();
});

// ---- Scene animation -------------------------------------------------------
// Small motions that prove the shadow maps are refreshed every frame.
const hoverSphere = world.props[0];
const hoverBaseY = hoverSphere.position.y;

function animateScene(t) {
  hoverSphere.position.y = hoverBaseY + Math.sin(t * 1.1) * 0.5;
  world.box.rotation.y = Math.sin(t * 0.25) * 0.5;

  // The point light orbits; the spot light sweeps its target across the grid.
  nightLamp.position.set(Math.cos(t * 0.5) * 8, 5 + Math.sin(t * 0.9) * 1.5, Math.sin(t * 0.5) * 8);
  spot.target.position.set(Math.cos(t * 0.35) * 6, 0, Math.sin(t * 0.35) * 6);
  spot.target.updateMatrixWorld();
}

// ---- Lighting panel -------------------------------------------------------
const lightUi = {
  tod: document.getElementById('tod'),
  todValue: document.getElementById('todValue'),
  autoCycle: document.getElementById('autoCycle'),
  shadows: document.getElementById('shadows'),
  quality: document.getElementById('quality'),
  qualityValue: document.getElementById('qualityValue'),
};

const QUALITIES = ['Off', 'Low', 'Medium', 'High'];

function formatHours(hours) {
  const h = Math.floor(hours) % 24;
  const m = Math.floor((hours - Math.floor(hours)) * 60);
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

let shadowsOn = true;
let qualityIndexValue = 3; // index into QUALITIES, ignores Off

function syncLightingUi() {
  const hours = lighting.timeOfDay * 24;
  lightUi.tod.value = hours.toFixed(2);
  lightUi.todValue.textContent = formatHours(hours);
  lightUi.autoCycle.checked = lighting.autoAdvance;
  lightUi.shadows.checked = shadowsOn;
  lightUi.quality.value = String(qualityIndexValue);
  lightUi.qualityValue.textContent = shadowsOn ? QUALITIES[qualityIndexValue] : 'Off';
}

lightUi.tod.addEventListener('input', () => {
  const hours = Number(lightUi.tod.value);
  lighting.autoAdvance = false;
  lighting.setTimeOfDayHours(hours);
  lightUi.todValue.textContent = formatHours(hours);
  lightUi.autoCycle.checked = false;
});

document.querySelectorAll('#lighting-panel .presets button').forEach((button) => {
  button.addEventListener('click', () => {
    lighting.autoAdvance = false;
    lighting.setTimeOfDayHours(Number(button.dataset.tod));
    syncLightingUi();
  });
});

lightUi.autoCycle.addEventListener('change', () => {
  lighting.autoAdvance = lightUi.autoCycle.checked;
});

lightUi.shadows.addEventListener('change', () => {
  shadowsOn = lightUi.shadows.checked;
  lighting.setQuality(shadowsOn ? QUALITIES[qualityIndexValue].toLowerCase() : 'off');
  syncLightingUi();
});

lightUi.quality.addEventListener('input', () => {
  qualityIndexValue = Math.max(1, Number(lightUi.quality.value));
  // Raising the quality while shadows are off turns them back on.
  shadowsOn = true;
  lighting.setQuality(QUALITIES[qualityIndexValue].toLowerCase());
  syncLightingUi();
});

// Keep the panel in sync while the day/night cycle runs.
let uiSyncAccumulator = 0;

// ---- Resize ---------------------------------------------------------------
window.addEventListener('resize', () => {
  const w = window.innerWidth;
  const h = window.innerHeight;
  const a = w / h;
  renderer.setSize(w, h);
  orbitCamera.aspect = a;
  orbitCamera.updateProjectionMatrix();
  freeCamera.aspect = a;
  freeCamera.updateProjectionMatrix();
});

// ---- Loop -----------------------------------------------------------------
const clock = new THREE.Clock();

function tick() {
  const dt = Math.min(clock.getDelta(), 0.1);

  if (mode === 'free') {
    freecam.update(dt);
  } else {
    controls.update();
  }

  // Realtime lighting: advance the sun, rebake the sky env, refresh shadows.
  lighting.update(dt);
  if (lighting.autoAdvance) {
    uiSyncAccumulator += dt;
    if (uiSyncAccumulator > 0.2) {
      uiSyncAccumulator = 0;
      syncLightingUi();
    }
  }

  animateScene(clock.elapsedTime);

  renderer.render(scene, activeCamera);
  requestAnimationFrame(tick);
}

setMode('orbit');
syncLightingUi();
requestAnimationFrame(tick);
