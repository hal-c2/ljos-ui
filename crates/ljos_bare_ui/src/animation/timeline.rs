//! What an animation does over time, worked out when it starts: a tree of
//! timed nodes, each told the time since it began, so where it is does
//! not depend on how many frames there were (as on the desktop,
//! `ljos_quick::animation::timeline`).

use alloc::rc::Rc;
use alloc::vec::Vec;

use ljos_engine::{Color, Engine, ObjectId, PropIndex, TypeTag, Value, WriteKind};

use super::easing::Curve;
use super::motion;
use super::types::{
    Animation, ColorAnimation, NumberAnimation, ParallelAnimation, PauseAnimation,
    PropertyAnimation, SequentialAnimation, is_a,
};

/// A run without end, in microseconds: far enough that sums of it do not
/// overflow.
pub(crate) const FOREVER: i64 = i64::MAX / 16;

/// What an animation animates unless it says otherwise: the property it
/// was declared `on`, or its Behavior's, and the value the Behavior takes
/// it to.
#[derive(Clone, Debug)]
pub(crate) struct Defaults {
    pub obj: ObjectId,
    pub prop: PropIndex,
    pub to: Option<Value>,
}

/// A property a transition takes to another value: where a positioner
/// puts a child, or a value it keeps (as the desktop's
/// `ljos_quick::animation::timeline::Change` of a view transition).
#[derive(Clone, Debug)]
pub(crate) struct Change {
    pub obj: ObjectId,
    pub prop: PropIndex,
    /// The value it has once the transition is over.
    pub to: Value,
}

/// What an animation is built in: the property of a `Behavior` or of
/// `on`, or the changes a transition shows.
#[derive(Clone, Copy)]
struct Env<'a> {
    defaults: Option<&'a Defaults>,
    changes: Option<&'a Rc<[Change]>>,
}

/// One animation of the tree, with its loops.
pub(crate) struct Timed {
    node: Node,
    /// One pass, in microseconds.
    pass: i64,
    /// How many passes; [`FOREVER`] for no end, 0 for none.
    loops: i64,
    /// The pass under way; `None` before the node began.
    iter: Option<i64>,
    /// At its end in the pass of the node it is in.
    ended: bool,
}

enum Node {
    Prop(PropNode),
    Pause,
    Seq(Vec<Timed>),
    Par(Vec<Timed>),
}

/// What a `PropertyAnimation` moves.
struct PropNode {
    anim: ObjectId,
    kind: Kind,
    curve: Curve,
    from: Option<Value>,
    to: Option<Value>,
    defaults: Option<Defaults>,
    /// In a transition: what changed, which it moves where it names
    /// nothing else.
    changes: Option<Rc<[Change]>>,
    /// The properties it names, found once as its run is made: a
    /// transition that reserves an axis moves that axis, though `target`
    /// names another child by the time a delay is over.
    named: Vec<(ObjectId, PropIndex)>,
    /// The properties it moves and the way each goes, made when the node
    /// first begins (so a later child of a sequence starts from where the
    /// one before left it).
    targets: Vec<Target>,
    begun: bool,
}

struct Target {
    obj: ObjectId,
    prop: PropIndex,
    ty: TypeTag,
    lerp: Lerp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Color,
    Any,
}

/// The way from one value to another.
#[derive(Clone, Debug)]
enum Lerp {
    /// Nothing to do: no `to`, or values with nothing in between known.
    None,
    Number {
        from: f64,
        to: f64,
        whole: bool,
    },
    /// Channels in the 0 to 255 range.
    Color {
        from: [f64; 4],
        to: [f64; 4],
    },
    /// Values without anything in between: the end value, from the first
    /// moment.
    Jump {
        to: Value,
    },
}

fn micros_of_ms(ms: i32) -> i64 {
    i64::from(ms.max(0)) * 1000
}

