import * as THREE from 'three';
import { Sky } from 'three/addons/objects/Sky.js';

/**
 * Realtime lighting + shadow system.
 *
 * - A physically-based procedural `Sky` dome whose sun is kept in sync with a
 *   real `DirectionalLight` (the "sun"). Moving the sun re-renders the shadow
 *   map every frame, so shadows update in real time.
 * - The sun's shadow frustum is refit around the world bounds each time the sun
 *   moves, which keeps shadow texels dense on a 60x60 grid instead of wasting
 *   the 2048 map on empty space.
 * - Runtime point / spot lights that cast shadows too (`addPointLight`,
 *   `addSpotLight`), each with its own shadow map.
 * - Global shadow quality switching (off / low / medium / high) at runtime.
 */
export class LightingRig {
  /**
   * @param {THREE.Scene} scene
   * @param {THREE.WebGLRenderer} renderer
   * @param {{ worldRadius?: number, onSunChange?: (sun: THREE.Vector3) => void }} [options]
   */
  constructor(scene, renderer, options = {}) {
    this.scene = scene;
    this.renderer = renderer;
    this.worldRadius = options.worldRadius ?? 42;
    this.onSunChange = options.onSunChange ?? null;

    /** 0..1 time of day. 0 = midnight, 0.25 = sunrise, 0.5 = noon, 0.75 = sunset. */
    this.timeOfDay = 0.36;
    /** Seconds of real time for one full day when the cycle is playing. */
    this.dayLength = 120;
    this.autoAdvance = false;
    this.shadowsEnabled = true;
    this.quality = 'high';

    this.sunDirection = new THREE.Vector3();
    this._sunColor = new THREE.Color();
    this._skyColor = new THREE.Color();
    this._groundColor = new THREE.Color();
    this._sunPos = new THREE.Vector3(60, 80, 40);

    // Sky must exist before the sun so the environment can be baked from it.
    this.scene.environmentIntensity = 0.22;
    this._envScene = new THREE.Scene();
    this._pmrem = new THREE.PMREMGenerator(renderer);
    this._envTarget = null;
    this._lastEnvElevation = -999;
    this._lastEnvAzimuth = -999;
    this._lastEnvBake = 0;

    this._buildSky();
    this._buildSun();
    this._buildAmbient();

    /** @type {THREE.Light[]} */
    this.extraLights = [];

    this.setQuality('high');
    this.setTimeOfDay(this.timeOfDay);
  }

  // ---- construction --------------------------------------------------------

  _buildSky() {
    this.sky = new Sky();
    this.sky.name = 'Sky';
    this.sky.scale.setScalar(1200);
    this.scene.add(this.sky);

    const u = this.sky.material.uniforms;
    u.turbidity.value = 4.5;
    u.rayleigh.value = 1.6;
    u.mieCoefficient.value = 0.005;
    u.mieDirectionalG.value = 0.82;
    u.sunPosition.value.copy(this.sunDirection);
    u.showSunDisc.value = 1;
    u.cloudCoverage.value = 0.35;
    u.cloudDensity.value = 0.35;

    // Keep the sky from being fogged out.
    this.sky.material.fog = false;
    this.sky.frustumCulled = false;
  }

  _buildSun() {
    const sun = new THREE.DirectionalLight('#ffffff', 2.2);
    sun.name = 'Sun';
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.02;
    sun.shadow.camera.near = 0.5;
    sun.shadow.camera.far = 300;
    sun.shadow.blurSamples = 12;
    sun.shadow.radius = 1.5;

    // Light target defaults to the origin; the shadow camera looks down it.
    this.scene.add(sun.target);
    this.scene.add(sun);
    this.sun = sun;
  }

  _buildAmbient() {
    this.hemi = new THREE.HemisphereLight('#bfd9ff', '#1a2333', 0.9);
    this.hemi.name = 'Hemisphere';
    this.scene.add(this.hemi);

    // A soft "bounce" from the ground keeps the shadowed side readable.
    this.bounce = new THREE.DirectionalLight('#8fa8ff', 0.18);
    this.bounce.name = 'Bounce';
    this.bounce.position.set(-20, -8, -14);
    this.scene.add(this.bounce);
  }

