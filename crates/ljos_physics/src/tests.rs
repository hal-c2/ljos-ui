use super::*;

fn world(length: f32) -> World {
    World::new(
        Tuning {
            length,
            ccd: true,
            ..Tuning::default()
        },
        [0.0, -980.7, 0.0],
    )
}

fn part(shape: Shape) -> Part {
    Part {
        shape,
        pose: Pose::default(),
    }
}

fn at(y: f32) -> Pose {
    Pose {
        position: [0.0, y, 0.0],
        ..Pose::default()
    }
}

fn floor(w: &mut World, y: f32) -> BodyId {
    // A plane faces +Z; a quarter turn about X makes that up.
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let f = w.add_body(
        Kind::Static,
        Pose {
            position: [0.0, y, 0.0],
            rotation: [s, -s, 0.0, 0.0],
        },
    );
    w.set_parts(f, vec![part(Shape::Plane)]);
    f
}

#[test]
fn a_body_falls_as_far_as_gravity_says() {
    let mut w = world(100.0);
    let b = w.add_body(Kind::Dynamic, at(0.0));
    w.set_parts(b, vec![part(Shape::Sphere { radius: 1.0 })]);
    for _ in 0..60 {
        w.step(1.0 / 60.0);
    }
    let y = w.pose(b).unwrap().position[1];
    // Half g t² from the steps' own integration, which runs a little ahead.
    assert!((-500.0..-480.0).contains(&y), "fell to {y}");
}

#[test]
fn a_force_lasts_one_step() {
    let mut w = world(100.0);
    w.set_gravity([0.0; 3]);
    let b = w.add_body(Kind::Dynamic, at(0.0));
    w.set_parts(b, vec![part(Shape::Sphere { radius: 1.0 })]);
    w.set_mass(b, Mass::Total(2.0));
    w.command(b, Command::Force([100.0, 0.0, 0.0]));
    w.step(0.01);
    let first = w.linear_velocity(b).unwrap()[0];
    assert!((first - 0.5).abs() < 1e-3, "velocity {first}");
    w.step(0.01);
    assert!((w.linear_velocity(b).unwrap()[0] - first).abs() < 1e-5);
}

#[test]
fn a_small_die_dropped_fast_lands_and_sleeps() {
    // Things a centimetre long measured in centimetres, at a real gravity,
    // with a long step: what tunnels or jitters if tolerances are wrong.
    let mut w = world(1.0);
    let f = floor(&mut w, 0.0);
    let die = w.add_body(Kind::Dynamic, at(300.0));
    w.set_parts(die, vec![part(Shape::Box { half: [1.0; 3] })]);
    w.set_mass(die, Mass::Density(1.13));
    let mut touched = 0;
    let mut steps = 0;
    while !w.is_sleeping(die) && steps < 2000 {
        let s = w.step(0.02);
        touched += s
            .contacts
            .iter()
            .filter(|c| (c.a == f && c.b == die) || (c.a == die && c.b == f))
            .count();
        steps += 1;
    }
    assert!(w.is_sleeping(die), "still moving after {steps} steps");
    assert!(touched >= 1);
    let y = w.pose(die).unwrap().position[1];
    assert!((0.9..1.8).contains(&y), "rests at {y}");
    assert!(!w.has_motion());
}

#[test]
fn a_touch_is_told_once_with_points_and_a_normal_towards_a() {
    let mut w = world(10.0);
    w.set_gravity([0.0, -100.0, 0.0]);
    let f = floor(&mut w, 0.0);
    let b = w.add_body(Kind::Dynamic, at(3.0));
    // Not bouncing, so that it touches only once.
    let dull = Material {
        restitution: 0.0,
        ..Material::default()
    };
    w.set_material(b, dull);
    w.set_material(f, dull);
    w.set_parts(b, vec![part(Shape::Box { half: [1.0; 3] })]);
    let mut told = Vec::new();
    for _ in 0..200 {
        told.extend(w.step(0.01).contacts);
    }
    assert_eq!(told.len(), 1, "{told:?}");
    let c = &told[0];
    assert!(!c.positions.is_empty());
    let up = if c.a == b { 1.0 } else { -1.0 };
    assert!(c.normals[0][1] * up > 0.9, "{c:?}");
    assert!(c.a == f || c.b == f);
}

