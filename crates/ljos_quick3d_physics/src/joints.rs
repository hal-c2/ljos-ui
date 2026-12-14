//! The joints that tie two bodies, or a body and the world, together.
//!
//! A joint is no node and has no scene: it is in the world its bodies are
//! in. Like a body it says what it is by one effect ([`JointSpec`]), and the
//! worlds wake when that changes; each world then joins in its sim what it
//! holds both ends of.

use std::cell::RefCell;
use std::rc::Rc;

use ljos::prelude::*;
use ljos_physics::{Joint, Pose};

use crate::bodies::PhysicsBody;
use crate::world;

/// Every joint there is.
#[derive(Default)]
pub(crate) struct Joints {
    pub all: RefCell<Vec<ObjectId>>,
}

/// What a joint is, for a world.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct JointSpec {
    /// `None` is the world.
    pub a: Option<ObjectId>,
    pub b: Option<ObjectId>,
    pub frame_a: Pose,
    pub frame_b: Pose,
    pub joint: Joint,
}

/// `PhysicsJoint`: what the joints have in common.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "PhysicsJoint", extends = QtObject, uncreatable)]
pub struct PhysicsJoint {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, object = "PhysicsBody")]
    pub body_a: Option<ObjectId>,
    #[ljos(notify, object = "PhysicsBody")]
    pub body_b: Option<ObjectId>,
    #[ljos(notify)]
    pub position_a: Vector3d,
    #[ljos(notify)]
    pub position_b: Vector3d,
    #[ljos(notify)]
    pub orientation_a: Quaternion,
    #[ljos(notify)]
    pub orientation_b: Quaternion,
    #[ljos(skip)]
    pub(crate) spec: Option<Rc<JointSpec>>,
}

#[ljos_impl]
impl PhysicsJoint {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        install(cx.engine, cx.this)
    }
}

/// `FixedJoint`: the two frames stay together.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "FixedJoint", extends = PhysicsJoint)]
pub struct FixedJoint {
    #[ljos(base)]
    pub joint: PhysicsJoint,
}

/// `RevoluteJoint`: a hinge about the frames' x axis.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "RevoluteJoint", extends = PhysicsJoint)]
pub struct RevoluteJoint {
    #[ljos(base)]
    pub joint: PhysicsJoint,
    /// In radians, as all the joints' angles are.
    #[ljos(notify)]
    pub angular_limit_lower: f64,
    #[ljos(notify)]
    pub angular_limit_upper: f64,
    #[ljos(notify)]
    pub enable_angular_limit: bool,
}

impl Default for RevoluteJoint {
    fn default() -> Self {
        RevoluteJoint {
            joint: PhysicsJoint::default(),
            angular_limit_lower: -std::f64::consts::FRAC_PI_2,
            angular_limit_upper: std::f64::consts::FRAC_PI_2,
            enable_angular_limit: false,
        }
    }
}

/// `PrismaticJoint`: a slide along the frames' x axis, always within its
/// limits.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "PrismaticJoint", extends = PhysicsJoint)]
pub struct PrismaticJoint {
    #[ljos(base)]
    pub joint: PhysicsJoint,
    #[ljos(notify)]
    pub lower_limit: f64,
    #[ljos(notify)]
    pub upper_limit: f64,
}

impl Default for PrismaticJoint {
    fn default() -> Self {
        PrismaticJoint {
            joint: PhysicsJoint::default(),
            lower_limit: -1.0e6,
            upper_limit: 1.0e6,
        }
    }
}

/// `SphericalJoint`: a ball in a socket.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "SphericalJoint", extends = PhysicsJoint)]
pub struct SphericalJoint {
    #[ljos(base)]
    pub joint: PhysicsJoint,
    #[ljos(notify)]
    pub cone_limit_y: f64,
    #[ljos(notify)]
    pub cone_limit_z: f64,
    #[ljos(notify)]
    pub enable_cone_limit: bool,
}

impl Default for SphericalJoint {
    fn default() -> Self {
        SphericalJoint {
            joint: PhysicsJoint::default(),
            cone_limit_y: std::f64::consts::FRAC_PI_2,
            cone_limit_z: std::f64::consts::FRAC_PI_2,
            enable_cone_limit: false,
        }
    }
}