  // ---- sun / time of day ---------------------------------------------------

  /**
   * Set the sun elevation and azimuth in degrees. `elevation` 0 = horizon,
   * 90 = straight up.
   *
   * @param {number} elevationDeg
   * @param {number} azimuthDeg
   */
  setSun(elevationDeg, azimuthDeg) {
    const phi = THREE.MathUtils.degToRad(90 - elevationDeg);
    const theta = THREE.MathUtils.degToRad(azimuthDeg);
    this.sunDirection.setFromSphericalCoords(1, phi, theta);

    this.sky.material.uniforms.sunPosition.value.copy(this.sunDirection);

    // Keep the light far away but inside the shadow camera's far plane.
    this._sunPos.copy(this.sunDirection).multiplyScalar(120);
    this.sun.position.copy(this._sunPos);
    this.sun.target.position.set(0, 0, 0);
    this.sun.target.updateMatrixWorld();

    this._fitShadowCamera();
    this._updateSunColor(elevationDeg);
    this._updateEnvironment(elevationDeg, azimuthDeg);

    this.onSunChange?.(this.sunDirection);
    return this;
  }

  /**
   * Drive the whole rig from a 0..1 time of day, animating the sun across the
   * sky and blending its colour / intensity through sunrise, noon and dusk.
   *
   * @param {number} t 0..1 (wraps)
   */
  setTimeOfDay(t) {
    this.timeOfDay = ((t % 1) + 1) % 1;

    // Angle around the sky: t=0.25 -> sunrise (east), t=0.5 -> noon.
    const angle = (this.timeOfDay - 0.25) * Math.PI * 2;
    const elevation = Math.sin(angle) * 88; // -88 .. 88 degrees
    const azimuth = 110 + Math.cos(angle) * 55;

    this.setSun(elevation, azimuth);
    this._updateAmbient(elevation);
    return this;
  }

  /** Convenience: set time of day in hours (0-24). */
  setTimeOfDayHours(hours) {
    return this.setTimeOfDay(hours / 24);
  }

  /** Advance the cycle. Call every frame. */
  update(dt) {
    if (this.autoAdvance) {
      this.setTimeOfDay(this.timeOfDay + dt / this.dayLength);
    }

    // Apply an environment bake that was throttled on a previous frame.
    if (this._envPending) {
      const { elevationDeg, azimuthDeg } = this._envPending;
      this._envPending = null;
      this._updateEnvironment(elevationDeg, azimuthDeg);
    }
  }

  _updateSunColor(elevationDeg) {
    const e = THREE.MathUtils.clamp(elevationDeg, -90, 90);

    // Night -> warm sunrise -> white noon, interpolated on elevation.
    if (e <= 0) {
      this._sunColor.set('#ff5b4a');
      this.sun.intensity = 0;
      this.sun.castShadow = false;
    } else {
      const warm = THREE.MathUtils.smoothstep(e, 0, 22); // 0 at horizon -> 1 high
      this._sunColor.set('#ff7d4d').lerp(new THREE.Color('#fff4e2'), warm);
      this.sun.intensity = 3.4 * THREE.MathUtils.smoothstep(e, 0, 30) + 0.15;
      this.sun.castShadow = this.shadowsEnabled && e > 0.5;
    }
    this.sun.color.copy(this._sunColor);

    // Expose the sun as a direction + colour for other systems (e.g. bloom).
    this.sunExposure = THREE.MathUtils.smoothstep(e, -8, 10);
  }