impl Timed {
    /// The timeline of `anim`, or `None` when it is no animation. Under
    /// reduced motion (`calm`) what moves is at its end at once and what
    /// fades is cut short, unless the run has no end.
    pub(crate) fn build(
        engine: &Engine,
        anim: ObjectId,
        defaults: Option<&Defaults>,
        calm: bool,
    ) -> Option<Timed> {
        let env = Env {
            defaults,
            changes: None,
        };
        let mut t = engine.untrack(|| build(engine, anim, env))?;
        if calm && !t.is_endless() {
            t.calm(engine);
        }
        Some(t)
    }

    /// The timeline of a transition: its animations `anims`, all at once,
    /// moving what `changes` says changed to where it changed to, unless
    /// an animation names its own `to`. Under reduced motion (`calm`) it
    /// is as [`Timed::build`] says.
    pub(crate) fn of_transition(
        engine: &Engine,
        anims: &[ObjectId],
        changes: Rc<[Change]>,
        calm: bool,
    ) -> Timed {
        let env = Env {
            defaults: None,
            changes: Some(&changes),
        };
        let list: Vec<Timed> = engine.untrack(|| {
            anims
                .iter()
                .filter_map(|a| build(engine, *a, env))
                .collect()
        });
        let pass = list.iter().map(Timed::total).max().unwrap_or(0);
        let mut t = Timed {
            node: Node::Par(list),
            pass,
            loops: 1,
            iter: None,
            ended: false,
        };
        if calm && !t.is_endless() {
            t.calm(engine);
        }
        t
    }

    /// Every property it moves, as `(object, property)`.
    pub(crate) fn moved(&self, engine: &Engine, out: &mut Vec<(ObjectId, PropIndex)>) {
        // `loops: 0` runs nothing: what it names is placed as it would be
        // without it.
        if self.loops == 0 {
            return;
        }
        match &self.node {
            Node::Prop(p) => out.extend(p.resolve(engine)),
            Node::Pause => {}
            Node::Seq(c) | Node::Par(c) => c.iter().for_each(|c| c.moved(engine, out)),
        }
    }

    /// The whole run: every pass.
    pub(crate) fn total(&self) -> i64 {
        if self.loops == 0 {
            0
        } else if self.loops >= FOREVER && self.pass > 0 {
            FOREVER
        } else {
            self.pass.saturating_mul(self.loops).min(FOREVER)
        }
    }

    /// `loops: 0` on the animation itself; a child with none simply ends.
    pub(crate) fn is_inert(&self) -> bool {
        self.loops == 0
    }

    pub(crate) fn is_endless(&self) -> bool {
        self.total() >= FOREVER
    }

    /// The end of the pass under way at `t`.
    pub(crate) fn end_of_pass(&self, t: i64) -> i64 {
        if self.pass <= 0 {
            return 0;
        }
        (t / self.pass + 1)
            .saturating_mul(self.pass)
            .min(self.total())
    }

    /// Ends the run with the pass under way at `t`, as `alwaysRunToEnd`
    /// has a stop do. What it had is not given back: after a stop and a
    /// start, `loops` counts from a pass of its own, so the run keeps the
    /// loops it was given ([`Timed::loops`]) for [`Timed::loops_again`].
    pub(crate) fn end_after_pass(&mut self, t: i64) {
        if self.pass > 0 {
            self.loops = self.loops.min(t / self.pass + 1);
        }
    }

    /// Its loops now: when a run begins, the ones it was given.
    pub(crate) fn loops(&self) -> i64 {
        self.loops
    }

    /// Gives a run that [`Timed::end_after_pass`] cut the `loops` it was
    /// given again, counted from the pass `t` is in: that pass is the first
    /// of them. The end of the pass the stop let it finish is no end any
    /// more; true if it is at its end all the same.
    pub(crate) fn loops_again(&mut self, t: i64, loops: i64) -> bool {
        self.loops = if self.pass > 0 && loops < FOREVER {
            (t / self.pass).saturating_add(loops).min(FOREVER)
        } else {
            loops
        };
        self.ended &= t >= self.total();
        self.ended
    }

    /// Whether it moves the property `defaults` names.
    pub(crate) fn touches(&self, engine: &Engine, d: &Defaults) -> bool {
        match &self.node {
            Node::Prop(p) => p
                .resolve(engine)
                .iter()
                .any(|&(o, q)| (o, q) == (d.obj, d.prop)),
            Node::Pause => false,
            Node::Seq(c) | Node::Par(c) => c.iter().any(|c| c.touches(engine, d)),
        }
    }