#[test]
fn a_trigger_tells_of_what_comes_in_and_goes_out() {
    let mut w = world(10.0);
    w.set_gravity([0.0; 3]);
    let t = w.add_body(Kind::Trigger, at(0.0));
    w.set_parts(t, vec![part(Shape::Box { half: [1.0; 3] })]);
    let b = w.add_body(Kind::Dynamic, at(3.0));
    w.set_parts(b, vec![part(Shape::Sphere { radius: 0.5 })]);
    w.command(b, Command::LinearVelocity([0.0, -10.0, 0.0]));
    let mut told = Vec::new();
    for _ in 0..100 {
        told.extend(w.step(0.01).triggers);
    }
    assert_eq!(
        told,
        vec![
            TriggerChange {
                trigger: BodyId(t.0),
                other: b,
                entered: true
            },
            TriggerChange {
                trigger: BodyId(t.0),
                other: b,
                entered: false
            }
        ]
    );
}

#[test]
fn a_filter_lets_a_body_through() {
    let mut w = World::new(Tuning::default(), [0.0, -980.0, 0.0]);
    let f = floor(&mut w, 0.0);
    w.set_filter(
        f,
        Filter {
            group: 1,
            ignored: 0,
        },
    );
    w.set_parts(f, vec![part(Shape::Plane)]);
    let b = w.add_body(Kind::Dynamic, at(10.0));
    w.set_filter(
        b,
        Filter {
            group: 0,
            ignored: 1 << 1,
        },
    );
    w.set_parts(b, vec![part(Shape::Sphere { radius: 1.0 })]);
    for _ in 0..60 {
        w.step(1.0 / 60.0);
    }
    assert!(w.pose(b).unwrap().position[1] < -100.0);
}

#[test]
fn a_character_stands_on_the_floor_and_stops_at_a_wall() {
    let mut w = world(100.0);
    floor(&mut w, 0.0);
    let wall = w.add_body(
        Kind::Static,
        Pose {
            position: [50.0, 50.0, 0.0],
            ..Pose::default()
        },
    );
    w.set_parts(
        wall,
        vec![part(Shape::Box {
            half: [10.0, 50.0, 50.0],
        })],
    );
    w.step(0.01);
    let c = w.add_body(Kind::Kinematic, at(30.0));
    let mut last = Moved::default();
    for _ in 0..200 {
        last = w.move_character(c, (10.0, 10.0), 5.0, [1.0, -5.0, 0.0], 0.016);
        w.step(0.016);
    }
    let p = w.pose(c).unwrap().position;
    assert!(p[0] < 30.5 && p[0] > 20.0, "at {p:?}");
    assert!((19.0..21.5).contains(&p[1]), "at {p:?}");
    assert!(last.touches_down);
    assert!(last.touches_side);
}

fn ball(w: &mut World, position: Vec3) -> BodyId {
    let b = w.add_body(
        Kind::Dynamic,
        Pose {
            position,
            ..Pose::default()
        },
    );
    w.set_parts(b, vec![part(Shape::Sphere { radius: 10.0 })]);
    b
}

fn run(w: &mut World, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        w.step(1.0 / 60.0);
    }
}