/// `DistanceJoint`: the frames no nearer than `minDistance` and no further
/// than `maxDistance`, each when it is more than 0.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D.Physics", name = "DistanceJoint", extends = PhysicsJoint)]
pub struct DistanceJoint {
    #[ljos(base)]
    pub joint: PhysicsJoint,
    #[ljos(notify)]
    pub min_distance: f64,
    #[ljos(notify)]
    pub max_distance: f64,
}

fn frame(e: &Engine, me: ObjectId, position: Prop<Vector3d>, turn: Prop<Quaternion>) -> Pose {
    let p = e.get(me, position).unwrap_or_default();
    let q = e.get(me, turn).unwrap_or_default();
    Pose {
        position: [p.x, p.y, p.z],
        rotation: [q.scalar, q.x, q.y, q.z],
    }
}

fn read_spec(e: &Engine, me: ObjectId) -> Option<JointSpec> {
    let f = |p| e.get(me, p).unwrap_or(0.0) as f32;
    let joint = if e.is::<FixedJoint>(me) {
        Joint::Fixed
    } else if e.is::<RevoluteJoint>(me) {
        let limit = [
            f(RevoluteJoint::ANGULAR_LIMIT_LOWER),
            f(RevoluteJoint::ANGULAR_LIMIT_UPPER),
        ];
        let on = e
            .get(me, RevoluteJoint::ENABLE_ANGULAR_LIMIT)
            .unwrap_or(false);
        Joint::Revolute {
            limit: on.then_some(limit),
        }
    } else if e.is::<PrismaticJoint>(me) {
        Joint::Prismatic {
            limits: [
                f(PrismaticJoint::LOWER_LIMIT),
                f(PrismaticJoint::UPPER_LIMIT),
            ],
        }
    } else if e.is::<SphericalJoint>(me) {
        let cone = [
            f(SphericalJoint::CONE_LIMIT_Y),
            f(SphericalJoint::CONE_LIMIT_Z),
        ];
        let on = e
            .get(me, SphericalJoint::ENABLE_CONE_LIMIT)
            .unwrap_or(false);
        Joint::Spherical {
            cone: on.then_some(cone),
        }
    } else if e.is::<DistanceJoint>(me) {
        Joint::Distance {
            min: f(DistanceJoint::MIN_DISTANCE),
            max: f(DistanceJoint::MAX_DISTANCE),
        }
    } else {
        return None;
    };
    let body = |p| {
        e.get(me, p)
            .ok()
            .flatten()
            .filter(|b| e.is::<PhysicsBody>(*b))
    };
    Some(JointSpec {
        a: body(PhysicsJoint::BODY_A),
        b: body(PhysicsJoint::BODY_B),
        frame_a: frame(e, me, PhysicsJoint::POSITION_A, PhysicsJoint::ORIENTATION_A),
        frame_b: frame(e, me, PhysicsJoint::POSITION_B, PhysicsJoint::ORIENTATION_B),
        joint,
    })
}

/// Makes `me` known to the worlds, and has its effect say what it is from
/// now on.
fn install(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    e.extension::<Joints>().all.borrow_mut().push(me);
    e.connect_by_name(me, "destroyed", move |e, _| {
        e.extension::<Joints>()
            .all
            .borrow_mut()
            .retain(|j| *j != me);
        world::wake_all(e);
    })?;
    e.effect_in(me, move |e| {
        let spec = read_spec(e, me);
        let changed = e
            .untrack(|| e.with(me, |j: &PhysicsJoint| j.spec.as_deref() != spec.as_ref()))
            .unwrap_or(false);
        if changed {
            let _ = e.with_mut(me, |j: &mut PhysicsJoint| j.spec = spec.map(Rc::new));
            e.untrack(|| world::wake_all(e));
        }
    })?;
    world::wake_all(e);
    Ok(())
}

/// Every live joint and what it is.
pub(crate) fn all(e: &Engine) -> Vec<(ObjectId, Rc<JointSpec>)> {
    let joints = e.extension::<Joints>().all.borrow().clone();
    joints
        .into_iter()
        .filter(|j| e.is_alive(*j))
        .filter_map(|j| {
            let spec = e
                .with(j, |j: &PhysicsJoint| j.spec.clone())
                .ok()
                .flatten()?;
            Some((j, spec))
        })
        .collect()
}