    /// Takes the run to `t` microseconds after its start. True once it is
    /// at its end.
    pub(crate) fn advance(&mut self, engine: &Engine, t: i64) -> bool {
        if self.ended {
            return true;
        }
        let total = self.total();
        if self.loops == 0 {
            self.ended = true;
            return true;
        }
        let t = t.clamp(0, total);
        // A pass that takes no time is one pass, however many loops.
        let (iter, local, end) = if self.pass <= 0 {
            (0, 0, true)
        } else if t >= total {
            (self.loops - 1, self.pass, true)
        } else {
            (t / self.pass, t % self.pass, false)
        };
        match self.iter {
            None => {
                self.node.begin(engine);
                self.iter = Some(iter);
            }
            Some(at) if at < iter => {
                // The passes between run out at once: only the last shows.
                self.node.advance(engine, self.pass, self.pass);
                self.node.rewind();
                self.iter = Some(iter);
            }
            Some(_) => {}
        }
        self.node.advance(engine, local, self.pass);
        if end {
            self.ended = true;
        }
        end
    }

    /// Back to the start of a pass, for the next pass of the node it is
    /// in. What each property goes from stays as it was first found.
    fn rewind(&mut self) {
        self.ended = false;
        if self.iter.is_some() {
            self.iter = Some(0);
        }
        self.node.rewind();
    }

    fn calm(&mut self, engine: &Engine) {
        match &mut self.node {
            Node::Prop(p) => {
                let moves = p
                    .resolve(engine)
                    .iter()
                    .any(|&(o, q)| motion::jumps(engine, o, q, &type_of(engine, o, q)));
                self.pass = if moves {
                    0
                } else {
                    motion::capped_fade(self.pass)
                };
            }
            // A pause keeps its length: what comes after it still comes
            // when it did.
            Node::Pause => {}
            Node::Seq(c) => {
                for c in c.iter_mut() {
                    c.calm(engine);
                }
                self.pass = c
                    .iter()
                    .fold(0i64, |s, c| s.saturating_add(c.total()))
                    .min(FOREVER);
            }
            Node::Par(c) => {
                for c in c.iter_mut() {
                    c.calm(engine);
                }
                self.pass = c.iter().map(Timed::total).max().unwrap_or(0);
            }
        }
    }
}

fn type_of(engine: &Engine, obj: ObjectId, prop: PropIndex) -> TypeTag {
    engine
        .meta_of(obj)
        .and_then(|m| m.property(prop).map(|p| p.ty.clone()))
        .unwrap_or(TypeTag::Var)
}

fn loops_of(engine: &Engine, anim: ObjectId) -> i64 {
    match engine.read(anim, Animation::LOOPS.index).to_number() {
        n if n < 0.0 => FOREVER,
        n if n.is_nan() => 1,
        n => n as i64,
    }
}

