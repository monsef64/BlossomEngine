//! Editor-only types registered for reflection.
//!
//! Every component derived with `#[derive(Reflect)] #[reflect(Component)]` is picked up by
//! the inspector and the scene serializer automatically, including components that belong
//! to plugins added by the user later. The types below are the ones this editor owns.

use bevy::prelude::*;


/// Registers the editor's own component types with the type registry.
pub fn register_types(app: &mut App) {
    app.register_type::<Name>();
    app.register_type::<Transform>();
    app.register_type::<GlobalTransform>();
    app.register_type::<Visibility>();
    app.register_type::<Mesh3d>();

    // Editor component types (Reflect derived in their modules).
    app.register_type::<crate::entities::ShapeParams>();
    app.register_type::<crate::entities::PrimitiveShape>();
    app.register_type::<crate::entities::GroundPlane>();
    app.register_type::<crate::entities::ProceduralMesh>();
    app.register_type::<crate::persistence::NotInScene>();

    // Renderer components worth exposing in the inspector.
    // (`register_type` is idempotent; Bevy already registered most of these.)
    app.register_type::<PointLight>();
    app.register_type::<DirectionalLight>();
    app.register_type::<SpotLight>();
    app.register_type::<AmbientLight>();
    app.register_type::<Camera>();
    app.register_type::<Camera3d>();
    app.register_type::<StandardMaterial>();
    app.register_type::<MeshMaterial3d<StandardMaterial>>();
}

/// Command version of [`register_types`] so it can be queued from a system.
pub fn register_types_cmd(world: &mut World) {
    use bevy::ecs::reflect::AppTypeRegistry;
    let registry = world.resource::<AppTypeRegistry>().clone();
    {
        let mut registry_write = registry.write();
        registry_write.register::<Name>();
        registry_write.register::<Transform>();
        registry_write.register::<crate::entities::ShapeParams>();
        registry_write.register::<crate::entities::PrimitiveShape>();
        registry_write.register::<crate::entities::ProceduralMesh>();
        registry_write.register::<crate::entities::GroundPlane>();
        registry_write.register::<crate::persistence::NotInScene>();
    }
    collect_addable_types(world);
}

/// Resource used by the inspector to know which types can be added from the menu.
#[derive(Resource, Default)]
pub struct RegisteredTypes {
    pub components: Vec<&'static str>,
}

/// Collects the type paths shown by the "Add component" menu.
pub fn collect_addable_types(world: &mut World) {
    use bevy::ecs::reflect::ReflectComponent;
    use bevy::prelude::AppTypeRegistry;

    let registry = world.resource::<AppTypeRegistry>().read();
    let mut components: Vec<&'static str> = Vec::new();
    for registration in registry.type_registry_iter() {
        if registration.data::<ReflectComponent>().is_some()
            && registration
                .data::<bevy::reflect::std_traits::ReflectDefault>()
                .is_some()
        {
            components.push(registration.type_info().type_path());
        }
    }
    components.sort();
    drop(registry);
    world.insert_resource(RegisteredTypes { components });
}

/// Marker so the editor knows which kinds of components are "advanced" (hidden by default).
pub fn is_advanced(type_path: &str) -> bool {
    type_path.contains("bevy_render")
        || type_path.contains("bevy_pbr::render")
        || type_path.contains("bevy_sprite::render")
        || type_path.contains("bevy_ui")
}

