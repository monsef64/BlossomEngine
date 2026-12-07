import * as THREE from 'three';

/** Size of the play grid, in world units. 60 x 60 cells of 1 unit each. */
export const GRID_SIZE = 60;

/**
 * Builds the static world: a 60 x 60 grid, the hero box, and a few props that
 * make realtime lighting / shadows obvious. Lighting itself lives in
 * `LightingRig` (src/world/lighting.js).
 *
 * @param {THREE.Scene} scene
 * @returns {{ group: THREE.Group, grid: THREE.GridHelper, box: THREE.Mesh,
 *            props: THREE.Object3D[], ground: THREE.Mesh }}
 */
export function buildWorld(scene) {
  const half = GRID_SIZE / 2;

  scene.fog = new THREE.Fog('#3b4a72', 70, 190);

  const group = new THREE.Group();
  group.name = 'World';
  scene.add(group);

  // ---- Ground -------------------------------------------------------------
  // A real material (not a shadow catcher) so it receives light and shadow.
  const ground = new THREE.Mesh(
    new THREE.PlaneGeometry(GRID_SIZE * 3, GRID_SIZE * 3, 1, 1),
    new THREE.MeshStandardMaterial({
      color: '#232a3d',
      roughness: 0.92,
      metalness: 0.02,
    })
  );
  ground.name = 'Ground';
  ground.rotation.x = -Math.PI / 2;
  ground.position.y = -0.01;
  ground.receiveShadow = true;
  group.add(ground);

  // ---- 60 x 60 grid -------------------------------------------------------
  const grid = new THREE.GridHelper(GRID_SIZE, GRID_SIZE, '#9db4ff', '#39456b');
  grid.name = 'Grid60x60';
  grid.material.transparent = true;
  grid.material.opacity = 0.75;
  grid.material.depthWrite = false;
  grid.position.y = 0.002;
  group.add(grid);

  // A bolder border so the 60x60 extent reads clearly.
  const borderGeo = new THREE.BufferGeometry().setFromPoints([
    new THREE.Vector3(-half, 0, -half),
    new THREE.Vector3(half, 0, -half),
    new THREE.Vector3(half, 0, half),
    new THREE.Vector3(-half, 0, half),
    new THREE.Vector3(-half, 0, -half),
  ]);
  const border = new THREE.Line(
    borderGeo,
    new THREE.LineBasicMaterial({ color: '#b7c9ff', transparent: true, opacity: 0.85 })
  );
  border.position.y = 0.004;
  group.add(border);

  // ---- Hero box -----------------------------------------------------------
  const boxSize = 4;
  const box = new THREE.Mesh(
    new THREE.BoxGeometry(boxSize, boxSize, boxSize),
    new THREE.MeshStandardMaterial({
      color: '#ff7ab8',
      roughness: 0.32,
      metalness: 0.12,
      envMapIntensity: 0.9,
    })
  );
  box.name = 'Box';
  box.position.set(0, boxSize / 2, 0);
  box.castShadow = true;
  box.receiveShadow = true;
  group.add(box);

  const edges = new THREE.LineSegments(
    new THREE.EdgesGeometry(box.geometry),
    new THREE.LineBasicMaterial({ color: '#ffd7ea', transparent: true, opacity: 0.5 })
  );
  const boxEdgeScale = 1.001;
  edges.scale.setScalar(boxEdgeScale);
  box.add(edges);

  // ---- Props that read well under moving shadows --------------------------
  const props = [];

  // Spheres of varying roughness so highlights react to the sky env map.
  const sphereMat = new THREE.MeshStandardMaterial({
    color: '#8fe3c8',
    roughness: 0.45,
    metalness: 0.25,
  });
  const chromeMat = new THREE.MeshStandardMaterial({
    color: '#cbd5ff',
    roughness: 0.08,
    metalness: 1,
  });

  const sphereA = new THREE.Mesh(new THREE.SphereGeometry(2.2, 48, 32), sphereMat);
  sphereA.position.set(-9, 2.2, 6);
  sphereA.castShadow = true;
  sphereA.receiveShadow = true;
  group.add(sphereA);
  props.push(sphereA);

  const sphereB = new THREE.Mesh(new THREE.SphereGeometry(1.4, 48, 32), chromeMat);
  sphereB.position.set(9, 1.4, -7);
  sphereB.castShadow = true;
  sphereB.receiveShadow = true;
  group.add(sphereB);
  props.push(sphereB);

  // Columns of varying height cast long, readable shadows across the grid.
  const columnMat = new THREE.MeshStandardMaterial({
    color: '#6f8bff',
    roughness: 0.6,
    metalness: 0.05,
  });
  for (let i = 0; i < 5; i++) {
    const h = 2 + (i % 3) * 1.8;
    const column = new THREE.Mesh(new THREE.BoxGeometry(1.6, h, 1.6), columnMat);
    column.position.set(-18 + i * 3.2, h / 2, -13);
    column.castShadow = true;
    column.receiveShadow = true;
    group.add(column);
    props.push(column);
  }

  // A low wall so shadows sweep across a flat vertical surface too.
  const wall = new THREE.Mesh(
    new THREE.BoxGeometry(14, 3.2, 0.8),
    new THREE.MeshStandardMaterial({ color: '#e6e9f5', roughness: 0.75 })
  );
  wall.position.set(14, 1.6, 14);
  wall.rotation.y = -0.35;
  wall.castShadow = true;
  wall.receiveShadow = true;
  group.add(wall);
  props.push(wall);

  return { group, grid, box, props, ground };
}