fn build(engine: &Engine, anim: ObjectId, env: Env<'_>) -> Option<Timed> {
    if !engine.is_alive(anim) || !is_a::<Animation>(engine, anim) {
        return None;
    }
    let loops = loops_of(engine, anim);
    let group = |list: PropIndex| -> Vec<Timed> {
        match engine.read(anim, list) {
            Value::List(l) => l
                .iter()
                .filter_map(|v| v.as_object())
                .filter_map(|c| build(engine, c, env))
                .collect(),
            _ => Vec::new(),
        }
    };
    let (node, pass) = if is_a::<SequentialAnimation>(engine, anim) {
        let c = group(SequentialAnimation::ANIMATIONS.index);
        let pass = c
            .iter()
            .fold(0i64, |s, c| s.saturating_add(c.total()))
            .min(FOREVER);
        (Node::Seq(c), pass)
    } else if is_a::<ParallelAnimation>(engine, anim) {
        let c = group(ParallelAnimation::ANIMATIONS.index);
        let pass = c.iter().map(Timed::total).max().unwrap_or(0);
        (Node::Par(c), pass)
    } else if is_a::<PauseAnimation>(engine, anim) {
        let ms = engine
            .read(anim, PauseAnimation::DURATION.index)
            .to_number();
        (Node::Pause, micros_of_ms(ms as i32))
    } else if is_a::<PropertyAnimation>(engine, anim) {
        let read = |p: PropIndex| engine.read(anim, p);
        let kind = if is_a::<NumberAnimation>(engine, anim) {
            Kind::Number
        } else if is_a::<ColorAnimation>(engine, anim) {
            Kind::Color
        } else {
            Kind::Any
        };
        let given = |v: Value| (!matches!(v, Value::Undefined)).then_some(v);
        let mut node = PropNode {
            anim,
            kind,
            curve: curve_of(engine, anim),
            from: given(read(PropertyAnimation::FROM.index)),
            to: given(read(PropertyAnimation::TO.index)),
            defaults: env.defaults.cloned(),
            changes: env.changes.cloned(),
            named: Vec::new(),
            targets: Vec::new(),
            begun: false,
        };
        node.named = node.resolve_now(engine);
        let ms = read(PropertyAnimation::DURATION.index).to_number();
        (Node::Prop(node), micros_of_ms(ms as i32))
    } else {
        // An animation type this crate does not know takes no time.
        (Node::Pause, 0)
    };
    Some(Timed {
        node,
        pass,
        loops,
        iter: None,
        ended: false,
    })
}

/// The curve of `anim`'s `easing` group.
pub(crate) fn curve_of(engine: &Engine, anim: ObjectId) -> Curve {
    let num = |path: &str, or: f64| {
        engine
            .property_index(anim, path)
            .map_or(or, |p| engine.read(anim, p).to_number())
    };
    let d = Curve::default();
    let bezier = engine
        .property_index(anim, "easing.bezierCurve")
        .ok()
        .map(|p| engine.read(anim, p))
        .and_then(|v| match v {
            Value::List(l) => Some(l.iter().map(Value::to_number).collect()),
            _ => None,
        })
        .unwrap_or_default();
    Curve {
        ty: num("easing.type", f64::from(d.ty)) as i32,
        amplitude: num("easing.amplitude", d.amplitude),
        overshoot: num("easing.overshoot", d.overshoot),
        period: num("easing.period", d.period),
        bezier,
    }
}

impl Node {
    fn begin(&mut self, engine: &Engine) {
        if let Node::Prop(p) = self {
            p.begin(engine);
        }
    }

    /// Shows where the node is `local` microseconds into a pass of `pass`.
    fn advance(&mut self, engine: &Engine, local: i64, pass: i64) {
        match self {
            Node::Prop(p) => p.show(engine, local, pass),
            Node::Pause => {}
            Node::Seq(children) => {
                let mut offset = 0i64;
                for c in children.iter_mut() {
                    if local < offset {
                        // Not reached yet.
                        break;
                    }
                    let total = c.total();
                    c.advance(engine, local - offset);
                    if total >= FOREVER {
                        break;
                    }
                    offset = offset.saturating_add(total);
                }
            }
            Node::Par(children) => {
                for c in children.iter_mut() {
                    c.advance(engine, local);
                }
            }
        }
    }

    fn rewind(&mut self) {
        match self {
            Node::Seq(c) | Node::Par(c) => {
                for c in c.iter_mut() {
                    c.rewind();
                }
            }
            Node::Prop(_) | Node::Pause => {}
        }
    }
}

impl PropNode {
    /// The properties it names ([`PropNode::resolve_now`] as the run was
    /// made).
    fn resolve(&self, _engine: &Engine) -> Vec<(ObjectId, PropIndex)> {
        self.named.clone()
    }

