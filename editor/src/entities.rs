//! Procedural primitives, material presets and the starter scene.
//!
//! Meshes are regenerated from [`ShapeParams`] so the inspector can tweak dimensions;
//! the starters share cached handles through [`MeshLibrary`].

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use std::collections::HashMap;

use crate::persistence::SceneUuid;

/// The primitive families the editor can spawn.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Default, Reflect)]
#[reflect(Component, Default)]
pub enum PrimitiveShape {
    #[default]
    Cube,
    Sphere,
    Cylinder,
    Cone,
    Plane,
    Torus,
    Capsule,
}

impl PrimitiveShape {
    pub fn all() -> [PrimitiveShape; 7] {
        [
            PrimitiveShape::Cube,
            PrimitiveShape::Sphere,
            PrimitiveShape::Cylinder,
            PrimitiveShape::Cone,
            PrimitiveShape::Plane,
            PrimitiveShape::Torus,
            PrimitiveShape::Capsule,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            PrimitiveShape::Cube => "Cube",
            PrimitiveShape::Sphere => "Sphere",
            PrimitiveShape::Cylinder => "Cylinder",
            PrimitiveShape::Cone => "Cone",
            PrimitiveShape::Plane => "Plane",
            PrimitiveShape::Torus => "Torus",
            PrimitiveShape::Capsule => "Capsule",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            PrimitiveShape::Cube => "▢",
            PrimitiveShape::Sphere => "●",
            PrimitiveShape::Cylinder => "▮",
            PrimitiveShape::Cone => "▲",
            PrimitiveShape::Plane => "▬",
            PrimitiveShape::Torus => "◎",
            PrimitiveShape::Capsule => "⬬",
        }
    }

    /// Default parameters: (label a, value a, label b, value b).
    pub fn defaults(self) -> (&'static str, f32, &'static str, f32) {
        match self {
            PrimitiveShape::Cube => ("Size", 1.0, "Height", 1.0),
            PrimitiveShape::Sphere => ("Radius", 0.5, "Segments", 28.0),
            PrimitiveShape::Cylinder => ("Radius", 0.5, "Height", 1.0),
            PrimitiveShape::Cone => ("Radius", 0.5, "Height", 1.0),
            PrimitiveShape::Plane => ("Width", 12.0, "Depth", 12.0),
            PrimitiveShape::Torus => ("Inner", 0.3, "Outer", 0.55),
            PrimitiveShape::Capsule => ("Radius", 0.4, "Length", 1.2),
        }
    }
}

/// Parameters used to rebuild a procedural mesh when they change.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component, Default)]
pub struct ShapeParams {
    pub shape: PrimitiveShape,
    pub a: f32,
    pub b: f32,
}

impl Default for ShapeParams {
    fn default() -> Self {
        Self::new(PrimitiveShape::Cube)
    }
}

impl ShapeParams {
    pub fn new(shape: PrimitiveShape) -> Self {
        let (_, a, _, b) = shape.defaults();
        Self { shape, a, b }
    }

    /// Conservative bounding radius around the entity origin, used for picking and for
    /// framing the camera on an entity. Never underestimates the mesh's extent.
    pub fn bounding_radius(&self) -> f32 {
        let a = self.a.max(0.01);
        let b = self.b.max(0.01);
        match self.shape {
            PrimitiveShape::Cube => (Vec3::new(a, b, a) * 0.5).length(),
            PrimitiveShape::Sphere => a,
            PrimitiveShape::Cylinder | PrimitiveShape::Cone => (a * a + (b * 0.5) * (b * 0.5)).sqrt(),
            PrimitiveShape::Plane => (a * 0.5).hypot(b * 0.5),
            PrimitiveShape::Torus => b.max(a + 0.02),
            PrimitiveShape::Capsule => a + b * 0.5,
        }
    }

    /// Builds the Bevy mesh for the current parameters.
    pub fn build_mesh(&self) -> Mesh {
        let a = self.a.max(0.01);
        let b = self.b.max(0.01);
        match self.shape {
            PrimitiveShape::Cube => Cuboid::new(a, b, a).into(),
            PrimitiveShape::Sphere => {
                let sectors = b.clamp(6.0, 96.0) as u32;
                let stacks = (sectors / 2).max(3);
                Sphere::new(a).mesh().uv(sectors, stacks)
            }
            PrimitiveShape::Cylinder => Cylinder::new(a, b).into(),
            PrimitiveShape::Cone => Cone {
                radius: a,
                height: b,
            }
            .into(),
            PrimitiveShape::Plane => Plane3d::default().mesh().size(a, b).into(),
            PrimitiveShape::Torus => Torus::new(a, b.max(a + 0.02)).into(),
            PrimitiveShape::Capsule => Capsule3d::new(a, b).into(),
        }
    }
}

/// Marks a mesh whose geometry comes from [`ShapeParams`].
///
/// The material *name* is stored here (rather than only as a handle) so a scene can be
/// saved without serializing asset handles and the mesh/material rebuilt on load.
#[derive(Component, Clone, Default, Reflect)]
#[reflect(Component, Default)]
pub struct ProceduralMesh {
    pub material: String,
}

impl ProceduralMesh {
    pub fn new(material: impl Into<String>) -> Self {
        Self {
            material: material.into(),
        }
    }
}

