import { sphereShadowOutline, projectedOutline } from './scene.js';
import { shadeRgb, v3, mixRgb } from './math.js';

/**
 * raylib draw calls for the world: sky, grid, sun, shapes and the real-time
 * projected shadows. All the rl* names come from the raylib wasm module that
 * `main.js` injects into the global scope.
 */
export class Renderer {
  /**
   * @param {object} scene  result of buildScene()
   * @param {import('./lighting.js').LightingRig} lighting
   */
  constructor(scene, lighting) {
    this.scene = scene;
    this.lighting = lighting;
    this.quality = 'high';

    this.grid = scene.grid;
    this.gridColor = [126, 152, 224];
    this.borderColor = [196, 214, 255];
    this.baseGround = [34, 42, 62];

    // Reusable struct so we do not allocate a Vector3 per vertex every frame.
    this._tile = { x: 0, y: 0, z: 0 };
  }

  /** @param {'off' | 'low' | 'medium' | 'high'} quality */
  setQuality(quality) {
    this.quality = quality;
  }

  get shadowsEnabled() {
    return this.quality !== 'off';
  }

  /** Distance-driven grid fade: far lines blend into the ground tint. */
  _gridStep(cameraPosition) {
    const camDistance = Math.abs(cameraPosition.y);
    if (this.quality === 'low') return camDistance > 26 ? 4 : 2;
    if (this.quality === 'medium') return camDistance > 40 ? 3 : (camDistance > 24 ? 2 : 1);
    // high
    if (camDistance > 46) return 4;
    if (camDistance > 30) return 3;
    if (camDistance > 18) return 2;
    return 1;
  }

  // ---- sky -----------------------------------------------------------------

  drawSky(camera) {
    const w = GetScreenWidth();
    const h = GetScreenHeight();
    const { top, bottom } = this.lighting.skyGradient();

    DrawRectangleGradientV(0, 0, w, h, this._color(top), this._color(bottom));
    this.drawStars(camera);
    this.drawSun(camera);
  }

  _color([r, g, b], a = 255) {
    return { r, g, b, a };
  }

  drawStars(camera) {
    const night = 1 - this.lighting.day;
    if (night < 0.12) return;
    const w = GetScreenWidth();
    const h = GetScreenHeight();
    // Deterministic pseudo-random field, projected with the camera heading so
    // the stars drift as you look around.
    const yaw = Math.atan2(camera.target.x - camera.position.x, camera.target.z - camera.position.z);
    for (let i = 0; i < 140; i++) {
      const a = (i * 2.399963) % (Math.PI * 2);
      const e = 0.08 + ((i * 0.6180339) % 1) * 0.9;
      const rel = a - yaw;
      if (Math.cos(rel) < 0.2) continue;
      const sx = w / 2 + Math.sin(rel) * (w * 0.55) * (1 - e * 0.35);
      const sy = h * 0.62 - Math.sin(e * 1.4) * h * 0.58;
      if (sy < 2 || sy > h * 0.92) continue;
      const alpha = Math.round(night * 190 * (0.4 + ((i * 0.37) % 1) * 0.6));
      const size = ((i % 7) === 0) ? 2 : 1;
      DrawRectangle(Math.round(sx), Math.round(sy), size, size, { r: 226, g: 236, b: 255, a: alpha });
    }
  }