fn reach(w: &World, b: BodyId, from: Vec3) -> f32 {
    let p = w.pose(b).unwrap().position;
    let d = [p[0] - from[0], p[1] - from[1], p[2] - from[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[test]
fn a_fixed_joint_to_the_world_holds_a_body_up() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    let j = w.add_joint(None, Some(b), at(200.0), Pose::default(), Joint::Fixed);
    assert!(j.is_some());
    run(&mut w, 1.0);
    let y = w.pose(b).unwrap().position[1];
    assert!((y - 200.0).abs() < 1.0, "held at {y}");
}

#[test]
fn a_removed_joint_lets_go() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    let j = w
        .add_joint(None, Some(b), at(200.0), Pose::default(), Joint::Fixed)
        .unwrap();
    run(&mut w, 0.5);
    w.remove_joint(j);
    run(&mut w, 0.5);
    let y = w.pose(b).unwrap().position[1];
    assert!(y < 150.0, "still at {y}");
}

#[test]
fn a_body_asleep_on_a_joint_wakes_when_the_joint_changes() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    let j = w
        .add_joint(None, Some(b), at(200.0), Pose::default(), Joint::Fixed)
        .unwrap();
    run(&mut w, 5.0);
    assert!(w.is_sleeping(b), "never slept");
    assert!(!w.has_motion());
    // Without motion the host steps no more, so the wake cannot wait for a
    // step.
    let rope = Joint::Distance {
        min: 0.0,
        max: 50.0,
    };
    w.add_joint(None, Some(b), at(200.0), Pose::default(), rope);
    assert!(w.has_motion(), "the new joint did not wake it");
    run(&mut w, 5.0);
    assert!(w.is_sleeping(b), "never slept again");
    w.remove_joint(j);
    assert!(w.has_motion(), "the removal did not wake it");
}

#[test]
fn a_body_asleep_on_a_joint_wakes_when_its_anchor_moves_or_goes() {
    for goes in [false, true] {
        let mut w = world(100.0);
        // A static body with no shapes: nothing touches it but the joint.
        let anchor = w.add_body(Kind::Static, at(200.0));
        let b = ball(&mut w, [0.0, 200.0, 0.0]);
        w.add_joint(
            Some(anchor),
            Some(b),
            Pose::default(),
            Pose::default(),
            Joint::Fixed,
        )
        .unwrap();
        run(&mut w, 5.0);
        assert!(w.is_sleeping(b), "never slept");
        assert!(!w.has_motion());
        if goes {
            w.remove_body(anchor);
        } else {
            w.place(anchor, at(100.0));
        }
        assert!(w.has_motion(), "goes {goes}: it did not wake");
        run(&mut w, 1.0);
        let y = w.pose(b).unwrap().position[1];
        assert!(y < 150.0, "goes {goes}: held at {y}");
    }
}

#[test]
fn a_body_asleep_on_one_taken_away_wakes() {
    let mut w = world(100.0);
    let ground = floor(&mut w, 0.0);
    let b = ball(&mut w, [0.0, 10.0, 0.0]);
    run(&mut w, 5.0);
    assert!(w.is_sleeping(b), "never slept");
    w.remove_body(ground);
    assert!(w.has_motion(), "it did not wake");
}

#[test]
fn a_joint_needs_a_body_of_the_world() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0; 3]);
    let fixed =
        |w: &mut World, a, b| w.add_joint(a, b, Pose::default(), Pose::default(), Joint::Fixed);
    assert_eq!(fixed(&mut w, None, None), None);
    assert_eq!(fixed(&mut w, Some(b), Some(b)), None);
    let gone = ball(&mut w, [0.0; 3]);
    w.remove_body(gone);
    assert_eq!(fixed(&mut w, Some(b), Some(gone)), None);
}

#[test]
fn a_distance_joint_stops_a_fall_at_its_max() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    w.add_joint(
        None,
        Some(b),
        at(200.0),
        Pose::default(),
        Joint::Distance {
            min: 0.0,
            max: 50.0,
        },
    );
    run(&mut w, 1.0);
    let y = w.pose(b).unwrap().position[1];
    assert!((y - 150.0).abs() < 3.0, "stopped at {y}");
}