  /**
   * Bake an HDR environment map from the procedural sky so PBR materials get
   * real-time-consistent reflections and ambient light. Regenerated only when
   * the sun has moved enough to matter (keeps the frame budget intact).
   */
  _updateEnvironment(elevationDeg, azimuthDeg) {
    const dE = Math.abs(elevationDeg - this._lastEnvElevation);
    const dA = Math.abs(azimuthDeg - this._lastEnvAzimuth);
    const now = performance.now();
    if (dE < 4 && dA < 6) return;
    if (now - this._lastEnvBake < 100) {
      // Too soon: try again next frame instead of hitching.
      this._envPending = { elevationDeg, azimuthDeg };
      return;
    }
    this._lastEnvBake = now;
    this._lastEnvElevation = elevationDeg;
    this._lastEnvAzimuth = azimuthDeg;

    // Temporarily move the sky into the bake scene, then put it back.
    const parent = this.sky.parent;
    if (parent) parent.remove(this.sky);
    this._envScene.add(this.sky);
    const showDisc = this.sky.material.uniforms.showSunDisc.value;
    this.sky.material.uniforms.showSunDisc.value = 0;

    const target = this._pmrem.fromScene(this._envScene, 0, 1, 4000);
    this.sky.material.uniforms.showSunDisc.value = showDisc;

    this._envScene.remove(this.sky);
    if (parent) parent.add(this.sky);

    this._envTarget?.dispose();
    this._envTarget = target;
    this.scene.environment = target.texture;
  }

  _updateAmbient(elevationDeg) {
    const day = THREE.MathUtils.smoothstep(elevationDeg, -12, 18);
    const dusk = 1 - Math.abs(THREE.MathUtils.smoothstep(elevationDeg, -3, 14) * 2 - 1);

    this._skyColor.set('#0a1024').lerp(new THREE.Color('#bfd9ff'), day);
    this._groundColor.set('#05070f').lerp(new THREE.Color('#1a2333'), day);
    this.hemi.color.copy(this._skyColor);
    this.hemi.groundColor.copy(this._groundColor);
    this.hemi.intensity = 0.22 + day * 0.85;

    this.bounce.color.set('#ff9bd0').lerp(new THREE.Color('#8fa8ff'), day);
    this.bounce.intensity = 0.1 + dusk * 0.22;

    // Scene background/fog tint follows the sky so the horizon blends.
    const night = new THREE.Color('#070a14');
    const horizon = new THREE.Color('#3b4a72').lerp(new THREE.Color('#7f9dcc'), day);
    horizon.lerp(new THREE.Color('#ff8a5c'), dusk * 0.55);
    this.scene.background = night.clone().lerp(horizon, Math.max(day, dusk * 0.8) * 0.35 + 0.2);

    if (this.scene.fog) {
      this.scene.fog.color.copy(this.scene.background);
    }

    // Stronger reflections at dusk/dawn, calmer at noon.
    this.scene.environmentIntensity = 0.12 + dusk * 0.3;
  }

  /**
   * Refit the directional shadow camera around the world so the 2048 map is
   * used efficiently no matter where the sun is.
   */
  _fitShadowCamera() {
    const cam = this.sun.shadow.camera;
    const r = this.worldRadius;

    cam.left = -r;
    cam.right = r;
    cam.top = r;
    cam.bottom = -r;
    // Sun sits ~120 units out; make sure every shadow caster fits in range.
    cam.near = 20;
    cam.far = 120 + r * 2;
    cam.updateProjectionMatrix();

    // Snap the shadow camera to texel increments to stop shadow shimmer while
    // the sun moves continuously (stabilised shadows).
    const texel = (r * 2) / this.sun.shadow.mapSize.x;
    const q = (v) => Math.round(v / texel) * texel;
    this.sun.position.set(q(this._sunPos.x), q(this._sunPos.y), q(this._sunPos.z));
    this.sun.target.position.set(0, 0, 0);
    this.sun.target.updateMatrixWorld();
  }

  // ---- runtime lights ------------------------------------------------------

