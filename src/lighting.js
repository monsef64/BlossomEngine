import {
  clamp,
  mixRgb,
  smoothstep,
  sunDirection,
  sunElevation,
  vDot,
  vNorm,
  DEG2RAD,
} from './math.js';

const NIGHT_SKY = [7, 10, 20];
const DAY_SKY = [92, 140, 208];
const DUSK_SKY = [242, 130, 92];
const HORIZON_NIGHT = [12, 17, 32];
const HORIZON_DAY = [166, 197, 232];
const SUN_WARM = [255, 138, 74];
const SUN_NOON = [255, 240, 214];

/**
 * Realtime lighting model for the raylib renderer.
 *
 * raylib 5.5's wasm build does not expose `rlgl`, so instead of a shadow-map
 * pass this does real-time projected shadows: every frame the sun direction is
 * recomputed from the time of day and each shape's silhouette is projected onto
 * the ground plane. Shading is per-face (sun + sky ambient + ground bounce),
 * so light and shadow respond immediately to the moving sun.
 */
export class LightingRig {
  constructor() {
    this.timeOfDay = 9.4 / 24;
    this.dayLength = 150; // seconds per full day when cycling
    this.autoAdvance = false;
    this.shadows = true;
    this.quality = 'high'; // off | low | medium | high

    this.sunDir = sunDirection(this.timeOfDay);
    this.elevation = sunElevation(this.timeOfDay);
    this.dusk = 0;
    this.day = 1;

    this.skyColor = [0, 0, 0];
    this.horizonColor = [0, 0, 0];
    this.sunColor = [255, 255, 255];
    this.sunIntensity = 1;
    this.ambientSky = [0, 0, 0];
    this.ambientGround = [0, 0, 0];

    this.update(0);
  }

  /** @param {number} hours 0..24 */
  setTimeOfDayHours(hours) {
    this.timeOfDay = (((hours / 24) % 1) + 1) % 1;
    this.refresh();
  }

  /** @param {number} t 0..1 */
  setTimeOfDay(t) {
    this.timeOfDay = ((t % 1) + 1) % 1;
    this.refresh();
  }

  /** Recompute every colour/intensity from the current time of day. */
  refresh() {
    this.sunDir = sunDirection(this.timeOfDay);
    this.elevation = sunElevation(this.timeOfDay);

    this.day = smoothstep(this.elevation, -12, 16);
    const horizonBand = smoothstep(this.elevation, -6, 12);
    this.dusk = 1 - Math.abs(horizonBand * 2 - 1);

    this.skyColor = mixRgb(NIGHT_SKY, DAY_SKY, this.day);
    this.skyColor = mixRgb(this.skyColor, DUSK_SKY, this.dusk * 0.55);
    this.horizonColor = mixRgb(HORIZON_NIGHT, HORIZON_DAY, this.day);
    this.horizonColor = mixRgb(this.horizonColor, DUSK_SKY, this.dusk * 0.7);

    const warm = smoothstep(this.elevation, 0, 26);
    this.sunColor = mixRgb(SUN_WARM, SUN_NOON, warm);
    this.sunIntensity = smoothstep(this.elevation, -1, 8);

    this.ambientSky = mixRgb([18, 26, 48], [122, 150, 196], this.day);
    this.ambientGround = mixRgb([10, 13, 22], [52, 62, 84], this.day);
  }

  /** Advance the day/night cycle. Called once per frame. */
  update(dt) {
    if (this.autoAdvance) {
      this.setTimeOfDay(this.timeOfDay + dt / this.dayLength);
      return true;
    }
    return false;
  }

  /** How much of the silhouette projection to draw (0 when the sun is down). */
  get shadowStrength() {
    return this.shadows ? smoothstep(this.elevation, 0.5, 9) : 0;
  }

  /**
   * Light a face colour with sun + sky ambient + ground bounce.
   *
   * @param {[number, number, number]} base
   * @param {[number, number, number]} normal
   * @param {number} ao baked ambient occlusion for the face
   * @param {number} metalness
   */
  shadeFace(base, normal, ao, metalness = 0) {
    const ndl = Math.max(0, vDot(normal, this.sunDir));
    const sunFactor = (ndl * this.sunIntensity * 1.05) / 255;
    const skyScale = Math.max(0, 0.55 + normal[1] * 0.35);
    const groundScale = Math.max(0, 0.45 - normal[1] * 0.35);

    const lit = [0, 1, 2].map((i) => {
      const ambient =
        this.ambientSky[i] * skyScale + this.ambientGround[i] * groundScale;
      const direct = base[i] * this.sunColor[i] * sunFactor * (1 - metalness * 0.35);
      return clamp(Math.round(base[i] * (ambient / 255) * ao + direct * ao), 0, 255);
    });

    // Metal-ish faces pick up a tinted specular from the sun.
    if (metalness > 0.4) {
      const spec = Math.pow(ndl, 12) * 120 * metalness * this.sunIntensity;
      return [
        clamp(Math.round(lit[0] + spec * 0.8), 0, 255),
        clamp(Math.round(lit[1] + spec * 0.9), 0, 255),
        clamp(Math.round(lit[2] + spec), 0, 255),
      ];
    }
    return lit;
  }

  /** Tint for the ground/grid under the current light. */
  groundTint(base, k = 1) {
    const ambient = 0.34 + this.day * 0.6;
    const sun = this.sunIntensity * 0.42;
    const tint = [0, 1, 2].map((i) =>
      clamp(Math.round(base[i] * (ambient + sun) * (0.55 + this.sunColor[i] / 512) * k), 0, 255)
    );
    return tint;
  }

  /** Sky gradient top/bottom colours used by the background. */
  skyGradient() {
    const top = this.skyColor;
    const bottom = this.horizonColor;
    return { top, bottom };
  }

  /** Colours for the sun disc billboard. */
  sunDisc() {
    const intensity = smoothstep(this.elevation, -4, 10);
    return {
      visible: intensity > 0.01,
      align: vNorm(this.sunDir),
      inner: this.sunColor,
      outer: mixRgb(this.sunColor, this.horizonColor, 0.55),
      intensity,
    };
  }

  // Kept for API parity with the previous engine: expose the sun as a vector.
  get sunPosition() {
    return vNorm(this.sunDir);
  }

  get sunAzimuthDeg() {
    return Math.atan2(this.sunDir.z, this.sunDir.x) / DEG2RAD;
  }
}