#[test]
fn a_distance_joint_without_bounds_holds_nothing() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    w.add_joint(
        None,
        Some(b),
        at(200.0),
        Pose::default(),
        Joint::Distance { min: 0.0, max: 0.0 },
    );
    run(&mut w, 0.5);
    let y = w.pose(b).unwrap().position[1];
    assert!(y < 120.0, "held at {y}");
}

#[test]
fn a_prismatic_joint_slides_along_its_x_axis_to_a_limit() {
    // A quarter turn about z points the frames' x axis up.
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let up = |position| Pose {
        position,
        rotation: [s, 0.0, 0.0, s],
    };
    // Limits given the wrong way round are the same limits.
    for limits in [[-50.0, 50.0], [50.0, -50.0]] {
        let mut w = world(100.0);
        let b = ball(&mut w, [0.0, 200.0, 0.0]);
        w.add_joint(
            None,
            Some(b),
            up([0.0, 200.0, 0.0]),
            up([0.0; 3]),
            Joint::Prismatic { limits },
        );
        w.command(b, Command::LinearVelocity([80.0, 0.0, 80.0]));
        run(&mut w, 1.0);
        let p = w.pose(b).unwrap().position;
        assert!((p[1] - 150.0).abs() < 3.0, "{limits:?}: slid to {p:?}");
        assert!(
            p[0].abs() < 1.0 && p[2].abs() < 1.0,
            "{limits:?}: left its axis: {p:?}"
        );
    }
}

#[test]
fn a_revolute_joint_turns_about_its_x_axis_only() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 100.0]);
    w.add_joint(
        None,
        Some(b),
        at(200.0),
        Pose {
            position: [0.0, 0.0, -100.0],
            ..Pose::default()
        },
        Joint::Revolute { limit: None },
    );
    w.command(b, Command::LinearVelocity([80.0, 0.0, 0.0]));
    run(&mut w, 0.5);
    let p = w.pose(b).unwrap().position;
    assert!(p[1] < 190.0, "did not swing: {p:?}");
    assert!(p[0].abs() < 1.0, "turned about another axis: {p:?}");
    let r = reach(&w, b, [0.0, 200.0, 0.0]);
    assert!((r - 100.0).abs() < 2.0, "reach {r}");
}

#[test]
fn a_revolute_joint_stops_at_its_limit() {
    // Limits given the wrong way round are the same limits.
    for limit in [[-0.1, 0.1], [0.1, -0.1]] {
        let mut w = world(100.0);
        let b = ball(&mut w, [0.0, 200.0, 100.0]);
        w.add_joint(
            None,
            Some(b),
            at(200.0),
            Pose {
                position: [0.0, 0.0, -100.0],
                ..Pose::default()
            },
            Joint::Revolute { limit: Some(limit) },
        );
        run(&mut w, 1.0);
        // Turned 0.1 rad at most: it sinks by 100·sin 0.1 at most.
        let y = w.pose(b).unwrap().position[1];
        assert!(y > 188.0, "{limit:?}: swung down to {y}");
    }
}

/// Where a ball hung 100 out along the frames' x axis, from (0, 200, 0),
/// within `cone`, is after a second, pushed along z by `push`: falling turns
/// it about z, the push about y. One axis moves at a time, because the cone
/// bounds each angle on its own and a turn about both measures neither as
/// the ball's elevation or heading.
fn coned(cone: [f32; 2], gravity: bool, push: f32) -> Vec3 {
    let mut w = world(100.0);
    if !gravity {
        w.set_gravity([0.0; 3]);
    }
    let b = ball(&mut w, [100.0, 200.0, 0.0]);
    w.add_joint(
        None,
        Some(b),
        at(200.0),
        Pose {
            position: [-100.0, 0.0, 0.0],
            ..Pose::default()
        },
        Joint::Spherical { cone: Some(cone) },
    );
    w.command(b, Command::LinearVelocity([0.0, 0.0, push]));
    run(&mut w, 1.0);
    let r = reach(&w, b, [0.0, 200.0, 0.0]);
    assert!((r - 100.0).abs() < 2.0, "{cone:?}: reach {r}");
    w.pose(b).unwrap().position
}

