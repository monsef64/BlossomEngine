import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { buildWorld, GRID_SIZE } from './world/scene.js';
import { Freecam } from './camera/freecam.js';
import './styles.css';

// ---- Renderer -------------------------------------------------------------
const canvas = document.getElementById('viewport');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.05;

// ---- Scene ----------------------------------------------------------------
const scene = new THREE.Scene();
// Builds the 60 x 60 grid, the box sitting on it, and the lighting.
buildWorld(scene);

// ---- Cameras --------------------------------------------------------------
const aspect = window.innerWidth / window.innerHeight;
const orbitCamera = new THREE.PerspectiveCamera(50, aspect, 0.1, 500);
orbitCamera.position.set(GRID_SIZE * 0.62, GRID_SIZE * 0.5, GRID_SIZE * 0.78);

const freeCamera = new THREE.PerspectiveCamera(70, aspect, 0.1, 500);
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

  renderer.render(scene, activeCamera);
  requestAnimationFrame(tick);
}

setMode('orbit');
requestAnimationFrame(tick);
