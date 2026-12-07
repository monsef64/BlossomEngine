import { v3, vNorm, vSub, vCross, DEG2RAD } from './math.js';

/** Size of the play grid in world units: 60 x 60 cells of 1 unit each. */
export const GRID_SIZE = 60;

/**
 * @typedef {Object} Face
 * @property {number} nx  corner id (counter-clockwise seen from outside)
 * @property {number} ny
 * @property {number} nz
 * @property {number} nw
 * @property {number} brightness  baked ambient occlusion factor (0..1)
 */

/**
 * @typedef {Object} Shape
 * @property {string} kind
 * @property {number[][]} corners  8 corner positions
 * @property {Face[]} faces        6 quads, outward facing
 * @property {[number, number, number]} color
 * @property {number} metalness    0..1, scales specular response
 * @property {number} y
 * @property {number} height
 * @property {number} radius       horizontal half-extent used for selection
 * @property {number[]} [spin]     box rotation: {angle, axis}
 * @property {number} [radiusXZ]   sphere radius
 */

const faceDefs = [
  // Corner order is counter-clockwise when looking at the face from outside,
  // so DrawTriangle3D (which is CCW front-facing) culls correctly.
  { n: [1, 0, 0], w: 1, ids: [1, 4, 7, 2], ao: 1.0 }, // +X
  { n: [-1, 0, 0], w: 1, ids: [0, 3, 6, 5], ao: 0.86 }, // -X
  { n: [0, 1, 0], w: 1, ids: [4, 5, 6, 7], ao: 1.05 }, // +Y (top)
  { n: [0, -1, 0], w: 1, ids: [0, 1, 2, 3], ao: 0.62 }, // -Y (bottom)
  { n: [0, 0, 1], w: 1, ids: [2, 3, 5, 4], ao: 0.94 }, // +Z
  { n: [0, 0, -1], w: 1, ids: [0, 1, 4, 5], ao: 0.78 }, // -Z
].map(({ n, w, ids, ao }) => ({
  nx: n[0],
  ny: n[1],
  nz: n[2],
  nw: w,
  ids,
  brightness: ao,
}));

/** Axis-aligned box defined by center and half extents. */
function box(cx, cy, cz, hx, hy, hz) {
  const corners = [
    [cx - hx, cy - hy, cz - hz],
    [cx + hx, cy - hy, cz - hz],
    [cx + hx, cy - hy, cz + hz],
    [cx - hx, cy - hy, cz + hz],
    [cx - hx, cy + hy, cz - hz],
    [cx + hx, cy + hy, cz - hz],
    [cx + hx, cy + hy, cz + hz],
    [cx - hx, cy + hy, cz + hz],
  ];
  return corners;
}

/** Rotate a point around the Y axis. */
function rotY([x, y, z], a) {
  const c = Math.cos(a);
  const s = Math.sin(a);
  return [x * c + z * s, y, -x * s + z * c];
}

/** Rotate corners about the box's own Y axis (used for the spinning hero box). */
export function rotateCornersY(corners, angle, pivot) {
  const out = new Array(8);
  for (let i = 0; i < 8; i++) {
    const [x, y, z] = corners[i];
    const r = rotY([x - pivot[0], y - pivot[1], z - pivot[2]], angle);
    out[i] = [r[0] + pivot[0], r[1] + pivot[1], r[2] + pivot[2]];
  }
  return out;
}

/**
 * Builds the world: a 60 x 60 grid, the hero box, and a handful of props chosen
 * because they read well under a moving sun and long cast shadows.
 *
 * @returns {{ grid: object, shapes: Shape[], box: Shape, hover: Shape }}
 */
