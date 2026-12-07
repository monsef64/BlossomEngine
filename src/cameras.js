import { clamp, v3, vAdd, vNorm, DEG2RAD } from './math.js';

/**
 * Camera rig for the raylib build.
 *
 * - `orbit`      : default view looking at the box, driven by drag / wheel.
 * - `free`       : first-person freecam driven by a captured mouse (pointer lock,
 *                  requested directly on the raylib canvas) or drag-to-look.
 *
 * Both states are converted to raylib `Camera3D` structs every frame.
 */
export class CameraRig {
  /** @param {HTMLCanvasElement} canvas the canvas raylib renders into */
  constructor(canvas) {
    this.canvas = canvas;
    this.mode = 'orbit';

    // Orbit state (spherical around `target`).
    this.target = v3(0, 2.2, 0);
    this.distance = 26;
    this.yaw = 0.72; // radians, azimuth
    this.pitch = 0.44; // radians above the horizon

    // Freecam state.
    this.position = v3(18, 16, 20);
    this.freeYaw = 0;
    this.freePitch = 0;
    this.sensitivity = 0.0024;
    this.speed = 16;
    this.tilt = 0; // subtle roll used by the orbit camera

    // Drag state used by both modes when the pointer is not locked.
    this.dragging = false;
    this.lastX = 0;
    this.lastY = 0;
    this.locked = false;
    this.pointerLockBlocked = false;

    /** @type {(() => void) | null} */
    this.onLockError = null;

    this._installInput();
    this.setMode('orbit');
  }

  // ---- input ---------------------------------------------------------------

  _installInput() {
    const canvas = this.canvas;

    canvas.addEventListener('contextmenu', (event) => event.preventDefault());

    canvas.addEventListener('pointerdown', (event) => {
      if (this.mode === 'free' && !this.locked) {
        this.requestLock();
        return;
      }
      this.dragging = true;
      this.lastX = event.clientX;
      this.lastY = event.clientY;
      canvas.setPointerCapture?.(event.pointerId);
    });

    const end = () => {
      this.dragging = false;
    };
    canvas.addEventListener('pointerup', end);
    canvas.addEventListener('pointercancel', end);
    window.addEventListener('blur', end);

    window.addEventListener('pointermove', (event) => {
      const dx = event.movementX ?? event.clientX - this.lastX;
      const dy = event.movementY ?? event.clientY - this.lastY;
      this.lastX = event.clientX;
      this.lastY = event.clientY;

      if (this.locked) {
        this._look(dx, dy);
        return;
      }
      if (this.dragging) this._look(dx, dy);
    });

    canvas.addEventListener(
      'wheel',
      (event) => {
        event.preventDefault();
        if (this.mode === 'orbit') {
          this.distance = clamp(this.distance * (1 + Math.sign(event.deltaY) * 0.1), 4, 130);
        }
      },
      { passive: false }
    );

    document.addEventListener('pointerlockchange', () => {
      this.locked = document.pointerLockElement === canvas;
      if (!this.locked && this.mode === 'free') this.pointerLockBlocked = true;
    });

    document.addEventListener('pointerlockerror', () => this._lockFailed());
  }

  _lockFailed() {
    this.pointerLockBlocked = true;
    this.onLockError?.();
  }

  /** Ask for pointer lock. Silently degrades to drag-to-look. */
  requestLock() {
    if (this.locked || typeof this.canvas.requestPointerLock !== 'function') return;
    try {
      const result = this.canvas.requestPointerLock();
      if (result?.catch) result.catch(() => this._lockFailed());
    } catch {
      this._lockFailed();
    }
  }

  _look(dx, dy) {
    const scale = this.sensitivity;
    if (this.mode === 'free') {
      this.freeYaw -= dx * scale;
      this.freePitch = clamp(this.freePitch - dy * scale, -1.5, 1.5);
      return;
    }
    this.yaw -= dx * scale;
    this.pitch = clamp(this.pitch - dy * scale * 0.9, 0.06, 1.35);
    this.tilt = clamp(dx * 0.0006, -0.05, 0.05);
  }

  /** @param {'orbit' | 'free'} mode */
  setMode(mode) {
    if (mode === this.mode) return;
    if (mode === 'free') {
      // Spawn the freecam where the orbit camera currently looks from, aimed
      // at whatever the orbit camera was looking at.
      this.position = this.orbitEye();
      const look = vNorm([
        this.target.x - this.position.x,
        this.target.y - this.position.y,
        this.target.z - this.position.z,
      ]);
      this.freeYaw = Math.atan2(look.x, look.z);
      this.freePitch = Math.asin(clamp(look.y, -0.99, 0.99));
      this.pointerLockBlocked = false;
      this.requestLock();
    } else if (this.locked && document.exitPointerLock) {
      document.exitPointerLock();
    }
    this.mode = mode;
  }

  toggleMode() {
    this.setMode(this.mode === 'free' ? 'orbit' : 'free');
  }

  // ---- transforms ----------------------------------------------------------

  /** World position of the orbit camera. */
  orbitEye() {
    const cp = Math.cos(this.pitch);
    return v3(
      this.target.x + Math.sin(this.yaw) * cp * this.distance,
      this.target.y + Math.sin(this.pitch) * this.distance,
      this.target.z + Math.cos(this.yaw) * cp * this.distance
    );
  }

  /** Freecam look direction from yaw/pitch. */
  freeDir() {
    const cp = Math.cos(this.freePitch);
    return v3(Math.sin(this.freeYaw) * cp, Math.sin(this.freePitch), Math.cos(this.freeYaw) * cp);
  }

  /**
   * Move the freecam. `input` holds normalised axis values.
   *
   * @param {{ forward: number, right: number, up: number, boost: boolean }} input
   * @param {number} dt
   */
  moveFree(input, dt) {
    const dir = this.freeDir();
    const right = vNorm([dir.z, 0, -dir.x]);
    const speed = this.speed * (input.boost ? 3.2 : 1) * dt;

    const move = [0, 0, 0];
    move[0] += dir.x * input.forward * speed + right.x * input.right * speed;
    move[1] += dir.y * input.forward * speed + input.up * speed;
    move[2] += dir.z * input.forward * speed + right.z * input.right * speed;

    this.position = vAdd(this.position, move);
    // Keep the freecam above the grid so you never fall through the world.
    this.position.y = Math.max(0.35, this.position.y);
  }

  /** Current view, as a plain object the renderer turns into a Camera3D. */
  view() {
    if (this.mode === 'free') {
      const dir = this.freeDir();
      return {
        position: this.position,
        target: vAdd(this.position, dir),
        up: [0, 1, 0],
        fovy: 72,
        roll: 0,
      };
    }
    const eye = this.orbitEye();
    return {
      position: eye,
      target: this.target,
      up: [0, 1, 0],
      fovy: 50,
      roll: this.tilt,
    };
  }

  /** Compass-style yaw in degrees, used by the HUD. */
  get headingDeg() {
    const yaw = this.mode === 'free' ? this.freeYaw : this.yaw;
    return ((Math.atan2(-Math.sin(yaw), -Math.cos(yaw)) / DEG2RAD + 360) % 360);
  }

  /** Height above the grid, used by the HUD. */
  get eyeHeight() {
    return this.mode === 'free' ? this.position.y : this.orbitEye().y;
  }
}
