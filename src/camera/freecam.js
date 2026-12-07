import * as THREE from 'three';

const EPS = 1e-4;

/**
 * First-person / freecam controller that drives an existing camera while the
 * pointer is locked. Look direction is stored as yaw/pitch so it never rolls.
 */
export class Freecam {
  /**
   * @param {THREE.PerspectiveCamera} camera
   * @param {HTMLElement} domElement element that receives mouse input
   */
  constructor(camera, domElement) {
    this.camera = camera;
    this.dom = domElement;

    this.enabled = false;
    this.locked = false;

    this.yaw = 0;
    this.pitch = 0;

    this.sensitivity = 0.0022; // radians per pixel
    this.speed = 14; // units / second
    this.boost = 3.5;

    this.velocity = new THREE.Vector3();
    this.keys = new Set();

    // Fallback when pointer lock is unavailable (e.g. inside a sandboxed
    // preview iframe): hold the left mouse button and drag to look.
    this.dragging = false;
    this.lockUnavailable = false;
    this._lastX = 0;
    this._lastY = 0;

    this._euler = new THREE.Euler(0, 0, 0, 'YXZ');
    this._forward = new THREE.Vector3();
    this._right = new THREE.Vector3();
    this._up = new THREE.Vector3(0, 1, 0);
    this._desired = new THREE.Vector3();
    this._inertia = 10; // acceleration / damping factor

    this._onMouseMove = this._onMouseMove.bind(this);
    this._onPointerLockChange = this._onPointerLockChange.bind(this);
    this._onPointerLockError = this._onPointerLockError.bind(this);
    this._onKeyDown = this._onKeyDown.bind(this);
    this._onKeyUp = this._onKeyUp.bind(this);
    this._onPointerDown = this._onPointerDown.bind(this);
    this._onPointerUp = this._onPointerUp.bind(this);

    document.addEventListener('pointerlockchange', this._onPointerLockChange);
    document.addEventListener('pointerlockerror', this._onPointerLockError);
    document.addEventListener('mousemove', this._onMouseMove);
    window.addEventListener('keydown', this._onKeyDown);
    window.addEventListener('keyup', this._onKeyUp);
    window.addEventListener('pointerdown', this._onPointerDown);
    window.addEventListener('pointerup', this._onPointerUp);

    /** @type {((locked: boolean) => void) | null} */
    this.onLockChange = null;
    /** @type {(() => void) | null} */
    this.onLockError = null;
  }

  /** Align yaw/pitch with whatever the camera is currently looking at. */
  syncFromCamera() {
    this._euler.setFromQuaternion(this.camera.quaternion, 'YXZ');
    this.pitch = this._euler.x;
    this.yaw = this._euler.y;
  }

  /** Enter freecam mode and try to capture the mouse. */
  enter() {
    this.enabled = true;
    this.syncFromCamera();
    this.requestLock();
  }

  exit() {
    this.enabled = false;
    this.keys.clear();
    this.velocity.set(0, 0, 0);
    if (this.locked) document.exitPointerLock();
  }

  /** Try to capture the mouse. Falls back to drag-look if that is denied. */
  requestLock() {
    if (!this.enabled || this.locked || this.lockUnavailable) return;
    if (typeof this.dom.requestPointerLock !== 'function') {
      this._onPointerLockError();
      return;
    }
    try {
      // requestPointerLock may reject if not triggered by a user gesture.
      const result = this.dom.requestPointerLock();
      if (result && typeof result.catch === 'function') result.catch(() => this._onPointerLockError());
    } catch {
      this._onPointerLockError();
    }
  }

  _onPointerLockError() {
    // Pointer lock is blocked (iframe permissions, unsupported browser, …).
    // Keep freecam usable with drag-to-look.
    this.lockUnavailable = true;
    this.onLockError?.();
  }

  _onPointerDown(event) {
    if (!this.enabled || this.locked || event.button !== 0) return;
    const inViewport = event.target === this.dom;
    if (!inViewport) return;
    this.dragging = true;
    this._lastX = event.clientX;
    this._lastY = event.clientY;
    event.preventDefault();
  }

  _onPointerUp() {
    this.dragging = false;
  }

  _onPointerLockChange() {
    this.locked = document.pointerLockElement === this.dom;
    if (!this.locked) this.keys.clear();
    this.onLockChange?.(this.locked);
  }

  _applyLook(dx, dy, scale = 1) {
    this.yaw -= dx * this.sensitivity * scale;
    this.pitch -= dy * this.sensitivity * scale;
    const limit = Math.PI / 2 - EPS;
    this.pitch = Math.max(-limit, Math.min(limit, this.pitch));
  }

  _onMouseMove(event) {
    if (!this.enabled) return;

    if (this.locked) {
      this._applyLook(event.movementX, event.movementY);
      return;
    }

    if (this.dragging) {
      const dx = event.clientX - this._lastX;
      const dy = event.clientY - this._lastY;
      this._lastX = event.clientX;
      this._lastY = event.clientY;
      this._applyLook(dx, dy);
    }
  }

  _onKeyDown(event) {
    if (event.code === 'Escape') return; // handled by the app
    if (!this.enabled) return;
    this.keys.add(event.code);
    if (['Space', 'KeyW', 'KeyA', 'KeyS', 'KeyD'].includes(event.code)) {
      event.preventDefault();
    }
  }

  _onKeyUp(event) {
    this.keys.delete(event.code);
  }

  /**
   * @param {number} dt delta time in seconds
   */
  update(dt) {
    if (!this.enabled) return;

    this._euler.set(this.pitch, this.yaw, 0, 'YXZ');
    this.camera.quaternion.setFromEuler(this._euler);

    // Build movement axes from the look direction, flattened for walking feel.
    this.camera.getWorldDirection(this._forward);
    this._right.crossVectors(this._forward, this._up).normalize();

    const canMove = this.locked || this.lockUnavailable;

    this._desired.set(0, 0, 0);
    if (canMove) {
      if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) this._desired.add(this._forward);
      if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) this._desired.sub(this._forward);
      if (this.keys.has('KeyD') || this.keys.has('ArrowRight')) this._desired.add(this._right);
      if (this.keys.has('KeyA') || this.keys.has('ArrowLeft')) this._desired.sub(this._right);
      if (this.keys.has('Space')) this._desired.add(this._up);
      if (this.keys.has('KeyC') || this.keys.has('ControlLeft')) this._desired.sub(this._up);
    }

    if (this._desired.lengthSq() > 0) {
      this._desired.normalize();
      const speed =
        this.speed * (this.keys.has('ShiftLeft') || this.keys.has('ShiftRight') ? this.boost : 1);
      this._desired.multiplyScalar(speed);
    }

    // Critically-damped-ish smoothing so motion starts/stops smoothly.
    const t = 1 - Math.exp(-this._inertia * dt);
    this.velocity.lerp(this._desired, t);
    this.camera.position.addScaledVector(this.velocity, dt);
  }
}