  drawSun(camera) {
    const disc = this.lighting.sunDisc();
    if (!disc.visible) return;

    const eye = camera.position;
    // Project the sun direction into screen space with the same perspective the
    // 3D pass uses, then draw concentric discs there.
    const fwd = {
      x: camera.target.x - eye.x,
      y: camera.target.y - eye.y,
      z: camera.target.z - eye.z,
    };
    const flen = Math.hypot(fwd.x, fwd.y, fwd.z) || 1;
    const f = { x: fwd.x / flen, y: fwd.y / flen, z: fwd.z / flen };
    const right = { x: -f.z, y: 0, z: f.x };
    const rlen = Math.hypot(right.x, right.z) || 1;
    right.x /= rlen;
    right.z /= rlen;
    const up = {
      x: right.y * f.z - right.z * f.y,
      y: right.z * f.x - right.x * f.z,
      z: right.x * f.y - right.y * f.x,
    };
    const d = disc.align;
    const dotF = d.x * f.x + d.y * f.y + d.z * f.z;
    if (dotF < 0.05) return;

    const w = GetScreenWidth();
    const h = GetScreenHeight();
    const tanHalf = Math.tan((camera.fovy * Math.PI) / 360);
    const sx = w / 2 + ((d.x * right.x + d.y * right.y + d.z * right.z) / dotF / tanHalf) * (h / 2);
    const sy = h / 2 - ((d.x * up.x + d.y * up.y + d.z * up.z) / dotF / tanHalf) * (h / 2);

    const radius = 26 + 34 * (1 - disc.intensity);
    for (let i = 4; i >= 1; i--) {
      const t = i / 4;
      const col = mixRgb(disc.outer, disc.inner, 1 - t);
      DrawCircle(
        Math.round(sx),
        Math.round(sy),
        radius * (1 + t * 1.6),
        this._color([...col, Math.round(70 * disc.intensity * (1 - t * 0.7))])
      );
    }
    DrawCircle(Math.round(sx), Math.round(sy), radius * 0.55, this._color([...disc.inner, Math.round(235 * disc.intensity)]));
  }

  // ---- ground & grid -------------------------------------------------------

  drawGround() {
    // Solid ground so the grid lines and cast shadows have something to sit on.
    const lit = this.lighting.groundTint(this.baseGround);
    DrawPlane(v3(0, -0.02, 0), { x: 260, y: 260 }, this._color(lit));
  }

  drawGrid(camera) {
    const { size, half } = this.grid;
    const step = this._gridStep(camera.position);
    const tint = this.lighting.groundTint(this.gridColor, 0.9);
    const majorTint = this.lighting.groundTint(this.borderColor, 0.85);
    const stepSize = (size / this.grid.slices) * step;

    const y = 0.002;
    const start = -half - size / 2;
    const end = half + size / 2;

    for (let v = -half; v <= half + 0.001; v += stepSize) {
      const isMajor = Math.abs(v % 10) < 0.001 || Math.abs(Math.abs(v) - half) < 0.001;
      const col = this._color(isMajor ? majorTint : tint);
      DrawLine3D(v3(v, y, start), v3(v, y, end), col);
      DrawLine3D(v3(start, y, v), v3(end, y, v), col);
    }

    // Border highlight around the 60 x 60 area.
    const border = this._color(this.lighting.groundTint(this.borderColor, 1.15));
    const corners = [
      [-half, -half],
      [half, -half],
      [half, half],
      [-half, half],
    ];
    for (let i = 0; i < 4; i++) {
      const a = corners[i];
      const b = corners[(i + 1) % 4];
      DrawLine3D(v3(a[0], 0.01, a[1]), v3(b[0], 0.01, b[1]), border);
    }
  }

  // ---- shapes --------------------------------------------------------------

  /**
   * @param {import('./scene.js').Shape} shape
   * @param {number[][]} corners corner positions (box rotation already applied)
   */
  drawShape(shape, corners) {
    if (shape.kind === 'sphere') {
      this.drawSphere(shape);
      return;
    }
    for (const face of shape.faces) {
      const normal = [face.nx, face.ny, face.nz];
      const shaded = this.lighting.shadeFace(shape.color, normal, face.brightness, shape.metalness);
      const color = this._color(shaded);
      const [a, b, c, d] = face.ids.map((i) => corners[i]);
      DrawTriangle3D(this._v(a), this._v(b), this._v(c), color);
      DrawTriangle3D(this._v(a), this._v(c), this._v(d), color);

      // Thin wireframe on top edges keeps the shapes readable at distance.
      const edge = this._color(shadeRgb(shaded, 1.12));
      DrawLine3D(this._v(a), this._v(b), edge);
      DrawLine3D(this._v(c), this._v(d), edge);
    }
  }