#[test]
fn a_spherical_joint_s_cone_holds_each_axis_to_its_own_angle() {
    // About z, falling: 100·sin 0.1 is as far as it sinks, and the wide
    // cone of the other axis is no help to it.
    for cone in [[1.0, 0.1], [-1.0, -0.1]] {
        let p = coned(cone, true, 0.0);
        assert!(p[1] > 188.0, "{cone:?}: sank to {p:?}");
    }
    let p = coned([0.1, 1.0], true, 0.0);
    assert!(p[1] < 180.0, "a wide cone about z held it up: {p:?}");
    // About y, pushed along z: 100·sin 0.1 is as far as it swings.
    let p = coned([0.1, 1.0], false, 80.0);
    assert!(p[2].abs() < 12.0, "swung along z to {p:?}");
    let p = coned([1.0, 0.1], false, 80.0);
    assert!(p[2].abs() > 15.0, "a wide cone about y held it: {p:?}");
}

#[test]
fn a_spherical_joint_turns_every_way_and_keeps_its_reach() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 100.0]);
    w.add_joint(
        None,
        Some(b),
        at(200.0),
        Pose {
            position: [0.0, 0.0, -100.0],
            ..Pose::default()
        },
        Joint::Spherical { cone: None },
    );
    w.command(b, Command::LinearVelocity([80.0, 0.0, 0.0]));
    run(&mut w, 0.5);
    let p = w.pose(b).unwrap().position;
    assert!(p[1] < 190.0 && p[0] > 5.0, "did not swing both ways: {p:?}");
    let r = reach(&w, b, [0.0, 200.0, 0.0]);
    assert!((r - 100.0).abs() < 2.0, "reach {r}");
}

#[test]
fn a_fixed_joint_carries_one_body_with_the_other() {
    let mut w = world(100.0);
    w.set_gravity([0.0; 3]);
    let front = ball(&mut w, [0.0; 3]);
    let back = ball(&mut w, [-150.0, 0.0, 0.0]);
    w.add_joint(
        Some(front),
        Some(back),
        Pose {
            position: [-150.0, 0.0, 0.0],
            ..Pose::default()
        },
        Pose::default(),
        Joint::Fixed,
    );
    w.command(front, Command::Impulse([100.0, 0.0, 0.0]));
    run(&mut w, 1.0);
    let (f, b) = (
        w.pose(front).unwrap().position,
        w.pose(back).unwrap().position,
    );
    assert!(f[0] > 20.0, "front at {f:?}");
    assert!((f[0] - b[0] - 150.0).abs() < 1.0, "front {f:?}, back {b:?}");
}

#[test]
fn removing_a_body_takes_its_joints_and_the_world_still_steps() {
    let mut w = world(100.0);
    let a = ball(&mut w, [0.0; 3]);
    let b = ball(&mut w, [50.0, 0.0, 0.0]);
    let j = w
        .add_joint(
            Some(a),
            Some(b),
            Pose::default(),
            Pose::default(),
            Joint::Fixed,
        )
        .unwrap();
    w.remove_body(a);
    w.remove_joint(j);
    run(&mut w, 0.1);
    assert!(w.pose(b).is_some());
}

#[test]
fn the_ground_a_joint_holds_on_to_never_keeps_a_world_moving() {
    let mut w = world(100.0);
    let b = ball(&mut w, [0.0, 200.0, 0.0]);
    let j = w
        .add_joint(None, Some(b), at(200.0), Pose::default(), Joint::Fixed)
        .unwrap();
    w.remove_joint(j);
    w.remove_body(b);
    assert!(!w.has_motion());
}