export function buildScene() {
  const half = GRID_SIZE / 2;
  const shapes = [];

  const push = (kind, corners, color, meta = {}) => {
    const ys = corners.map((c) => c[1]);
    const y = Math.min(...ys);
    const height = Math.max(...ys) - y;
    const radius = Math.max(
      Math.max(...corners.map((c) => Math.abs(c[0]))),
      Math.max(...corners.map((c) => Math.abs(c[2])))
    );
    shapes.push({
      kind,
      corners,
      faces: faceDefs,
      color,
      metalness: meta.metalness ?? 0.05,
      y,
      height,
      radius,
      ...meta,
    });
    return shapes[shapes.length - 1];
  };

  // ---- Hero box ------------------------------------------------------------
  const heroCorners = box(0, 2, 0, 2, 2, 2);
  const hero = push('box', heroCorners, [255, 122, 184], { metalness: 0.1 });

  // ---- Floating sphere -----------------------------------------------------
  const hover = push('sphere', box(-9, 3.2, 6, 1.4, 1.4, 1.4), [143, 227, 200], {
    metalness: 0.25,
    radiusXZ: 2.2,
  });
  hover.y = 1;
  hover.height = 4.4;

  // ---- Chrome sphere -------------------------------------------------------
  const chrome = push('sphere', box(9, 1.4, -7, 1.4, 1.4, 1.4), [203, 213, 255], {
    metalness: 0.9,
    radiusXZ: 1.4,
  });
  chrome.y = 0;
  chrome.height = 2.8;

  // ---- Columns of varying height ------------------------------------------
  for (let i = 0; i < 5; i++) {
    const h = 2 + (i % 3) * 1.8;
    push('box', box(-18 + i * 3.2, h / 2, -13, 0.8, h / 2, 0.8), [111, 139, 255], {
      metalness: 0.05,
    });
  }

  // ---- Low wall ------------------------------------------------------------
  {
    const corners = box(0, 1.6, 0, 7, 1.6, 0.4).map(([x, y, z]) => {
      const r = rotY([x, z === 0 ? 0 : z], 0); // keep helper readable
      return [r[0] + 14, y, r[2] + 14];
    });
    const rotated = corners.map(([x, y, z]) => {
      const dx = x - 14;
      const dz = z - 14;
      const a = -0.35;
      return [
        dx * Math.cos(a) + dz * Math.sin(a) + 14,
        y,
        -dx * Math.sin(a) + dz * Math.cos(a) + 14,
      ];
    });
    push('box', rotated, [230, 233, 245], { metalness: 0.03 });
  }

  // ---- Stepped blocks: shadow staircase ------------------------------------
  for (let i = 0; i < 3; i++) {
    const h = 1.2 + i * 1.1;
    push('box', box(-6 + i * 1.6, h / 2, 12, 1.6, h / 2, 1.6), [255, 209, 102], {
      metalness: 0.1,
    });
  }

  hero.baseCorners = heroCorners;
  hero.liveCorners = heroCorners;

  return {
    grid: { size: GRID_SIZE, slices: GRID_SIZE, spacing: GRID_SIZE / GRID_SIZE, half },
    shapes,
    box: hero,
    hover,
  };
}

/**
 * Projected shadow outline of a box: the 4 ground points of the silhouette
 * hull formed by casting every corner along the sun direction onto y = 0.
 *
 * @param {number[][]} corners
 * @param {import('./math.js').Vec3} sunDir unit vector pointing at the sun
 * @returns {number[][]} outline points, ordered around the hull
 */
export function projectedOutline(corners, sunDir) {
  if (sunDir.y <= 0.02) return [];

  const pts = [];
  for (const [x, y, z] of corners) {
    const t = y / sunDir.y;
    pts.push([x - sunDir.x * t, z - sunDir.z * t]);
  }
  return convexHull2D(pts);
}

/** Andrew's monotone chain convex hull (2D). */
export function convexHull2D(points) {
  const pts = points.slice().sort((a, b) => (a[0] === b[0] ? a[1] - b[1] : a[0] - b[0]));
  if (pts.length < 3) return pts;

  const cross = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower = [];
  for (const p of pts) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) {
      lower.pop();
    }
    lower.push(p);
  }
  const upper = [];
  for (let i = pts.length - 1; i >= 0; i--) {
    const p = pts[i];
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) {
      upper.pop();
    }
    upper.push(p);
  }
  lower.pop();
  upper.pop();
  return lower.concat(upper);
}

/**
 * Cheap sphere-ish sample ring used to draw a smooth cast shadow for spheres.
 *
 * @param {{x:number, y:number, z:number}} center
 * @param {number} radius
 * @param {import('./math.js').Vec3} sunDir
 */
export function sphereShadowOutline(center, radius, sunDir) {
  if (sunDir.y <= 0.05) return null;
  const ring = [];
  const N = 20;
  for (let i = 0; i < N; i++) {
    const a = (i / N) * Math.PI * 2;
    // point on the light-facing silhouette of the sphere
    const px = center.x + Math.cos(a) * radius;
    const pz = center.z + Math.sin(a) * radius;
    const py = center.y;
    const t = py / sunDir.y;
    ring.push([px - sunDir.x * t, pz - sunDir.z * t]);
  }
  return convexHull2D(ring);
}

/** Camera-facing basis for a unit direction. */
export function billboardBasis(dir) {
  const up = Math.abs(dir.y) > 0.98 ? v3(0, 0, 1) : v3(0, 1, 0);
  const right = vNorm(vCross(dir, up));
  const up2 = vNorm(vCross(right, dir));
  return { right, up: up2 };
}

export { DEG2RAD, vSub };
