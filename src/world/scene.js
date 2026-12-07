import * as THREE from 'three';

/** Size of the play grid, in world units. 60 x 60 cells of 1 unit each. */
export const GRID_SIZE = 60;

/**
 * Builds the world: sky-ish background, lighting, a 60 x 60 grid and a box
 * sitting on it.
 *
 * @param {THREE.Scene} scene
 * @returns {{ grid: THREE.GridHelper, box: THREE.Mesh, group: THREE.Group }}
 */
export function buildWorld(scene) {
  scene.background = new THREE.Color('#0d1220');
  scene.fog = new THREE.Fog('#0d1220', 55, 140);

  // ---- Lighting -----------------------------------------------------------
  const hemi = new THREE.HemisphereLight('#bfd9ff', '#1a2333', 1.1);
  scene.add(hemi);

  const sun = new THREE.DirectionalLight('#ffffff', 2.2);
  sun.position.set(14, 24, 10);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.camera.near = 1;
  sun.shadow.camera.far = 90;
  sun.shadow.camera.left = -30;
  sun.shadow.camera.right = 30;
  sun.shadow.camera.top = 30;
  sun.shadow.camera.bottom = -30;
  sun.shadow.bias = -0.0005;
  scene.add(sun);

  const fill = new THREE.DirectionalLight('#ff8fc7', 0.35);
  fill.position.set(-18, 10, -16);
  scene.add(fill);

  const group = new THREE.Group();
  group.name = 'World';
  scene.add(group);

  // ---- Ground -------------------------------------------------------------
  // A soft shadow catcher just under the grid.
  const ground = new THREE.Mesh(
    new THREE.PlaneGeometry(GRID_SIZE * 4, GRID_SIZE * 4),
    new THREE.ShadowMaterial({ color: '#000000', opacity: 0.35 })
  );
  ground.rotation.x = -Math.PI / 2;
  ground.position.y = -0.002;
  ground.receiveShadow = true;
  group.add(ground);

  // ---- 60 x 60 grid -------------------------------------------------------
  const grid = new THREE.GridHelper(GRID_SIZE, GRID_SIZE, '#6f8bff', '#2a3450');
  grid.name = 'Grid60x60';
  grid.material.transparent = true;
  grid.material.opacity = 0.9;
  grid.material.depthWrite = false;
  group.add(grid);

  // A slightly bolder border so the 60x60 extent reads clearly.
  const half = GRID_SIZE / 2;
  const borderGeo = new THREE.BufferGeometry().setFromPoints([
    new THREE.Vector3(-half, 0, -half),
    new THREE.Vector3(half, 0, -half),
    new THREE.Vector3(half, 0, half),
    new THREE.Vector3(-half, 0, half),
    new THREE.Vector3(-half, 0, -half),
  ]);
  const border = new THREE.Line(
    borderGeo,
    new THREE.LineBasicMaterial({ color: '#8fa8ff', transparent: true, opacity: 0.8 })
  );
  border.position.y = 0.001;
  group.add(border);

  // ---- Box ----------------------------------------------------------------
  const boxSize = 4;
  const box = new THREE.Mesh(
    new THREE.BoxGeometry(boxSize, boxSize, boxSize),
    new THREE.MeshStandardMaterial({
      color: '#ff7ab8',
      roughness: 0.35,
      metalness: 0.05,
    })
  );
  box.name = 'Box';
  box.position.set(0, boxSize / 2, 0);
  box.castShadow = true;
  box.receiveShadow = true;
  group.add(box);

  const edges = new THREE.LineSegments(
    new THREE.EdgesGeometry(box.geometry),
    new THREE.LineBasicMaterial({ color: '#ffd7ea', transparent: true, opacity: 0.65 })
  );
  box.add(edges);

  return { group, grid, box, sun };
}