  /**
   * Add a shadow-casting point light.
   *
   * @param {{ position?: [number, number, number], color?: string, intensity?: number,
   *           distance?: number, shadow?: boolean }} [options]
   * @returns {THREE.PointLight}
   */
  addPointLight(options = {}) {
    const light = new THREE.PointLight(
      options.color ?? '#7dd3fc',
      options.intensity ?? 40,
      options.distance ?? 60,
      1.7
    );
    light.castShadow = options.shadow !== false;
    light.shadow.mapSize.set(1024, 1024);
    light.shadow.camera.near = 0.4;
    light.shadow.camera.far = options.distance ?? 60;
    light.shadow.bias = -0.003;
    light.shadow.normalBias = 0.03;
    if (options.position) light.position.fromArray(options.position);
    this.scene.add(light);
    this.extraLights.push(light);
    return light;
  }

  /**
   * Add a shadow-casting spot light, optionally aimed at a target.
   *
   * @param {{ position?: [number, number, number], target?: [number, number, number],
   *           color?: string, intensity?: number, angle?: number, penumbra?: number,
   *           distance?: number, shadow?: boolean }} [options]
   * @returns {THREE.SpotLight}
   */
  addSpotLight(options = {}) {
    const light = new THREE.SpotLight(
      options.color ?? '#ffd166',
      options.intensity ?? 260,
      options.distance ?? 80,
      options.angle ?? THREE.MathUtils.degToRad(32),
      options.penumbra ?? 0.45,
      1.6
    );
    light.castShadow = options.shadow !== false;
    light.shadow.mapSize.set(1024, 1024);
    light.shadow.camera.near = 0.5;
    light.shadow.camera.far = options.distance ?? 80;
    light.shadow.bias = -0.002;
    light.shadow.normalBias = 0.03;
    if (options.position) light.position.fromArray(options.position);
    if (options.target) light.target.position.fromArray(options.target);
    this.scene.add(light);
    this.scene.add(light.target);
    this.extraLights.push(light);
    return light;
  }

  removeLight(light) {
    this.scene.remove(light);
    if (light.target) this.scene.remove(light.target);
    light.dispose?.();
    light.shadow?.map?.dispose();
    const i = this.extraLights.indexOf(light);
    if (i !== -1) this.extraLights.splice(i, 1);
  }

  // ---- quality -------------------------------------------------------------

  /**
   * @param {'off'|'low'|'medium'|'high'} quality
   */
  setQuality(quality) {
    this.quality = quality;
    const on = quality !== 'off';
    this.shadowsEnabled = on;

    const sizes = { low: 512, medium: 1024, high: 2048, off: 2048 };
    const size = sizes[quality] ?? 2048;

    const nextType = quality === 'high' ? THREE.PCFSoftShadowMap : THREE.PCFShadowMap;
    const typeChanged = this.renderer.shadowMap.type !== nextType;
    this.renderer.shadowMap.enabled = on;
    this.renderer.shadowMap.type = nextType;
    // Shadow type is baked into every material's shader: force a recompile.
    if (typeChanged) this._refreshMaterials();

    if (this.sun.shadow.mapSize.x !== size) {
      this.sun.shadow.mapSize.set(size, size);
      this.sun.shadow.map?.dispose();
      this.sun.shadow.map = null;
    }
    this.sun.castShadow = on;
    this._fitShadowCamera();

    for (const light of this.extraLights) {
      light.castShadow = on;
    }
    return this;
  }

  _refreshMaterials() {
    this.scene.traverse((object) => {
      const material = object.material;
      if (!material) return;
      const list = Array.isArray(material) ? material : [material];
      for (const m of list) m.needsUpdate = true;
    });
  }

  dispose() {
    this.scene.remove(this.sky);
    this.sky.geometry.dispose();
    this.sky.material.dispose();
    this.scene.remove(this.sun, this.sun.target, this.hemi, this.bounce);
    this.sun.shadow.map?.dispose();
    this._envTarget?.dispose();
    this._pmrem.dispose();
    for (const light of [...this.extraLights]) this.removeLight(light);
  }
}