    /// Whether it may move `prop` of `obj`: as on the desktop, not one a
    /// file may not assign. That is warned of when it goes by a `name` the
    /// animation gives it, once for each in `refused`.
    fn movable(
        &self,
        engine: &Engine,
        (obj, prop): (ObjectId, PropIndex),
        name: Option<&str>,
        refused: &mut Vec<(ObjectId, PropIndex)>,
    ) -> bool {
        if !engine.is_read_only(obj, prop) {
            return true;
        }
        // Qt 6.12: only of one that has a `to` of its own to take it to.
        // It runs on with the rest.
        if let Some(name) = name
            && self.to.is_some()
            && !refused.contains(&(obj, prop))
        {
            refused.push((obj, prop));
            super::driver::warn(
                engine,
                self.anim,
                &alloc::format!("Cannot animate read-only property \"{name}\""),
            );
        }
        false
    }

    /// The properties it names, or the default one: `target` and
    /// `targets`, each with `property` and `properties`.
    fn resolve_now(&self, engine: &Engine) -> Vec<(ObjectId, PropIndex)> {
        let anim = self.anim;
        engine.untrack(|| {
            let mut objects: Vec<ObjectId> = Vec::new();
            if let Some(o) = engine
                .read(anim, PropertyAnimation::TARGET.index)
                .as_object()
            {
                objects.push(o);
            }
            if let Value::List(l) = engine.read(anim, PropertyAnimation::TARGETS.index) {
                objects.extend(l.iter().filter_map(|v| v.as_object()));
            }
            let mut names: Vec<Value> = Vec::new();
            for p in [
                PropertyAnimation::PROPERTY.index,
                PropertyAnimation::PROPERTIES.index,
            ] {
                let v = engine.read(anim, p);
                if !v.to_js_string().as_str().trim().is_empty() {
                    names.push(v);
                }
            }
            if let Some(changes) = &self.changes {
                return self.of_changes(engine, changes, &objects, &names);
            }
            let d = self.defaults.as_ref();
            if objects.is_empty()
                && let Some(d) = d
            {
                objects.push(d.obj);
            }
            let mut out = Vec::new();
            let mut refused = Vec::new();
            for &o in &objects {
                if names.is_empty() {
                    if let Some(d) = d.filter(|d| d.obj == o) {
                        out.push((o, d.prop));
                    }
                    continue;
                }
                for n in &names {
                    for name in n.to_js_string().as_str().split(',') {
                        if let Ok(p) = engine.property_index_for(anim, o, name.trim())
                            && self.movable(engine, (o, p), Some(name.trim()), &mut refused)
                        {
                            out.push((o, p));
                        }
                    }
                }
            }
            out
        })
    }