/// Named material presets shown in the create menu and asset browser.
pub const MATERIAL_PRESETS: &[(&str, Color)] = &[
    ("Blossom", Color::srgb(0.94, 0.52, 0.66)),
    ("Mint", Color::srgb(0.44, 0.83, 0.69)),
    ("Amber", Color::srgb(0.95, 0.72, 0.32)),
    ("Coral", Color::srgb(0.92, 0.42, 0.36)),
    ("Ice", Color::srgb(0.62, 0.78, 0.95)),
    ("Violet", Color::srgb(0.64, 0.55, 0.94)),
    ("Slate", Color::srgb(0.42, 0.46, 0.55)),
    // Matte, dark floor colour: the starter scene's ground plane uses this by name so a
    // saved scene rebuilds with the same look (`ProceduralMesh.material` stores the name).
    ("Ground", Color::srgb(0.15, 0.16, 0.20)),
    ("Charcoal", Color::srgb(0.16, 0.17, 0.20)),
    ("Chalk", Color::srgb(0.88, 0.89, 0.92)),
];

/// Cached handles shared by every spawner.
#[derive(Resource, Default)]
pub struct MeshLibrary {
    pub materials: HashMap<String, Handle<StandardMaterial>>,
}

impl MeshLibrary {
    pub fn ensure(&mut self, materials: &mut Assets<StandardMaterial>) {
        for (name, color) in MATERIAL_PRESETS {
            self.materials.entry(name.to_string()).or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: *color,
                    perceptual_roughness: 0.42,
                    metallic: 0.02,
                    ..default()
                })
            });
        }
    }

    pub fn material(&self, name: &str) -> Option<Handle<StandardMaterial>> {
        self.materials.get(name).cloned()
    }
}

/// Light kinds available in the create menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightPreset {
    Point,
    Directional,
    Spot,
}

/// Marks the ground plane so the inspector can hide its mesh params.
#[derive(Component, Default, Reflect)]
#[reflect(Component, Default)]
pub struct GroundPlane;

/// Spawns a game camera with a translucent body gizmo (never saved).
pub fn spawn_game_camera(world: &mut World, translation: Vec3) -> Entity {
    let body_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(Cuboid::new(0.5, 0.34, 0.7));
    let body_material = world.resource_mut::<Assets<StandardMaterial>>().add(
        StandardMaterial {
            base_color: Color::srgba(0.38, 0.68, 1.0, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        },
    );

    let body = world
        .spawn((
            Mesh3d(body_mesh),
            MeshMaterial3d(body_material),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            crate::persistence::NotInScene,
        ))
        .id();

    let camera = world
        .spawn((
            Name::new("Camera"),
            Transform::from_translation(translation).looking_at(Vec3::ZERO, Vec3::Y),
            Camera3d::default(),
            Camera {
                order: 1,
                is_active: false,
                ..default()
            },
            SceneUuid::default(),
        ))
        .id();
    world.entity_mut(camera).add_child(body);
    camera
}

/// Builds the default starter scene: floor, hero shapes, key/rim lights, ambient light.
pub fn build_starter_scene(world: &mut World) {
    // ---- ambient ----
    world.insert_resource(AmbientLight {
        color: Color::srgb(0.72, 0.78, 1.0),
        brightness: 420.0,
        ..default()
    });

    // ---- floor ----
    let ground_params = ShapeParams {
        shape: PrimitiveShape::Plane,
        a: 60.0,
        b: 60.0,
    };
    let floor_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(ground_params.build_mesh());
    let mut library = world.remove_resource::<MeshLibrary>().unwrap_or_default();
    let floor_material = {
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        library.ensure(&mut materials);
        library
            .material("Ground")
            .expect("the Ground preset is registered by `ensure`")
    };
    world.insert_resource(library);
    world.spawn((
        Name::new("Ground"),
        SceneUuid::default(),
        Transform::from_xyz(0.0, 0.0, 0.0),
        Mesh3d(floor_mesh),
        MeshMaterial3d(floor_material),
        ground_params,
        GroundPlane,
        // Rebuilt from this name on load, so the floor keeps its colour across a round-trip.
        ProceduralMesh::new("Ground"),
        NotShadowCaster,
    ));

    // ---- hero shapes ----
    spawn_shape(world, PrimitiveShape::Cube, "Blossom", Vec3::new(0.0, 0.5, 0.0));
    spawn_shape(world, PrimitiveShape::Sphere, "Mint", Vec3::new(-2.7, 0.5, 1.3));
    spawn_shape(
        world,
        PrimitiveShape::Cylinder,
        "Amber",
        Vec3::new(2.6, 0.5, -0.7),
    );
    spawn_shape(
        world,
        PrimitiveShape::Torus,
        "Violet",
        Vec3::new(1.5, 0.6, 2.3),
    );

    // ---- lights ----
    world.spawn((
        Name::new("Key Light"),
        SceneUuid::default(),
        DirectionalLight {
            illuminance: 11_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 9.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    world.spawn((
        Name::new("Rim Light"),
        SceneUuid::default(),
        PointLight {
            color: Color::srgb(0.55, 0.72, 1.0),
            intensity: 120_000.0,
            range: 24.0,
            ..default()
        },
        Transform::from_xyz(-4.5, 3.4, -4.0),
    ));
}

/// Spawns a named primitive with a preset material.
pub fn spawn_shape(
    world: &mut World,
    shape: PrimitiveShape,
    material: &str,
    translation: Vec3,
) -> Entity {
    let mut library = world.remove_resource::<MeshLibrary>().unwrap_or_default();
    let params = ShapeParams::new(shape);
    let mesh = {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        meshes.add(params.build_mesh())
    };
    let material_handle = {
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        library.ensure(&mut materials);
        library
            .material(material)
            .or_else(|| library.material("Blossom"))
            .expect("presets registered")
    };
    world.insert_resource(library);
    world
        .spawn((
            Name::new(format!("{} {}", material, shape.label())),
            SceneUuid::default(),
            Transform::from_translation(translation),
            Mesh3d(mesh),
            MeshMaterial3d(material_handle),
            params,
            ProceduralMesh::new(material),
        ))
        .id()
}
