/**
 * Small vector/quaternion helpers shared by the renderer and the cameras.
 * Everything is plain objects or Float32Array-friendly tuples to keep the
 * allocation count low inside the frame loop.
 */

export const DEG2RAD = Math.PI / 180;

/** @typedef {{ x: number, y: number, z: number }} Vec3 */

/** @returns {Vec3} */
export const v3 = (x = 0, y = 0, z = 0) => ({ x, y, z });

export const vAdd = (a, b) => { a = toVec(a); b = toVec(b); return v3(a.x + b.x, a.y + b.y, a.z + b.z); };
export const vSub = (a, b) => { a = toVec(a); b = toVec(b); return v3(a.x - b.x, a.y - b.y, a.z - b.z); };
export const vScale = (a, s) => { a = toVec(a); return v3(a.x * s, a.y * s, a.z * s); };
export const vDot = (a, b) => { a = toVec(a); b = toVec(b); return a.x * b.x + a.y * b.y + a.z * b.z; };
export const vLen = (a) => { a = toVec(a); return Math.hypot(a.x, a.y, a.z); };
export const vLerp = (a, b, t) => { a = toVec(a); b = toVec(b); return v3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t); };

export function vNorm(a) {
  a = toVec(a);
  const l = vLen(a) || 1;
  return v3(a.x / l, a.y / l, a.z / l);
}

/** Accepts either a Vec3 object or a [x, y, z] tuple. */
function toVec(a) {
  return Array.isArray(a) ? v3(a[0], a[1], a[2]) : a;
}

export function vCross(a, b) {
  a = toVec(a);
  b = toVec(b);
  return v3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
}

export const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
export const lerp = (a, b, t) => a + (b - a) * t;
export const smoothstep = (x, lo, hi) => {
  const t = clamp((x - lo) / (hi - lo), 0, 1);
  return t * t * (3 - 2 * t);
};

/** Convert a 0..1 time of day into a sun direction (unit vector pointing at the sun). */
export function sunDirection(timeOfDay) {
  const angle = (timeOfDay - 0.25) * Math.PI * 2;
  const elevation = Math.sin(angle) * 88; // degrees above the horizon
  const azimuth = 110 + Math.cos(angle) * 55; // degrees
  const phi = (90 - elevation) * DEG2RAD;
  const theta = azimuth * DEG2RAD;
  return v3(Math.sin(phi) * Math.cos(theta), Math.cos(phi), Math.sin(phi) * Math.sin(theta));
}

/** Solar elevation in degrees for a given 0..1 time of day. */
export function sunElevation(timeOfDay) {
  return Math.sin((timeOfDay - 0.25) * Math.PI * 2) * 88;
}

/** Format hours (0..24) as HH:MM. */
export function formatHours(hours) {
  const h = Math.floor(hours) % 24;
  const m = Math.floor((hours - Math.floor(hours)) * 60);
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

/** Mix two RGB triplets. */
export const mixRgb = (a, b, t) => [
  Math.round(lerp(a[0], b[0], t)),
  Math.round(lerp(a[1], b[1], t)),
  Math.round(lerp(a[2], b[2], t)),
];

/** Multiply an RGB triplet by a scalar, clamped like raylib's ColorTint. */
export const shadeRgb = (c, k) => [
  clamp(Math.round(c[0] * k), 0, 255),
  clamp(Math.round(c[1] * k), 0, 255),
  clamp(Math.round(c[2] * k), 0, 255),
];