    /// What it moves in a transition, as the desktop's `of_changes`: of
    /// what changed, what it names (every changed object when it names
    /// none, and without a property name every changed property of the
    /// kind it animates), and then a property it names outright that
    /// nothing changed, with its own `to`. One a file may not assign it
    /// moves in neither case ([`PropNode::movable`]).
    fn of_changes(
        &self,
        engine: &Engine,
        changes: &[Change],
        objects: &[ObjectId],
        names: &[Value],
    ) -> Vec<(ObjectId, PropIndex)> {
        let names: Vec<alloc::string::String> = names
            .iter()
            .flat_map(|n| {
                n.to_js_string()
                    .as_str()
                    .split(',')
                    .map(|s| alloc::string::String::from(s.trim()))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut out: Vec<(ObjectId, PropIndex)> = Vec::new();
        let mut refused = Vec::new();
        for c in changes {
            if !(objects.is_empty() || objects.contains(&c.obj)) {
                continue;
            }
            let name = names
                .iter()
                .find(|n| engine.property_index_for(self.anim, c.obj, n).ok() == Some(c.prop));
            let wanted = if names.is_empty() {
                match (self.kind, type_of(engine, c.obj, c.prop)) {
                    (Kind::Number, ty) => matches!(ty, TypeTag::Int | TypeTag::Real),
                    (Kind::Color, ty) => matches!(ty, TypeTag::Color),
                    (Kind::Any, _) => true,
                }
            } else {
                name.is_some()
            };
            if wanted
                && !out.contains(&(c.obj, c.prop))
                && self.movable(
                    engine,
                    (c.obj, c.prop),
                    name.map(|n| n.as_str()),
                    &mut refused,
                )
            {
                out.push((c.obj, c.prop));
            }
        }
        for &o in objects {
            for n in &names {
                if let Ok(p) = engine.property_index_for(self.anim, o, n)
                    && !out.contains(&(o, p))
                    && self.movable(engine, (o, p), Some(n), &mut refused)
                {
                    out.push((o, p));
                }
            }
        }
        out
    }

    /// Finds where each property goes from: `from`, or the value it has.
    fn begin(&mut self, engine: &Engine) {
        if self.begun {
            return;
        }
        self.begun = true;
        let targets = self.resolve(engine);
        self.targets = targets
            .into_iter()
            .map(|(obj, prop)| {
                let ty = type_of(engine, obj, prop);
                let from = self
                    .from
                    .clone()
                    .unwrap_or_else(|| engine.untrack(|| engine.read(obj, prop)));
                let to = self.to.clone().or_else(|| {
                    self.defaults
                        .as_ref()
                        .filter(|d| (d.obj, d.prop) == (obj, prop))
                        .and_then(|d| d.to.clone())
                        .or_else(|| {
                            self.changes
                                .iter()
                                .flat_map(|c| c.iter())
                                .find(|c| (c.obj, c.prop) == (obj, prop))
                                .map(|c| c.to.clone())
                        })
                });
                let lerp = Lerp::new(self.kind, &ty, &from, to.as_ref());
                Target {
                    obj,
                    prop,
                    ty,
                    lerp,
                }
            })
            .collect();
    }

    fn show(&mut self, engine: &Engine, local: i64, pass: i64) {
        let p = if pass <= 0 {
            1.0
        } else {
            local as f64 / pass as f64
        };
        let eased = self.curve.value(p);
        for t in &self.targets {
            if let Some(v) = t.lerp.at(eased) {
                let v = t.ty.coerce(&v).unwrap_or(v);
                let _ = engine.write_internal(t.obj, t.prop, v, WriteKind::Animation);
            }
        }
    }
}

impl Lerp {
    fn new(kind: Kind, ty: &TypeTag, from: &Value, to: Option<&Value>) -> Lerp {
        let Some(to) = to else {
            return Lerp::None;
        };
        let color = |v: &Value| match TypeTag::Color.coerce(v) {
            Ok(Value::Color(c)) => Some(c.to_rgba8().map(f64::from)),
            _ => None,
        };
        let number = |v: &Value| {
            let n = v.to_number();
            (!n.is_nan()).then_some(n)
        };
        let colors = || match (color(from), color(to)) {
            (Some(from), Some(to)) => Lerp::Color { from, to },
            _ => Lerp::None,
        };
        let numbers = || match (number(from), number(to)) {
            (Some(from), Some(to)) => Lerp::Number {
                from,
                to,
                whole: matches!(ty, TypeTag::Int),
            },
            _ => Lerp::None,
        };
        match (kind, ty) {
            (Kind::Color, _) | (Kind::Any, TypeTag::Color) => colors(),
            (Kind::Number, _) | (Kind::Any, TypeTag::Int | TypeTag::Real) => numbers(),
            (Kind::Any, _) => match (from, to) {
                (Value::Color(_), _) | (_, Value::Color(_)) => colors(),
                (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => numbers(),
                _ => Lerp::Jump { to: to.clone() },
            },
        }
    }

    /// The value at eased progress `p`.
    fn at(&self, p: f64) -> Option<Value> {
        let mix = |a: f64, b: f64| a + (b - a) * p;
        Some(match self {
            Lerp::None => return None,
            Lerp::Number { from, to, whole } => {
                let v = mix(*from, *to);
                if *whole {
                    // Half goes away from zero, as Qt rounds.
                    Value::Int(
                        libm::round(v).clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32,
                    )
                } else {
                    Value::Real(v)
                }
            }
            Lerp::Color { from, to } => {
                // Qt cuts each channel to a whole number.
                let c = |i: usize| libm::floor(mix(from[i], to[i])).clamp(0.0, 255.0) as u8;
                Value::Color(Color::from_rgba8(c(0), c(1), c(2), c(3)))
            }
            Lerp::Jump { to } => to.clone(),
        })
    }
}