  drawSphere(shape) {
    const center = shapeCenter(shape);
    const radius = shape.radiusXZ ?? 1.5;
    const base = shape.color;

    // Core sphere, lit from the sun direction (one flat shade for the body).
    const body = this.lighting.shadeFace(base, [0.2, 0.4, 0.9], 0.95, shape.metalness);
    DrawSphereEx(this._v([center.x, center.y, center.z]), radius, 18, 18, this._color(body));

    // A sun-side crescent makes the sphere read as round without extra passes.
    const d = this.lighting.sunDir;
    const crescent = this.lighting.shadeFace(base, [d.x, d.y, d.z], 1.05, shape.metalness);
    DrawSphereEx(
      this._v([center.x + d.x * radius * 0.12, center.y + d.y * radius * 0.12, center.z + d.z * radius * 0.12]),
      radius * 0.86,
      16,
      16,
      this._color(crescent)
    );
  }

  // ---- shadows -------------------------------------------------------------

  /**
   * Project every shape's silhouette onto the ground along the sun direction.
   * Rebuilt every frame, which is what makes these shadows real-time.
   *
   * @param {Array<{ shape: import('./scene.js').Shape, corners: number[][] }>} items
   */
  drawShadows(items) {
    const strength = this.lighting.shadowStrength;
    if (strength <= 0.01) return;

    const sunDir = this.lighting.sunDir;
    const baseAlpha = Math.round(66 * strength * (0.55 + this.lighting.dusk * 0.5));

    for (const { shape, corners } of items) {
      const alpha = Math.round(baseAlpha * (shape.height > 3 ? 1 : 0.85));
      if (alpha < 3) continue;

      let outline;
      if (shape.kind === 'sphere') {
        const center = shapeCenter(shape);
        outline = sphereShadowOutline(center, shape.radiusXZ ?? 1.5, sunDir);
      } else {
        outline = projectedOutline(corners, sunDir);
      }
      if (!outline || outline.length < 3) continue;

      // Contact darkening: a soft blob directly under the shape.
      const contact = shapeCenter(shape);
      const contactR = shape.kind === 'sphere' ? (shape.radiusXZ ?? 1.5) : shape.radius * 0.55;
      DrawCircle3D(
        this._v([contact.x, 0.012, contact.z]),
        contactR * (1 + Math.max(0, 1 - sunDir.y) * 0.8),
        v3(1, 0, 0),
        90,
        { r: 8, g: 10, b: 18, a: Math.round(alpha * 0.9) }
      );

      this._fillPolygon(outline, { r: 8, g: 10, b: 18, a: alpha });
      // Crisp rim so shadows are readable on the grid.
      this._strokePolygon(outline, { r: 16, g: 20, b: 34, a: Math.min(255, alpha + 40) });
    }
  }

  _fillPolygon(points, color) {
    const y = 0.008;
    // Fan triangulation from the first hull point.
    for (let i = 1; i < points.length - 1; i++) {
      DrawTriangle3D(
        this._v([points[0][0], y, points[0][1]]),
        this._v([points[i][0], y, points[i][1]]),
        this._v([points[i + 1][0], y, points[i + 1][1]]),
        color
      );
    }
  }

  _strokePolygon(points, color) {
    const y = 0.014;
    for (let i = 0; i < points.length; i++) {
      const a = points[i];
      const b = points[(i + 1) % points.length];
      DrawLine3D(v3(a[0], y, a[1]), v3(b[0], y, b[1]), color);
    }
  }

  _v([x, y, z]) {
    this._tile.x = x;
    this._tile.y = y;
    this._tile.z = z;
    return this._tile;
  }
}

/** Average of a shape's corners, used for contact shadows and spheres. */
export function shapeCenter(shape) {
  const c = shape.corners;
  let x = 0;
  let y = 0;
  let z = 0;
  for (const p of c) {
    x += p[0];
    y += p[1];
    z += p[2];
  }
  return v3(x / c.length, y / c.length, z / c.length);
}

