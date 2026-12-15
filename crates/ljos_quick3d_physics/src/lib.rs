//! `QtQuick3D.Physics`: a world that moves the nodes of a scene.
//!
//! The simulating is [`ljos_physics`]'s, and nothing of it shows outside this
//! crate: an application that does not ask for the module does not link the
//! engine. Everything here is reactive. A body says what it is by one effect
//! that reads its shapes, material and the rest ([`bodies::Spec`]), and the
//! world wakes when one changes; while nothing can move, the world asks for
//! no frames at all. Joints are told the same way ([`joints::JointSpec`]).

mod bodies;
mod joints;
mod shapes;
mod world;

pub use bodies::{
    CharacterController, DynamicRigidBody, PhysicsBody, PhysicsMaterial, PhysicsNode,
    StaticRigidBody, TriggerBody,
};
pub use joints::{
    DistanceJoint, FixedJoint, PhysicsJoint, PrismaticJoint, RevoluteJoint, SphericalJoint,
};
pub use shapes::{
    BoxShape, CapsuleShape, CollisionShape, ConvexMeshShape, HeightFieldShape, MeshShape,
    PlaneShape, SphereShape, TriangleMeshShape,
};
pub use world::PhysicsWorld;

/// Registers the `QtQuick3D.Physics` module with an engine, and Ljós's own
/// name for it, `Ljos.Scene3D.Physics` (docs/DIALECT.md §4.1).
pub fn register(engine: &ljos::Engine) {
    let qt = ljos::module!("QtQuick3D.Physics" 6.0 => [
        PhysicsWorld, PhysicsMaterial, PhysicsNode, PhysicsBody, StaticRigidBody,
        DynamicRigidBody, TriggerBody, CharacterController, CollisionShape, BoxShape,
        SphereShape, CapsuleShape, PlaneShape, MeshShape, ConvexMeshShape,
        TriangleMeshShape, HeightFieldShape, PhysicsJoint, FixedJoint, RevoluteJoint,
        PrismaticJoint, SphericalJoint, DistanceJoint,
    ]);
    // Ljós's name holds the very list Qt's does, so the two cannot drift apart.
    let ljos_names =
        ljos::ljos_engine::ModuleDef::new("Ljos.Scene3D.Physics", "1.0", qt.types.clone());
    engine.register_module(qt);
    engine.register_module(ljos_names);
}
