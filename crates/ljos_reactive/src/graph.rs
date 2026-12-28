//! The graph itself. See the crate docs for the algorithm.

use alloc::boxed::Box;
use alloc::collections::{BTreeSet, BinaryHeap, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::{format, vec, vec::Vec};
use core::cell::RefCell;
use core::cmp::Reverse;
use core::fmt;

use smallvec::SmallVec;

use crate::sparse::Sparse;
use crate::trace::{Held, Trace};
use ljos_runtime::room;
use ljos_runtime::slots::{SecondarySlots, Slots, Table};

use crate::types::{
    BindingFn, Census, Change, Diagnostic, EffectFn, Leftover, NodeId, NodeKind, NodeState,
    Options, OverrideId, OverrideValue, Provenance, ReactiveError, Reader, RestoreMode, ScopeId,
    Stats, WriteKind,
};

/// One end of a dependency edge, stored on both nodes.
///
/// `back` is the index of the mirror entry in the other node's list: for an
/// entry in `sources` it is the position of this node inside the source's
/// `observers`, and the other way round. Keeping both indices current lets
/// an edge be removed with two swap-removes instead of a search, so
/// disposing a node costs the same whether its source has ten observers or
/// a hundred thousand.
#[derive(Clone, Copy)]
struct Edge {
    node: NodeId,
    back: u32,
}

/// Most nodes have no source or one, and no observer or one (36 863 nodes of
/// a thermostat: 58 % and 30 %, 52 % and 35 %; 6–8 % have more than two).
/// Two inline edges keep a node small without moving many edges to the heap.
type Edges = SmallVec<[Edge; 2]>;
type DiagnosticHandler = Box<dyn FnMut(&Diagnostic)>;

/// One layer of a property: the base, or an override above it. An
/// override's id is kept beside it ([`Overrides`]): the base, which every
/// property has, needs none.
struct Layer<V> {
    content: Content<V>,
    provenance: Provenance,
    /// A cover ([`Graph::push_cover`]): an imperative write while it is on
    /// top goes to the property's own base layer.
    cover: bool,
    /// A hold ([`Graph::push_hold`]): as a cover to a write, while what is
    /// pushed later still goes above it.
    hold: bool,
    /// Whose the content is, for an override its owner lets go of.
    giver: Giver,
    /// Whose its binding is, when it has one.
    from: BoundBy,
}

impl<V> Layer<V> {
    /// Whether it is a binding someone gave, which is what a
    /// [`RestoreMode`] asks. What only follows stands for no value given.
    fn has_binding(&self) -> bool {
        matches!(self.content, Content::Binding(_)) && self.from != BoundBy::Following
    }
}

/// Whose a binding is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoundBy {
    /// An author's: written for the property.
    Author,
    /// What a type works out for a property of its own
    /// ([`Graph::bind_made`]).
    Type,
    /// What the property's type makes it follow for as long as nothing
    /// else is given it ([`Graph::mark_following`]).
    Following,
}

/// How an override is pushed ([`Graph::push_layer`]).
#[derive(Clone, Copy)]
struct Push {
    cover: bool,
    hold: bool,
    /// As a write: what the property only followed stops moving it.
    write: bool,
    giver: Giver,
}

impl Push {
    const OVERRIDE: Self = Push {
        cover: false,
        hold: false,
        write: false,
        giver: Giver::Any,
    };
    const COVER: Self = Push {
        cover: true,
        ..Push::OVERRIDE
    };
    const HOLD: Self = Push {
        hold: true,
        ..Push::OVERRIDE
    };
    const WRITE: Self = Push {
        write: true,
        ..Push::OVERRIDE
    };
    const LET_GO: Self = Push {
        giver: Giver::Owner,
        ..Push::WRITE
    };
}

/// Whose the content of an override is ([`Graph::let_go_override`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Giver {
    /// Nobody asks: the owner takes the override off with
    /// [`Graph::remove_override`], whatever was given over its value. The
    /// base's too.
    Any,
    /// The owner's, who will let go of it.
    Owner,
    /// Someone else's, written or bound over what the owner last gave.
    Other,
}

enum Content<V> {
    /// A plain value. While the layer is on top the value lives in
    /// `Node::value` (`None` here); a covered layer keeps its own copy so it
    /// can be restored.
    Value(Option<V>),
    /// A binding. The closure is `None` only while it runs.
    Binding(Option<BindingFn<V>>),
}

struct Prop<V> {
    base: Layer<V>,
    /// Usually empty, so it costs no allocation.
    overrides: Overrides<V>,
    animated: bool,
    /// The step over the binding was the host's ([`WriteKind::Host`]),
    /// not an animation's. Only read while `animated`.
    host: bool,
    /// What the property's type works out for itself, not an author's
    /// binding ([`Graph::set_placed`]): a loop does not end here.
    placed: bool,
    /// Where it waits in `Inner::noted` while [`Flags::NOTE_DUE`], so a
    /// lift ([`lift`]) finds its entry without searching. In room the
    /// flags beside it leave.
    noted_at: u32,
    /// The walks of the innermost own queue that went past it ([`Past`]).
    past: Past,
}

/// Which walks went past a property in the innermost own queue, as bits:
/// a node has no room for a byte more.
#[derive(Clone, Copy, Default)]
struct Past(u8);

impl Past {
    /// A lift walk ([`Inner::lift_behind`]) went past it, and no edge was
    /// made since: what waited behind it then is lifted, and nothing
    /// comes to wait below a floor while it stands.
    const LIFTED: u8 = 1 << 0;
    /// A restamp walk ([`Inner::restamp_behind`]) went past it, and
    /// nothing behind it came to wait since.
    const RESTAMPED: u8 = 1 << 1;
    /// A pull walk ([`Inner::pull_in_behind`]) went past it on the
    /// innermost flush level, and no edge was made since: what waited
    /// outside behind it then is queued on that level, and nothing comes
    /// to wait outside while the level stands.
    const PULLED_IN: u8 = 1 << 2;

    fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    fn set(&mut self, bit: u8, on: bool) {
        if on {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }
}

/// An override: a layer over a property's base, whose it is, and what its
/// owner gave.
struct Over<V> {
    id: OverrideId,
    /// The value the owner last gave, once someone else gave another over
    /// it ([`Giver::Other`]). `None` when what the owner gave is a binding.
    last: Option<Box<V>>,
    layer: Layer<V>,
}

impl<V> core::ops::Deref for Over<V> {
    type Target = Layer<V>;

    fn deref(&self) -> &Layer<V> {
        &self.layer
    }
}

impl<V> core::ops::DerefMut for Over<V> {
    fn deref_mut(&mut self) -> &mut Layer<V> {
        &mut self.layer
    }
}

impl<V: Clone> Over<V> {
    /// Someone other than the owner gives the property something else than
    /// what the layer has. What the owner gave is kept to compare with;
    /// `shown` is the property's value, which is the layer's own while it
    /// is on top.
    fn given_over(&mut self, shown: Option<&V>) {
        if self.layer.giver != Giver::Owner {
            return;
        }
        self.layer.giver = Giver::Other;
        if let Content::Value(saved) = &self.layer.content {
            self.last = saved.as_ref().or(shown).cloned().map(Box::new);
        }
    }

    /// [`Over::given_over`] for a value written: the one a plain layer has
    /// already is no other. Over a binding any value is, as in Qt.
    fn written_over(&mut self, shown: Option<&V>, v: &V, eq: fn(&V, &V) -> bool) {
        if self.layer.giver != Giver::Owner {
            return;
        }
        if let Content::Value(saved) = &self.layer.content
            && saved.as_ref().or(shown).is_some_and(|old| eq(old, v))
        {
            return;
        }
        self.given_over(shown);
    }
}

/// The overrides of a property, bottom first, behind a box that only a
/// property with an override has: a node holds a pointer, and nearly none
/// has an override. The first is kept in the box itself: a property
/// overridden at all nearly always has one.
struct Overrides<V>(Option<Box<SmallVec<[Over<V>; 1]>>>);

impl<V> Overrides<V> {
    const NONE: Self = Overrides(None);

    fn push(&mut self, id: OverrideId, layer: Layer<V>) {
        let idx = if layer.cover {
            self.len()
        } else {
            self.iter()
                .rposition(|under| !under.cover)
                .map_or(0, |idx| idx + 1)
        };
        let over = Over {
            id,
            last: None,
            layer,
        };
        self.0
            .get_or_insert_with(|| Box::new(SmallVec::new()))
            .insert(idx, over);
    }

    fn position(&self, id: OverrideId) -> Option<usize> {
        self.iter().position(|over| over.id == id)
    }

    fn remove(&mut self, idx: usize) -> Over<V> {
        let list = self.0.as_mut().expect("an override to remove");
        let removed = list.remove(idx);
        if list.is_empty() {
            self.0 = None;
        }
        removed
    }
}

impl<V: Clone> Overrides<V> {
    /// An animation, the toolkit or a layout writes `v` over what the top
    /// layer has. A binding there stays and has the last word, so nothing
    /// is given over it.
    fn stepped_over(&mut self, shown: Option<&V>, v: &V, eq: fn(&V, &V) -> bool) {
        if let Some(top) = self.last_mut()
            && matches!(top.content, Content::Value(_))
        {
            top.written_over(shown, v, eq);
        }
    }
}

impl<V> core::ops::Deref for Overrides<V> {
    type Target = [Over<V>];

    fn deref(&self) -> &[Over<V>] {
        self.0.as_deref().map_or(&[], |l| l.as_slice())
    }
}

impl<V> core::ops::DerefMut for Overrides<V> {
    fn deref_mut(&mut self) -> &mut [Over<V>] {
        self.0.as_deref_mut().map_or(&mut [], |l| l.as_mut_slice())
    }
}

impl<V> Prop<V> {
    fn top(&self) -> &Layer<V> {
        self.overrides.last().map_or(&self.base, |over| &over.layer)
    }

    fn top_mut(&mut self) -> &mut Layer<V> {
        self.overrides
            .last_mut()
            .map_or(&mut self.base, |over| &mut over.layer)
    }

    /// The layer an imperative write goes to: while a cover is on top, the
    /// highest layer under the covers, so that a write made while a State
    /// holds the property leaves with the State, as it does uncovered;
    /// otherwise the top layer.
    fn written(&self) -> &Layer<V> {
        self.layer(self.written_at())
    }

    /// Which override [`Prop::written`] gives; `None` for the base.
    fn written_at(&self) -> Option<usize> {
        let own = |over: &Over<V>| !over.cover && !over.hold;
        match self.is_covered() {
            true => self.overrides.iter().rposition(own),
            false => self.overrides.len().checked_sub(1),
        }
    }

    fn is_covered(&self) -> bool {
        self.overrides
            .last()
            .is_some_and(|over| over.cover || over.hold)
    }

    /// The layer at a place among the overrides, the base for `None`.
    fn layer(&self, at: Option<usize>) -> &Layer<V> {
        at.map_or(&self.base, |idx| &self.overrides[idx].layer)
    }

    fn layer_mut(&mut self, at: Option<usize>) -> &mut Layer<V> {
        match at {
            Some(idx) => &mut self.overrides[idx].layer,
            None => &mut self.base,
        }
    }

    fn is_bound(&self) -> bool {
        matches!(self.top().content, Content::Binding(_))
    }
}

enum Kind<V> {
    Property(Prop<V>),
    /// The closure is `None` only while it runs.
    Effect(Option<EffectFn<V>>),
    /// [`Graph::effect_told`]: `run` as an effect's closure, `told` for
    /// a change once it has run. `due` is where it waits in
    /// `Inner::told`, so a lift ([`lift`]) finds its entry without
    /// searching; kept here, where the kind has room, so a node is no
    /// wider.
    Told {
        run: Option<EffectFn<V>>,
        told: Rc<dyn Fn()>,
        due: Option<u32>,
    },
}

enum Compute<V> {
    Binding(BindingFn<V>),
    Effect(EffectFn<V>),
}

/// A node's yes-or-no states, a bit each: as fields they took a byte
/// each, and every node has them.
#[derive(Clone, Copy, Default)]
struct Flags(u16);

impl Flags {
    /// Marked while computing: run again afterwards.
    const PENDING: u16 = 1 << 0;
    /// Promoted (or explicitly made) an effect root.
    const EAGER: u16 = 1 << 1;
    const QUEUED: u16 = 1 << 2;
    /// Parked on a frozen scope until thaw.
    const DEFERRED: u16 = 1 << 3;
    /// On the current check-walk stack; meeting it again is a cycle.
    const WALKING: u16 = 1 << 4;
    /// Read itself in the run that is in progress.
    const SELF_READ: u16 = 1 << 5;
    /// The change this node's last run produced came back to it through
    /// its observers: it sits on a dependency cycle and has to settle.
    const CYCLIC: u16 = 1 << 6;
    /// Its cycle is being settled: marks that reach it are dropped, which
    /// is what breaks the loop.
    const SETTLING: u16 = 1 << 7;
    /// While it settles: a source of it took a new value, so its change
    /// came back round as a change. That is the binding loop; a cycle whose
    /// other members give the values they had is none.
    ///
    /// While a binding computes, outside a settle: it changed, as it ran,
    /// what it had already read. On Qt that is a binding loop too; it is
    /// reported when the run finishes and the binding is not run again.
    const CAME_BACK: u16 = 1 << 8;
    /// A binding set aside by [`Graph::hold`]: installed, not run.
    const HELD: u16 = 1 << 9;
    /// Something asked whether the property was given a value at all
    /// ([`Graph::provenance_tracked`]): its observers are told when that
    /// changes, also when the value stays what it was.
    const ASKED_IF_SET: u16 = 1 << 10;
    /// An effect that, while it ran, heard that something it had read may
    /// have changed (a check, not a change): it is checked afterwards and
    /// runs again only if that source did change. What it read is often
    /// worked out from what it wrote, and gives what it gave.
    const RECHECK: u16 = 1 << 11;
    /// A property whose owner is told of each change ([`Graph::set_noted`])
    /// in place of an effect reading it.
    const NOTED: u16 = 1 << 12;
    /// A noted property waiting in `Inner::noted`.
    const NOTE_DUE: u16 = 1 << 13;
    /// A noted property whose change hook is still running.
    const NOTE_HOLD: u16 = 1 << 14;
    /// While it settles: a mark was dropped here, so what lies upstream
    /// may have to be brought up to date before it stops settling.
    const MISSED: u16 = 1 << 15;

    fn has(self, f: u16) -> bool {
        self.0 & f != 0
    }

    fn set(&mut self, f: u16, on: bool) {
        if on {
            self.0 |= f;
        } else {
            self.0 &= !f;
        }
    }

    /// Whether `f` was set; it is not now.
    fn take(&mut self, f: u16) -> bool {
        let was = self.has(f);
        self.0 &= !f;
        was
    }

    /// Drops what a run that gives the node no value noted of itself: it
    /// is no part of what the next run finds. What came back to a node that
    /// settles is of its cycle, and stays.
    fn forget_run(&mut self) {
        self.set(Self::SELF_READ, false);
        if !self.has(Self::SETTLING) {
            self.set(Self::CAME_BACK, false);
        }
    }
}

struct Node<V> {
    kind: Kind<V>,
    /// `Some` for properties, `None` for effects.
    value: Option<V>,
    state: NodeState,
    /// Its yes-or-no states ([`Flags`]).
    flags: Flags,
    /// The flush level its queue entry sits on (see `Inner::queues`). A
    /// level is a flush nested in an effect's run, so the call stack ends
    /// long before 65 536 of them.
    queued_level: u16,
    height: u32,
    /// Creation order; breaks height ties so flush order is deterministic.
    seq: u64,
    scope: ScopeId,
    sources: Edges,
    observers: Edges,
    /// Scratch stamp for source diffing.
    mark: u64,
    /// Scratch for source diffing: where this node's observer entry sat
    /// before the diff started.
    scratch: u32,
    /// Stamp of the last frame that recorded a read of this node; 0 once
    /// that run took the read back. Other runs still going may hold it
    /// too (`Inner::hidden`).
    read_stamp: u64,
    /// Stamp of the last run whose reads became its sources.
    done_stamp: u64,
    runs: u32,
    run_epoch: u64,
    /// Bumped whenever the active layer changes, so a closure that was
    /// running when its binding was replaced is not put back.
    binding_gen: u32,
    /// The change ([`Inner::change`]) that took it from what it was last
    /// brought up to date with, or the last one made inside an own queue
    /// that reached it since, if one the queue waits on did first
    /// ([`Inner::restamp_behind`]). Never wraps: what reads as it was
    /// ([`Graph::read_as_it_was`]) and what an own queue tells inside it
    /// go by which change is which.
    marked_by: Change,
    /// Nested noted property hooks holding this observer back.
    note_holds: u16,
    /// How often its result changed in this flush, and whether it looped
    /// ([`Turns`]).
    turns: Turns,
}

/// What loops ask of a binding, in the last byte a node has to spare: the
/// sixteen [`Flags`] are taken.
///
/// It counts the results of a binding that were changes, in the flush its
/// `run_epoch` is of: modulo [`Turns::ROUND`], for only how the counts of a
/// loop's members differ, by one at most, and which are odd is asked
/// ([`entered`]). A flush goes round a loop that no mark follows up to
/// [`Options::max_reruns_per_flush`] times, and the binding the change came in
/// at is then one ahead of those behind it.
///
/// And whether its last result was a change, one that came of the change it
/// is marked by ([`Inner::on_the_way_to`]).
#[derive(Clone, Copy, Default)]
struct Turns(u8);

impl Turns {
    /// Put on in a batch, as a document's bindings are, and not run yet. The
    /// first result is then where the flush starts from and no change that
    /// goes round: nothing answers it before the batch ends.
    const FIRST: u8 = 1 << 7;
    /// Its last change came back as a loop: it keeps what it gave until
    /// something it read changes. What it read going away is no such
    /// change: that is mostly what the loop itself gave back, as the item
    /// of a Loader whose `active` reads `item`, deleted once the turn ends,
    /// and running for it would start the loop over.
    const LOOPED: u8 = 1 << 6;
    /// Its last result was a change, and nothing marked it since.
    const CHANGED: u8 = 1 << 5;
    const ROUND: u8 = 1 << 5;

    /// Starts at none, for another flush.
    fn restart(&mut self) {
        self.0 &= Self::FIRST | Self::LOOPED;
    }

    fn put_on(&mut self, in_batch: bool) {
        self.0 &= Self::LOOPED;
        if in_batch {
            self.0 |= Self::FIRST;
        }
    }

    fn looped(self) -> bool {
        self.0 & Self::LOOPED != 0
    }

    fn set_looped(&mut self, looped: bool) {
        self.0 &= !Self::LOOPED;
        if looped {
            self.0 |= Self::LOOPED;
        }
    }

    fn first(self) -> bool {
        self.0 & Self::FIRST != 0
    }

    /// Its result is a change.
    fn turn(&mut self) {
        if !self.first() {
            self.0 = (self.0 & !(Self::ROUND - 1)) | self.with(true);
        }
        self.0 |= Self::CHANGED;
    }

    /// Another change reached it: what its last one was is past.
    fn marked(&mut self) {
        self.0 &= !Self::CHANGED;
    }

    fn changed(self) -> bool {
        self.0 & Self::CHANGED != 0
    }

    /// It has run.
    fn ran(&mut self) {
        self.0 &= !Self::FIRST;
    }

    /// The count, with the turn of a run still to come.
    fn with(self, to_come: bool) -> u8 {
        (self.0 % Self::ROUND + u8::from(to_come && !self.first())) % Self::ROUND
    }

    /// Whether the count `a` is ahead of `b`.
    fn ahead(a: u8, b: u8) -> bool {
        (1..Self::ROUND / 2).contains(&(a.wrapping_sub(b) % Self::ROUND))
    }
}

/// Whether the reads that `node` (`n`) made in `run`, a [`Reader`]'s stamp,
/// count among its sources: its last finished run's, or, while its runs
/// are cut short, any of them and the whole run before them
/// ([`Inner::kept`]). Stamps only grow, so those are the runs between.
fn finished<V>(kept: &Sparse, n: NodeId, node: &Node<V>, run: u64) -> bool {
    node.done_stamp == run
        || (!kept.is_empty()
            && kept
                .get(n)
                .is_some_and(|from| from <= run && run <= node.done_stamp))
}

impl<V> Node<V> {
    fn is_eager(&self, all: bool) -> bool {
        match &self.kind {
            Kind::Effect(_) | Kind::Told { .. } => true,
            Kind::Property(p) => self.flags.has(Flags::EAGER) || (all && p.is_bound()),
        }
    }

    /// An effect a change reached that has not run for it. A told node is
    /// not one: its owner reads what changed when it has use for it.
    fn runs_when_due(&self) -> bool {
        matches!(self.kind, Kind::Effect(_))
            && matches!(self.state, NodeState::Dirty | NodeState::Check)
    }
}

struct Scope {
    parent: Option<ScopeId>,
    /// Children form an intrusive doubly linked list in creation order, so a
    /// child unlinks itself in O(1) and disposal order stays "newest first".
    first_child: Option<ScopeId>,
    last_child: Option<ScopeId>,
    prev: Option<ScopeId>,
    next: Option<ScopeId>,
    nodes: Vec<NodeId>,
    /// Dead entries in `nodes`; compacted when they dominate.
    dead: usize,
    frozen_self: bool,
    /// Parked on its own ([`Graph::set_parked`]).
    parked: bool,
    /// Effective: this scope or an ancestor is frozen or parked.
    frozen: bool,
    deferred: Vec<NodeId>,
    cleanups: Vec<Box<dyn FnOnce()>>,
}

impl Scope {
    fn new(parent: Option<ScopeId>, frozen: bool) -> Self {
        Scope {
            parent,
            first_child: None,
            last_child: None,
            prev: None,
            next: None,
            nodes: Vec::new(),
            dead: 0,
            frozen_self: false,
            parked: false,
            frozen,
            deferred: Vec::new(),
            cleanups: Vec::new(),
        }
    }
}

struct Frame {
    /// `None` for an `untrack` frame.
    node: Option<NodeId>,
    stamp: u64,
    reads: Vec<NodeId>,
    /// A fault stopped the run before it read all it would have
    /// ([`Graph::cut_short`]): it keeps its old sources besides its reads.
    cut_short: bool,
}

/// A run still going whose read of `node` another run took over
/// (`read_stamp` names one run only): a run nested in it read `node` after
/// it, or another reader was adopted. While the run stamped `by` holds
/// `read_stamp`, a change of `node` reaches the hidden run too; when it
/// ends, `node` names the hidden run again ([`unhide`]).
#[derive(Clone, Copy)]
struct Hidden {
    node: NodeId,
    stamp: u64,
    by: u64,
}

struct Inner<V> {
    nodes: Slots<NodeId, Node<V>>,
    /// [`Graph::set_node_data`]'s tags, beside the nodes: few nodes have
    /// one, and every node would pay for the room. Sorted by node, as
    /// `kept` is: both stay small and are looked in only when not empty.
    tags: Sparse,
    /// For a node whose runs since its last whole one were cut short
    /// ([`Graph::cut_short`]), that whole run's stamp, or the first
    /// cut-short run's when none finished whole: what those runs read
    /// without a node still reaches the node, as its node sources do,
    /// since each stopped before reading everything. Beside the nodes, as
    /// the tags are: few runs are cut short.
    kept: Sparse,
    scopes: Table<ScopeId, Scope>,
    root: ScopeId,
    /// Queued roots, one heap per flush level. A flush nested in an effect
    /// (a write it makes) runs every root that waits, so what the writer
    /// reads next is up to date. Each such root can write and nest once
    /// more, so past [`SHARED_FLUSH_DEPTH`] an effect that runs opens a
    /// level of its own and a flush nested in it drains only what that run
    /// queued. The call stack then grows with the chain of changes, as
    /// Qt's handlers nest, and not with the number of waiting roots.
    queues: Vec<Queue>,
    frames: Vec<Frame>,
    /// The runs still going that another one hid ([`Hidden`]): entries
    /// only for the runs going, so few, and none once no run is.
    hidden: SmallVec<[Hidden; 4]>,
    read_pool: Vec<Vec<NodeId>>,
    /// Node lists of disposed scopes, emptied, for the scopes made next: a
    /// view that makes and disposes delegates grows no list after the first.
    node_lists: Vec<Vec<NodeId>>,
    /// What a scope's disposal took out of its nodes that may hold user
    /// closures or values, waiting to be dropped once the graph is no
    /// longer borrowed. Kept, empty, for the next disposal. Only these
    /// parts: the rest of a node is three times their size, and moving it
    /// here was a good part of what disposing a node cost.
    dead_nodes: Vec<(Kind<V>, Option<V>)>,
    walk_pool: Vec<Vec<(NodeId, u32)>>,
    /// (node, colour, read stamp of the node that sent the mark).
    mark_stack: Vec<(NodeId, NodeState, u64)>,
    /// Nodes currently computing, outermost first.
    eval_stack: Vec<NodeId>,
    /// Work put off, with what it waits for. One list for both kinds: few
    /// programs put off any, and each has the graph.
    after: Vec<(Until, Box<dyn FnOnce()>)>,
    /// The node whose freshly computed value is being announced. A mark
    /// that travels back to it closes a dependency cycle.
    wave_origin: Option<NodeId>,
    /// How many [`Graph::update`] walks are open since the innermost
    /// computation began: a pull a binding's own reads start is a walk of
    /// its own, not part of the one that ran it.
    walks: u32,
    /// Bindings whose cycle was found inside a walk, with the evaluation
    /// depth they settled at and the cycle: they go on settling until that
    /// walk is done (`Graph::settle`).
    settling: Vec<(usize, NodeId, Vec<NodeId>)>,
    /// The bindings a loop through a placed property has gone on to and
    /// that are being brought up to date for it (`settle`).
    passed_on: Vec<NodeId>,
    batch_depth: u32,
    /// Batches still open that a [`BatchLift`] has lifted for now: what
    /// they hold back is not done, so the scopes to freeze wait for them.
    lifted: u32,
    flush_depth: u32,
    /// Scopes to freeze once the work under way is done (`set_frozen`).
    freeze_later: Vec<ScopeId>,
    /// [`Kind::Told`] nodes a change reached, to be told when it has
    /// spread.
    told: Waiting,
    /// Noted properties a change reached, told with [`Kind::Told`] nodes.
    noted: Waiting,
    /// The properties a lift walk ([`Inner::lift_behind`]) went past in
    /// the innermost own queue, to be walked again in the next.
    lift_walked: Vec<NodeId>,
    /// The properties a restamp walk ([`Inner::restamp_behind`]) went
    /// past in the innermost own queue.
    restamp_walked: Vec<NodeId>,
    /// The properties a pull walk ([`Inner::pull_in_behind`]) went past
    /// on the innermost flush level, to be walked again on the next.
    pull_walked: Vec<NodeId>,
    /// Scratch for [`Inner::lift_behind`], kept for its room.
    lift_stack: Vec<NodeId>,
    /// Who is told of them ([`Graph::set_note_handler`]).
    note_handler: Option<Rc<dyn Fn(NodeId)>>,
    /// Counts the changes that mark observers: what a node's `marked_by`
    /// is told of.
    change: Change,
    /// The change the marks being passed on are of.
    marking: Change,
    /// While a [`Graph::watch_ahead`] handler runs: the change it is told
    /// of. A binding that change reached reads as it was.
    ahead: Option<Change>,
    /// The changes waiting for a [`LevelGuard`] to be told, an own queue's
    /// run of them each: those after the first and up to the last.
    waiting_changes: Vec<(Change, Change)>,
    /// What was read so, to be brought up to date when the flush has run
    /// what it had to, as Qt's bindings are once their change has spread:
    /// the next change reads them as they were then. Kept for the next.
    read_ahead: Vec<NodeId>,
    flush_epoch: u64,
    tick: u64,
    seq: u64,
    next_override: u64,
    options: Options<V>,
    stats: Stats,
    diagnostics: Vec<Diagnostic>,
    dropped_diagnostics: usize,
    handler: Option<DiagnosticHandler>,
    /// Its journal, and the values of covered bindings.
    seldom: Seldom<V>,
    /// `Some` in a flush that is near the re-run cap ([`Trace`]).
    trace: Option<Box<Trace>>,
}

/// What few programs have the graph keep: one word in the graph, which every
/// program has, until there is some.
struct Seldom<V>(Option<Box<Kept<V>>>);

struct Kept<V> {
    /// `Some` while the graph keeps its changes ([`Graph::set_journaled`]).
    journal: Option<Journal<V>>,
    /// The last value of a base whose binding an override covers
    /// ([`Graph::base_last`]), until the last override is off. Here and not
    /// beside the property's overrides, where an anchor's hold would pay for
    /// the room too: most items have one in a program with no state.
    base_lasts: SecondarySlots<NodeId, V>,
}

impl<V> Seldom<V> {
    const NONE: Self = Seldom(None);

    fn made(&mut self) -> &mut Kept<V> {
        self.0.get_or_insert_with(|| {
            Box::new(Kept {
                journal: None,
                base_lasts: SecondarySlots::new(),
            })
        })
    }

    fn journal(&self) -> Option<&Journal<V>> {
        self.0.as_ref()?.journal.as_ref()
    }

    fn journal_mut(&mut self) -> Option<&mut Journal<V>> {
        self.0.as_mut()?.journal.as_mut()
    }

    fn base_last(&self, n: NodeId) -> Option<&V> {
        self.0.as_ref()?.base_lasts.get(n)
    }

    /// Hands back the value kept until now, to be dropped outside the
    /// borrow.
    fn keep_base_last(&mut self, n: NodeId, v: V) -> Option<V> {
        self.made().base_lasts.insert(n, v)
    }

    /// As [`Seldom::keep_base_last`], with nothing kept from now on.
    fn forget_base_last(&mut self, n: NodeId) -> Option<V> {
        self.0.as_mut()?.base_lasts.remove(n)
    }
}

/// The changes kept while journaled.
struct Journal<V> {
    changes: Vec<Changed<V>>,
    dropped: u64,
}

/// A node's value changed: what it was, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed<V> {
    pub node: NodeId,
    /// `None` for a node that had no value yet.
    pub old: Option<V>,
    pub new: V,
}

/// The most changes kept between two takes; the later are counted.
pub const MAX_JOURNAL: usize = 4_096;

impl<V: Clone> Journal<V> {
    fn keep(&mut self, node: NodeId, old: Option<V>, new: &V) {
        if self.changes.len() >= MAX_JOURNAL {
            self.dropped += 1;
            return;
        }
        self.changes.push(Changed {
            node,
            old,
            new: new.clone(),
        });
    }
}

/// A single-threaded push-pull reactive graph over values of type `V`.
///
/// All methods take `&self`: binding and effect closures receive the same
/// `&Graph` and may read, write and create nodes re-entrantly. Internal state
/// sits in one `RefCell` that is never borrowed while user code runs.
pub struct Graph<V> {
    inner: RefCell<Inner<V>>,
}

impl<V> fmt::Debug for Graph<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.inner.try_borrow() {
            Ok(i) => f
                .debug_struct("Graph")
                .field("nodes", &i.nodes.len())
                .field("scopes", &i.scopes.len())
                .field("stats", &i.stats)
                .finish_non_exhaustive(),
            Err(_) => f.write_str("Graph { <busy> }"),
        }
    }
}

impl<V: Clone + PartialEq + 'static> Default for Graph<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Clone + PartialEq + 'static> Graph<V> {
    /// A lazy graph that compares values with `PartialEq`.
    pub fn new() -> Self {
        Self::with_options(Options::default())
    }
}

/// What [`Graph::run_once`] did.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ran {
    /// There was nothing to run.
    Nothing,
    Done,
    /// The binding was given another as it ran, which has not run yet.
    Replaced,
}

/// Ends a computation that unwinds, so a panicking binding leaves the graph
/// consistent and retryable. One that returns ends in [`Graph::run_once`].
struct ComputeGuard<'g, V: Clone + 'static> {
    graph: &'g Graph<V>,
    node: NodeId,
    gen_: u32,
    compute: Option<Compute<V>>,
}

impl<V: Clone + 'static> Drop for ComputeGuard<'_, V> {
    fn drop(&mut self) {
        let compute = self.compute.take();
        self.graph
            .finish(self.node, self.gen_, compute, None, false);
    }
}

/// Keeps a property's direct observers held until this guard drops.
#[derive(Debug)]
pub struct ObserverHold<'g, V: Clone + 'static>(&'g Graph<V>, NodeId);

impl<V: Clone + 'static> Drop for ObserverHold<'_, V> {
    fn drop(&mut self) {
        self.0.release_observers(self.1);
    }
}

struct BatchGuard<'g, V: Clone + 'static>(&'g Graph<V>);

impl<V: Clone + 'static> Drop for BatchGuard<'_, V> {
    fn drop(&mut self) {
        self.0.leave_batch();
    }
}

impl<V: Clone + 'static> Graph<V> {
    /// What a [`BatchGuard`] does, once rather than in each batch's caller.
    #[inline(never)]
    fn leave_batch(&self) {
        let (outermost, lifted) = {
            let mut i = self.inner.borrow_mut();
            i.batch_depth -= 1;
            (i.batch_depth == 0, i.lifted > 0)
        };
        if outermost && !crate::panicking() {
            self.flush();
            // Where nothing was queued, no flush ran what waited for it.
            self.run_after_flush(1);
            if !lifted {
                self.freeze_waiting();
            }
        }
    }
}

/// Closes the flush level an effect's run opened, on every exit. What is
/// still queued on it waits on the level below.
/// What is queued while this lives waits for no one and is run by the
/// flushes under it; what was queued before waits until it drops. Anything
/// left when it drops, in a batch still open, goes to the level below.
#[derive(Debug)]
pub struct LevelGuard<'g, V: Clone + 'static>(&'g Graph<V>, usize, Option<Floors>);

/// How much of `Inner::told` and `Inner::noted` an own queue
/// ([`Graph::own_queue`]) leaves to the level below.
#[derive(Debug, Clone, Copy, Default)]
struct Floors {
    told: Floor,
    noted: Floor,
}

/// What of a [`Waiting`] list an own queue leaves to the level below.
#[derive(Debug, Clone, Copy, Default)]
struct Floor {
    len: usize,
    /// How many of those still wait there, not lifted ([`lift`]): once
    /// none does, a change made inside the queue has nothing to lift. Of
    /// a level below that comes back, it may count some lifted since: it
    /// only says when there is nothing to look for.
    below: usize,
}

/// [`Kind::Told`] nodes or noted properties waiting to be told, last in
/// first out.
#[derive(Default)]
struct Waiting {
    ids: Vec<NodeId>,
    /// Entries a lift ([`lift`]) left: dead ids, skipped when they come up.
    dead: usize,
    /// What the innermost own queue leaves to the level below.
    floor: Floor,
}

impl Waiting {
    /// Puts `n` on top, returning where it waits.
    fn push(&mut self, n: NodeId) -> u32 {
        let at = self.ids.len() as u32;
        self.ids.push(n);
        at
    }

    /// Takes the entry at `at` out of the wait: it is a dead id from here
    /// on, skipped when it comes up.
    fn forget(&mut self, at: u32) {
        let at = at as usize;
        self.ids[at] = NodeId::default();
        self.dead += 1;
        if at < self.floor.len {
            self.floor.below = self.floor.below.saturating_sub(1);
        }
    }

    /// The next to tell above the floor.
    fn next(&mut self) -> Option<NodeId> {
        while self.ids.len() > self.floor.len {
            let n = self.ids.pop()?;
            if n != NodeId::default() {
                return Some(n);
            }
            self.dead -= 1;
        }
        None
    }

    /// The floor of an own queue opening now, in place of the one it
    /// gives back.
    fn open(&mut self) -> Floor {
        let len = self.ids.len();
        core::mem::replace(
            &mut self.floor,
            Floor {
                len,
                below: len - self.dead,
            },
        )
    }

    fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

impl<V: Clone + 'static> Drop for LevelGuard<'_, V> {
    fn drop(&mut self) {
        let mut g = self.0.inner.borrow_mut();
        let i = &mut *g;
        i.waiting_changes.truncate(self.1);
        if let Some(floors) = self.2 {
            i.told.floor = floors.told;
            i.noted.floor = floors.noted;
            i.forget_lift_walks();
            i.forget_restamp_walks();
        }
        i.forget_pull_walks();
        let Some(left) = i.queues.pop() else {
            return;
        };
        let below = i.queues.len().saturating_sub(1);
        if i.queues.is_empty() {
            i.queues.push(Queue::new());
        }
        for entry in left.drain() {
            let n = entry.2;
            if let Some(node) = i.nodes.get_mut(n)
                && node.flags.has(Flags::QUEUED)
                && node.queued_level as usize == below + 1
            {
                node.queued_level = below as u16;
                i.queues[below].push(entry);
            }
        }
    }
}

/// The batches open when it was made, lifted while it lives
/// ([`Graph::lift_batches`]).
#[derive(Debug)]
pub struct BatchLift<'g, V: Clone + 'static>(&'g Graph<V>, u32);

impl<V: Clone + 'static> Drop for BatchLift<'_, V> {
    fn drop(&mut self) {
        let mut i = self.0.inner.borrow_mut();
        i.batch_depth += self.1;
        i.lifted -= self.1;
    }
}

/// What work that was put off waits for (`Inner::after`).
enum Until {
    /// The node has its value ([`Graph::after_evaluation`]).
    Valued(NodeId),
    /// A flush is done ([`Graph::after_flush`]): one no deeper than
    /// `depth`, that runs the queue `level` or one below it. The call stack
    /// ends long before either is 65 536, as `Node::queued_level` says; so
    /// small, both fit where the node is.
    Flushed { depth: u16, level: u16 },
}

struct FlushGuard<'g, V: Clone + 'static>(&'g Graph<V>);

impl<V: Clone + 'static> Drop for FlushGuard<'_, V> {
    fn drop(&mut self) {
        let idle = {
            let mut i = self.0.inner.borrow_mut();
            i.flush_depth -= 1;
            if i.flush_depth == 0
                && let Some(trace) = i.trace.take()
            {
                // Held still only when the flush unwinds.
                for held in trace.held {
                    if let Some(node) = i.nodes.get_mut(held.node) {
                        node.flags.set(Flags::SETTLING, false);
                    }
                }
            }
            i.flush_depth == 0 && i.batch_depth == 0 && i.lifted == 0
        };
        if idle && !crate::panicking() {
            self.0.freeze_waiting();
        }
    }
}

/// Ends a node's settling on every exit, including unwinding, unless it
/// was handed on to the walk it settled in (`keep`).
struct SettleGuard<'g, V: Clone + 'static> {
    graph: &'g Graph<V>,
    node: NodeId,
    keep: bool,
}

impl<V: Clone + 'static> Drop for SettleGuard<'_, V> {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        if let Some(node) = self.graph.inner.borrow_mut().nodes.get_mut(self.node) {
            node.flags.set(Flags::SETTLING, false);
        }
    }
}

/// Holds a bound property, and the bindings its change came through, while
/// a handler of the change runs, with the flush level the handler runs on.
struct HandlerHold<'g, V: Clone + 'static>(
    &'g Graph<V>,
    SmallVec<[NodeId; 2]>,
    Option<LevelGuard<'g, V>>,
);

impl<V: Clone + 'static> Drop for HandlerHold<'_, V> {
    fn drop(&mut self) {
        // The hold ends on the handler's level: a write of a source that
        // its end brings up to date flushes only what that write queued,
        // and what waited from before the hold runs once it has ended.
        // The property's own first, then what led to it, as Qt's updates
        // return.
        for n in core::mem::take(&mut self.1) {
            self.0.end_handler_hold(n);
        }
        drop(self.2.take());
    }
}

/// One open [`Graph::update`] walk; the last to close ends what settled
/// in it.
struct WalkGuard<'g, V: Clone + 'static>(&'g Graph<V>);

impl<'g, V: Clone + 'static> WalkGuard<'g, V> {
    fn open(graph: &'g Graph<V>) -> Self {
        graph.inner.borrow_mut().walks += 1;
        WalkGuard(graph)
    }
}

impl<V: Clone + 'static> Drop for WalkGuard<'_, V> {
    fn drop(&mut self) {
        let done = {
            let mut i = self.0.inner.borrow_mut();
            i.walks -= 1;
            i.walks == 0 && !i.settling.is_empty()
        };
        if done {
            self.0.end_settling();
        }
    }
}

/// Takes a binding off `Inner::passed_on` however its update ends.
struct PassedOn<'g, V: Clone + 'static>(&'g Graph<V>, NodeId);

impl<V: Clone + 'static> Drop for PassedOn<'_, V> {
    fn drop(&mut self) {
        let mut i = self.0.inner.borrow_mut();
        if let Some(at) = i.passed_on.iter().rposition(|&m| m == self.1) {
            i.passed_on.remove(at);
        }
    }
}

/// While a node computes, the walks of whoever ran it are not its own;
/// they are put back when it is done.
struct WalksAside<'g, V: Clone + 'static>(&'g Graph<V>, u32);

impl<'g, V: Clone + 'static> WalksAside<'g, V> {
    fn new(graph: &'g Graph<V>) -> Self {
        let walks = core::mem::take(&mut graph.inner.borrow_mut().walks);
        WalksAside(graph, walks)
    }
}

impl<V: Clone + 'static> Drop for WalksAside<'_, V> {
    fn drop(&mut self) {
        self.0.inner.borrow_mut().walks = self.1;
    }
}

/// Puts back the change an enclosing [`Graph::watch_ahead`] handler was
/// told of, on every exit.
struct AheadGuard<'g, V: Clone + 'static>(&'g Graph<V>, Option<Change>);

impl<V: Clone + 'static> Drop for AheadGuard<'_, V> {
    fn drop(&mut self) {
        self.0.inner.borrow_mut().ahead = self.1;
    }
}

struct UntrackGuard<'g, V: Clone + 'static>(&'g Graph<V>);

impl<V: Clone + 'static> Drop for UntrackGuard<'_, V> {
    fn drop(&mut self) {
        self.0.leave_untracked();
    }
}

/// Disposes its scope when dropped.
pub struct ScopeHandle<'g, V: Clone + 'static> {
    graph: &'g Graph<V>,
    id: ScopeId,
}

impl<V: Clone + 'static> ScopeHandle<'_, V> {
    /// The scope this handle owns.
    pub fn id(&self) -> ScopeId {
        self.id
    }
}

impl<V: Clone + 'static> fmt::Debug for ScopeHandle<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScopeHandle").field(&self.id).finish()
    }
}

impl<V: Clone + 'static> Drop for ScopeHandle<'_, V> {
    fn drop(&mut self) {
        // Already disposed by hand is fine.
        let _ = self.graph.dispose_scope(self.id);
    }
}

impl<V: Clone + 'static> Graph<V> {
    /// A graph with explicit options (custom equality, `--eager` mode, caps).
    pub fn with_options(options: Options<V>) -> Self {
        let mut scopes = Table::default();
        let root = scopes.insert(Scope::new(None, false));
        Graph {
            inner: RefCell::new(Inner {
                nodes: Slots::new(),
                tags: Sparse::new(),
                kept: Sparse::new(),
                scopes,
                root,
                queues: vec![Queue::new()],
                frames: Vec::new(),
                hidden: SmallVec::new(),
                read_pool: Vec::new(),
                node_lists: Vec::new(),
                dead_nodes: Vec::new(),
                walk_pool: Vec::new(),
                mark_stack: Vec::new(),
                eval_stack: Vec::new(),
                after: Vec::new(),
                wave_origin: None,
                walks: 0,
                settling: Vec::new(),
                passed_on: Vec::new(),
                batch_depth: 0,
                lifted: 0,
                flush_depth: 0,
                freeze_later: Vec::new(),
                told: Waiting::default(),
                noted: Waiting::default(),
                lift_walked: Vec::new(),
                pull_walked: Vec::new(),
                restamp_walked: Vec::new(),
                lift_stack: Vec::new(),
                note_handler: None,
                change: 0,
                marking: 0,
                ahead: None,
                read_ahead: Vec::new(),
                waiting_changes: Vec::new(),
                flush_epoch: 0,
                tick: 0,
                seq: 0,
                next_override: 1,
                options,
                stats: Stats::default(),
                diagnostics: Vec::new(),
                dropped_diagnostics: 0,
                handler: None,
                seldom: Seldom::NONE,
                trace: None,
            }),
        }
    }

    // ----------------------------------------------------------------- scopes

    /// The root scope. It lives as long as the graph.
    pub fn root(&self) -> ScopeId {
        self.inner.borrow().root
    }

    /// Creates a child scope. It starts frozen if `parent` is frozen.
    pub fn create_scope(&self, parent: ScopeId) -> Result<ScopeId, ReactiveError> {
        let mut i = self.inner.borrow_mut();
        let frozen = i
            .scopes
            .get(parent)
            .ok_or(ReactiveError::DeadScope(parent))?
            .frozen;
        let mut scope = Scope::new(Some(parent), frozen);
        scope.nodes = i.node_lists.pop().unwrap_or_default();
        let id = i.scopes.insert(scope);
        let tail = i.scopes[parent].last_child.replace(id);
        i.scopes[id].prev = tail;
        match tail {
            Some(t) => i.scopes[t].next = Some(id),
            None => i.scopes[parent].first_child = Some(id),
        }
        Ok(id)
    }

    /// How many nodes `scope` holds, not counting its children's (`0` for
    /// a dead scope). Nodes disposed one by one may still be counted.
    pub fn scope_len(&self, scope: ScopeId) -> usize {
        self.inner
            .borrow()
            .scopes
            .get(scope)
            .map_or(0, |s| s.nodes.len())
    }

    /// Makes room in `scope` for `nodes` nodes in all, so that a scope
    /// whose size is known (another made from the same declaration had
    /// that many) is not grown a few nodes at a time.
    pub fn reserve_scope(&self, scope: ScopeId, nodes: usize) {
        if let Some(s) = self.inner.borrow_mut().scopes.get_mut(scope) {
            let more = nodes.saturating_sub(s.nodes.len());
            // The size is known, so no room beyond it.
            s.nodes.reserve_exact(more);
        }
    }

    /// Creates a child scope that is disposed when the handle drops.
    pub fn scope_handle(&self, parent: ScopeId) -> Result<ScopeHandle<'_, V>, ReactiveError> {
        Ok(ScopeHandle {
            graph: self,
            id: self.create_scope(parent)?,
        })
    }

    /// Whether the scope still exists.
    pub fn scope_alive(&self, scope: ScopeId) -> bool {
        self.inner.borrow().scopes.contains_key(scope)
    }

    /// Registers a callback that runs when the scope is disposed, after its
    /// child scopes and before its own nodes. Callbacks run in reverse
    /// registration order.
    pub fn on_dispose(
        &self,
        scope: ScopeId,
        f: impl FnOnce() + 'static,
    ) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        let s = i
            .scopes
            .get_mut(scope)
            .ok_or(ReactiveError::DeadScope(scope))?;
        s.cleanups.push(Box::new(f));
        Ok(())
    }

    /// Disposes a scope: child scopes first (newest first), then the
    /// scope's cleanups, then its nodes (newest first). Observers outside
    /// the scope are marked dirty and re-run in one flush.
    pub fn dispose_scope(&self, scope: ScopeId) -> Result<(), ReactiveError> {
        {
            let i = self.inner.borrow();
            if scope == i.root {
                return Err(ReactiveError::RootScope);
            }
            if !i.scopes.contains_key(scope) {
                return Err(ReactiveError::DeadScope(scope));
            }
        }
        self.batch(|| self.dispose_scope_inner(scope));
        Ok(())
    }

    fn dispose_scope_inner(&self, scope: ScopeId) {
        // A snapshot: a cleanup may dispose or add siblings while we walk.
        let children = {
            let i = self.inner.borrow();
            let Some(s) = i.scopes.get(scope) else {
                return;
            };
            let mut children = Vec::new();
            let mut cur = s.first_child;
            while let Some(c) = cur {
                children.push(c);
                cur = i.scopes[c].next;
            }
            children
        };
        for child in children.into_iter().rev() {
            self.dispose_scope_inner(child);
        }
        let cleanups = match self.inner.borrow_mut().scopes.get_mut(scope) {
            Some(s) => core::mem::take(&mut s.cleanups),
            None => return,
        };
        for cleanup in cleanups.into_iter().rev() {
            cleanup();
        }
        let mut nodes = match self.inner.borrow_mut().scopes.get_mut(scope) {
            Some(s) => core::mem::take(&mut s.nodes),
            None => return,
        };
        self.dispose_together(Going::Scope(scope), &nodes);
        nodes.clear();
        self.inner.borrow_mut().give_back_node_list(nodes);
        let mut leftover = {
            let mut i = self.inner.borrow_mut();
            match i.scopes.remove(scope) {
                Some(s) => {
                    i.unlink_scope(&s);
                    s.nodes
                }
                None => Vec::new(),
            }
        };
        // Nodes a cleanup created in this scope go too.
        self.dispose_together(Going::Scope(scope), &leftover);
        leftover.clear();
        self.inner.borrow_mut().give_back_node_list(leftover);
    }

    /// Freezes or thaws a scope (ARCHITECTURE.md §8.3). While a scope is
    /// frozen, effects it or its descendants own are parked instead of run;
    /// repeated changes coalesce, and on thaw each parked effect runs once
    /// against the latest values. Bindings are unaffected: they stay lazy
    /// and still evaluate when read.
    ///
    /// Freezing stops work to come, not work already caused: asked for
    /// inside a batch or while effects run, it takes hold once those
    /// effects have run. A page hidden and frozen in one statement still
    /// sees itself hidden. Thawing is at once.
    pub fn set_frozen(&self, scope: ScopeId, frozen: bool) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            if !g.scopes.contains_key(scope) {
                return Err(ReactiveError::DeadScope(scope));
            }
            g.freeze_later.retain(|s| *s != scope);
            if frozen && (g.batch_depth > 0 || g.lifted > 0 || g.flush_depth > 0) {
                g.freeze_later.push(scope);
                return Ok(());
            }
            g.scopes[scope].frozen_self = frozen;
            g.refreeze(scope);
        }
        self.flush_if_idle();
        Ok(())
    }

    /// Parks the effects of `scope` and its descendants as
    /// [`Graph::set_frozen`] does, or lets them run. For what is left half
    /// made between two batches, where nothing in it is to run before the
    /// rest is there: it takes hold at once, so the effects the open batch
    /// has queued are parked too.
    ///
    /// Whoever makes a scope parks it and whoever shows it freezes it, and
    /// neither knows of the other: a thaw lets nothing parked run, and a
    /// scope that is parked no more stays frozen if it was.
    pub fn set_parked(&self, scope: ScopeId, parked: bool) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let s = g.scopes.get_mut(scope);
            s.ok_or(ReactiveError::DeadScope(scope))?.parked = parked;
            g.refreeze(scope);
        }
        self.flush_if_idle();
        Ok(())
    }

    /// Freezes the scopes `set_frozen` put off, now that nothing runs.
    fn freeze_waiting(&self) {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        for scope in core::mem::take(&mut i.freeze_later) {
            if let Some(s) = i.scopes.get_mut(scope) {
                s.frozen_self = true;
                i.refreeze(scope);
            }
        }
    }

    /// Moves `scope` (with its subtree) to the end of `new_parent`'s
    /// children, so it is disposed with `new_parent` from now on. O(1) for
    /// the move itself; finding a cycle walks `new_parent`'s ancestors, and
    /// a change of the effective frozen state walks the subtree.
    ///
    /// Fails for the root, a disposed scope, or a `new_parent` inside
    /// `scope`'s subtree.
    pub fn reparent_scope(&self, scope: ScopeId, new_parent: ScopeId) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if scope == i.root {
                return Err(ReactiveError::RootScope);
            }
            let old_parent = i
                .scopes
                .get(scope)
                .ok_or(ReactiveError::DeadScope(scope))?
                .parent;
            if !i.scopes.contains_key(new_parent) {
                return Err(ReactiveError::DeadScope(new_parent));
            }
            let mut cur = Some(new_parent);
            while let Some(c) = cur {
                if c == scope {
                    return Err(ReactiveError::ScopeCycle {
                        scope,
                        parent: new_parent,
                    });
                }
                cur = i.scopes[c].parent;
            }
            if old_parent == Some(new_parent) && i.scopes[new_parent].last_child == Some(scope) {
                return Ok(());
            }
            let (prev, next) = (i.scopes[scope].prev, i.scopes[scope].next);
            i.unlink_links(old_parent, prev, next);
            let tail = i.scopes[new_parent].last_child.replace(scope);
            {
                let s = &mut i.scopes[scope];
                s.parent = Some(new_parent);
                s.prev = tail;
                s.next = None;
            }
            match tail {
                Some(t) => i.scopes[t].next = Some(scope),
                None => i.scopes[new_parent].first_child = Some(scope),
            }
            let was = i.scopes[scope].frozen;
            let own = i.scopes[scope].frozen_self || i.scopes[scope].parked;
            let now = i.scopes[new_parent].frozen || own;
            if was != now {
                i.refreeze(scope);
            }
        }
        self.flush_if_idle();
        Ok(())
    }

    /// The scope's parent; `None` for the root or a disposed scope.
    pub fn scope_parent(&self, scope: ScopeId) -> Option<ScopeId> {
        self.inner.borrow().scopes.get(scope)?.parent
    }

    /// Whether the scope is frozen or parked, directly or through an
    /// ancestor.
    pub fn is_frozen(&self, scope: ScopeId) -> bool {
        self.inner
            .borrow()
            .scopes
            .get(scope)
            .is_some_and(|s| s.frozen)
    }

    // ------------------------------------------------------------ creation

    /// Creates a plain property with provenance [`Provenance::Default`].
    pub fn property(&self, scope: ScopeId, value: V) -> Result<NodeId, ReactiveError> {
        self.property_with(scope, value, Provenance::Default)
    }

    /// Creates a plain property whose value already has a history: a host
    /// that makes nodes on demand uses it for a property that was assigned
    /// before anything observed it. Unlike a [`WriteKind::Initial`] write
    /// after [`Graph::property`] it never flushes, so it is safe in the
    /// middle of a binding's evaluation.
    pub fn property_with(
        &self,
        scope: ScopeId,
        value: V,
        provenance: Provenance,
    ) -> Result<NodeId, ReactiveError> {
        let mut i = self.inner.borrow_mut();
        i.insert_node(
            scope,
            Kind::Property(Prop {
                base: Layer {
                    content: Content::Value(None),
                    provenance,
                    cover: false,
                    hold: false,
                    giver: Giver::Any,
                    from: BoundBy::Author,
                },
                overrides: Overrides::NONE,
                animated: false,
                host: false,
                placed: false,
                noted_at: 0,
                past: Past::default(),
            }),
            Some(value),
            NodeState::Clean,
        )
    }

    /// Creates a bound property. It is lazy: `f` first runs when the value
    /// is read (or at the next flush in eager mode). `initial` is what a
    /// binding loop sees before the first evaluation finishes.
    pub fn binding(
        &self,
        scope: ScopeId,
        initial: V,
        f: impl FnMut(&Graph<V>) -> V + 'static,
    ) -> Result<NodeId, ReactiveError> {
        let n = {
            let mut i = self.inner.borrow_mut();
            let n = i.insert_node(
                scope,
                Kind::Property(Prop {
                    base: Layer {
                        content: Content::Binding(Some(Box::new(f))),
                        provenance: Provenance::Bound,
                        cover: false,
                        hold: false,
                        giver: Giver::Any,
                        from: BoundBy::Author,
                    },
                    overrides: Overrides::NONE,
                    animated: false,
                    host: false,
                    placed: false,
                    noted_at: 0,
                    past: Past::default(),
                }),
                Some(initial),
                NodeState::Dirty,
            )?;
            if i.options.eager {
                let Inner { nodes, queues, .. } = &mut *i;
                enqueue(queues, n, &mut nodes[n]);
            }
            n
        };
        self.flush_if_idle();
        Ok(n)
    }

    /// Creates an effect root. It runs once now (or when the current batch
    /// ends, or on thaw), then again whenever something it read changes.
    /// Effects run synchronously in height order before the write that
    /// triggered them returns.
    pub fn effect(
        &self,
        scope: ScopeId,
        f: impl FnMut(&Graph<V>) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        self.effect_boxed(scope, Box::new(f))
    }

    /// [`Graph::effect`] of a closure in its box already. A caller that is
    /// generic over the closure itself keeps no copy of what follows.
    pub fn effect_boxed(&self, scope: ScopeId, f: EffectFn<V>) -> Result<NodeId, ReactiveError> {
        let n = {
            let mut i = self.inner.borrow_mut();
            let n = i.insert_node(scope, Kind::Effect(Some(f)), None, NodeState::Dirty)?;
            let Inner { nodes, queues, .. } = &mut *i;
            enqueue(queues, n, &mut nodes[n]);
            n
        };
        self.flush_if_idle();
        Ok(n)
    }

    /// [`Graph::effect`] whose first run is now, before this returns, even
    /// inside a batch or another node's run, as a binding read there is
    /// evaluated. For an owner that has use for what the run reads at once
    /// and would otherwise read it a second time, untracked. In a frozen
    /// scope it waits for the thaw as any effect does.
    pub fn effect_now(
        &self,
        scope: ScopeId,
        f: impl FnMut(&Graph<V>) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        self.effect_now_boxed(scope, Box::new(f))
    }

    /// [`Graph::effect_now`] of a closure in its box already.
    pub fn effect_now_boxed(
        &self,
        scope: ScopeId,
        f: EffectFn<V>,
    ) -> Result<NodeId, ReactiveError> {
        let (n, now) = {
            let mut i = self.inner.borrow_mut();
            let n = i.insert_node(scope, Kind::Effect(Some(f)), None, NodeState::Dirty)?;
            let now = !i.scopes[scope].frozen;
            if !now {
                let Inner { nodes, queues, .. } = &mut *i;
                enqueue(queues, n, &mut nodes[n]);
            }
            (n, now)
        };
        if now {
            self.recompute(n);
        }
        self.flush_if_idle();
        Ok(n)
    }

    /// Runs an eager effect now, satisfying its pending run before a native
    /// change hook returns. A clean effect also runs; callers use this where
    /// they know the value it read has just changed.
    pub fn run_effect_now(&self, n: NodeId) {
        self.recompute(n);
        self.flush_if_idle();
    }

    /// Runs the effect `n` now if a change reached it that it has not run
    /// for, as [`Graph::run_due_in`] does for a scope's.
    pub fn run_if_due(&self, n: NodeId) {
        let due = {
            let i = self.inner.borrow();
            i.nodes.get(n).is_some_and(|node| {
                node.runs_when_due() && i.scopes.get(node.scope).is_some_and(|s| !s.frozen)
            })
        };
        if due {
            self.run_early(n);
            self.flush_if_idle();
        }
    }

    /// Runs now, in the order they were made, the effects `scope` owns
    /// (not its child scopes') that a change reached and that have not run
    /// for it yet: one whose sources only might have changed runs only if
    /// one did. The flush that queued them then finds them done. For an
    /// owner about to read what those effects make, inside a batch or a
    /// handler that runs before the flush reaches them. A frozen scope's
    /// effects wait for the thaw, as they would anyway.
    pub fn run_due_in(&self, scope: ScopeId) {
        let due: Vec<NodeId> = {
            let i = self.inner.borrow();
            let Some(s) = i.scopes.get(scope) else {
                return;
            };
            if s.frozen {
                return;
            }
            s.nodes
                .iter()
                .copied()
                .filter(|n| i.nodes.get(*n).is_some_and(Node::runs_when_due))
                .collect()
        };
        for n in due {
            // An earlier one may have frozen the scope (moved it under a
            // frozen one): the rest wait for the thaw, where the flush
            // parks them.
            let frozen = {
                let i = self.inner.borrow();
                i.nodes
                    .get(n)
                    .is_some_and(|node| i.scopes.get(node.scope).is_some_and(|s| s.frozen))
            };
            if frozen {
                break;
            }
            // An earlier run may have reached it, or ended it.
            self.run_early(n);
        }
        self.flush_if_idle();
    }

    /// Whether an effect `scope` owns (not its child scopes') that is told
    /// of a change instead of running ([`Graph::effect_told`]) has a change
    /// it has not read yet: its telling is still to come (in a batch, or
    /// before the flush), or it is to run again. For a caller about to read
    /// what its owner makes from what it follows (a layout asked for now,
    /// before the frame its owner waits for).
    pub fn told_due_in(&self, scope: ScopeId) -> bool {
        let i = self.inner.borrow();
        i.scopes.get(scope).is_some_and(|s| {
            s.nodes.iter().any(|n| {
                i.nodes.get(*n).is_some_and(|node| match &node.kind {
                    Kind::Told { due, .. } => {
                        due.is_some() || matches!(node.state, NodeState::Dirty | NodeState::Check)
                    }
                    _ => false,
                })
            })
        })
    }

    /// Runs the effect `n`, one that is told of a change
    /// ([`Graph::effect_told`]), again now, in place of a telling still to
    /// come: it reads what it follows as that is, and hears of each change
    /// from here on. For an owner about to use the values ahead of the time
    /// it is told to.
    pub fn retell(&self, n: NodeId) {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if let Some(Kind::Told { due, .. }) = i.nodes.get_mut(n).map(|node| &mut node.kind)
                && let Some(at) = due.take()
            {
                i.told.forget(at);
            }
        }
        self.run_effect_now(n);
    }

    /// Brings the effect `n` up to date before the flush reaches it. In a
    /// [`Graph::watch_ahead`] handler the bindings its change reached read
    /// as they were only to the handler: the effect reads them as they are
    /// now, as it would when the flush ran it.
    fn run_early(&self, n: NodeId) {
        let ahead = self.inner.borrow_mut().ahead.take();
        let _ahead = ahead.map(|a| AheadGuard(self, Some(a)));
        self.update(n);
    }

    /// Subscribes to changes of one property, like `onXChanged` or a Rust
    /// subscriber. Unlike [`Graph::effect`] it does not run on creation, and
    /// reads inside `handler` are not tracked. Returns the effect node;
    /// dispose it to unsubscribe.
    pub fn watch(
        &self,
        scope: ScopeId,
        target: NodeId,
        mut handler: impl FnMut(&Graph<V>, &V) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        // What depends on the handler is only the call: there is a copy of
        // this per handler, so the rest is not in it.
        self.watch_with(
            scope,
            target,
            Box::new(move |g: &Graph<V>| g.watched(target, &mut handler)),
            false,
        )
    }

    /// [`Graph::watch`] for a handler that runs once what the change set
    /// off at its height and below has run, in the flush it comes in: as a
    /// handler connected to a QML change signal after the object was made
    /// (`Connections`, `connect()`) runs in Qt after the bindings that read
    /// the property and their own handlers.
    pub fn watch_behind(
        &self,
        scope: ScopeId,
        target: NodeId,
        mut handler: impl FnMut(&Graph<V>, &V) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        self.watch_with(
            scope,
            target,
            Box::new(move |g: &Graph<V>| g.watched(target, &mut handler)),
            true,
        )
    }

    #[inline(never)]
    fn watched(&self, target: NodeId, handler: &mut dyn FnMut(&Graph<V>, &V)) {
        if let Some(v) = self.try_get(target) {
            let _hold = self.hold_for_handler(target, false);
            self.untrack(|| handler(self, &v));
        }
    }

    /// A handler of a bound property's change runs inside the binding's
    /// update, as Qt's change signal is sent from the binding's write: what
    /// the handler changes that comes back to the binding is the binding's
    /// change coming back, a binding loop, and the binding keeps its value.
    /// The loop so ends at the binding, also when it goes through values
    /// the handler works out itself (a picture loaded at the size the
    /// binding asks for, and the size that follows from it). What a type
    /// only makes its property follow ([`Graph::mark_following`]) is no
    /// such binding.
    ///
    /// So are the bindings the change came through on its way to the
    /// property ([`Inner::on_the_way_to`]): each is in its update while the
    /// next takes its value. The loop ends at the one the handler's change
    /// comes back to first, and the rest agree with what that one keeps.
    ///
    /// The handler runs on a flush level of its own, so a flush nested in
    /// it runs only what the handler's writes queued. What waited from
    /// before, as another handler of the change that made the binding
    /// update, runs after the handler ends, as Qt sends a signal to its
    /// handlers one after another: the binding is then no longer held, and
    /// what that one changes the binding follows.
    fn hold_for_handler(&self, target: NodeId, under_way: bool) -> Option<HandlerHold<'_, V>> {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        let mut held = i.on_the_way_to(target, under_way);
        held.retain(|n| {
            let node = &mut i.nodes[*n];
            if node.flags.has(Flags::SETTLING) {
                return false;
            }
            node.flags.set(Flags::SETTLING, true);
            node.flags.set(Flags::CAME_BACK, false);
            node.flags.set(Flags::MISSED, false);
            true
        });
        drop(g);
        (!held.is_empty()).then(|| HandlerHold(self, held, Some(self.handler_level())))
    }

    /// Runs `f` as part of the change `target`'s binding is making, as a
    /// handler of that change runs ([`Graph::hold_for_handler`]): what `f`
    /// writes that comes back to the binding is a binding loop, and the
    /// binding keeps its value. The batches open now are lifted meanwhile,
    /// so what `f`'s writes reach runs inside it, as a handler's does. For
    /// a type that takes a binding's value on its way in and tells of it
    /// itself, as a Behavior does with its `targetValue`. When `target` is
    /// not bound, or its change is held already, `f` simply runs.
    pub fn as_change_of<R>(&self, target: NodeId, f: impl FnOnce() -> R) -> R {
        let Some(hold) = self.hold_for_handler(target, true) else {
            return f();
        };
        let lift = hold.2.as_ref().map(|own| self.lift_batches(own));
        let r = f();
        // The hold ends with nothing batched, as a handler's does; then
        // the batches are back.
        drop(hold);
        drop(lift);
        r
    }

    /// Ends the hold [`Graph::hold_for_handler`] took on `n`, one of those
    /// it holds.
    fn end_handler_hold(&self, n: NodeId) {
        let (sources, cycle): (SmallVec<[NodeId; 4]>, Vec<NodeId>) = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let Some(node) = i.nodes.get_mut(n) else {
                return;
            };
            if !node.flags.take(Flags::MISSED) || crate::panicking() {
                (SmallVec::new(), Vec::new())
            } else {
                let sources = node.sources.iter().map(|e| e.node).collect();
                (sources, i.find_cycle(n))
            }
        };
        if sources.is_empty() {
            let mut i = self.inner.borrow_mut();
            if let Some(node) = i.nodes.get_mut(n) {
                node.flags.set(Flags::SETTLING, false);
                node.flags.set(Flags::CAME_BACK, false);
            }
            return;
        }
        // What the handler changed upstream is worked out now, while the
        // binding still holds, as Qt works it out inside the handler: a
        // change of it that reaches the binding is the loop.
        self.settle_members(n, sources, cycle);
    }

    /// [`Graph::watch`] for a handler that is to run before what depends
    /// on `target` is brought up to date, as a QML object's own
    /// `onXChanged` runs in Qt before the bindings that read `x`: while
    /// it runs, a binding the same change reached reads as it was, also
    /// in the handlers ahead of the bindings further down. Those read are
    /// brought up to date at the end of the flush. A binding a write of
    /// the handler's own reaches first is read as it is now.
    pub fn watch_ahead(
        &self,
        scope: ScopeId,
        target: NodeId,
        mut handler: impl FnMut(&Graph<V>, &V) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        self.watch_with(
            scope,
            target,
            Box::new(move |g: &Graph<V>| g.watched_ahead(target, &mut handler)),
            false,
        )
    }

    /// [`Graph::watch_ahead`] of a property that is still being set up: a
    /// binding on it that has yet to run is not run here, and `handler` is
    /// told of the value it gives, if that is another than the property
    /// has now. `watch_ahead` runs it at once, and so tells nobody of its
    /// first value.
    ///
    /// With no batch open the binding, and `handler` after it, run before
    /// this returns.
    pub fn watch_ahead_unrun(
        &self,
        scope: ScopeId,
        target: NodeId,
        mut handler: impl FnMut(&Graph<V>, &V) + 'static,
    ) -> Result<NodeId, ReactiveError> {
        let f: EffectFn<V> = Box::new(move |g: &Graph<V>| g.watched_ahead(target, &mut handler));
        if !self.binding_due(target) {
            return self.watch_with(scope, target, f, false);
        }
        let n = {
            let mut g = self.inner.borrow_mut();
            let n = g.link_watch(scope, target, f, false, NodeState::Check)?;
            let i = &mut *g;
            // What the binding waits to run for is the change `handler` is
            // told of: what else that change reached reads as it was.
            i.nodes[n].marked_by = i.nodes[target].marked_by;
            i.waiting_again(n);
            enqueue(&mut i.queues, n, &mut i.nodes[n]);
            n
        };
        self.flush_if_idle();
        Ok(n)
    }

    #[inline(never)]
    fn watched_ahead(&self, target: NodeId, handler: &mut dyn FnMut(&Graph<V>, &V)) {
        let Some(v) = self.try_get(target) else {
            return;
        };
        let outer = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            // The running node is this watch: what marked it is the change.
            let change = i.eval_stack.last().and_then(|w| i.nodes.get(*w));
            let change = change.map(|w| w.marked_by);
            core::mem::replace(&mut i.ahead, change)
        };
        let _ahead = AheadGuard(self, outer);
        let hold = self.hold_for_handler(target, false);
        // Of a property nothing binds, too: what the handler writes
        // flushes only what it queued, and the bindings and handlers the
        // change it is told of reached run after it ends, as in Qt.
        let _level = hold.is_none().then(|| self.handler_level());
        self.untrack(|| handler(self, &v));
    }

    /// A flush level for a handler to run on: a flush nested in it runs
    /// only what its writes queue, and what waited from before runs after
    /// it ends.
    fn handler_level(&self) -> LevelGuard<'_, V> {
        let mut i = self.inner.borrow_mut();
        i.forget_pull_walks();
        i.queues.push(Queue::new());
        LevelGuard(self, i.waiting_changes.len(), None)
    }

    #[inline(never)]
    fn watch_with(
        &self,
        scope: ScopeId,
        target: NodeId,
        f: EffectFn<V>,
        behind: bool,
    ) -> Result<NodeId, ReactiveError> {
        // The target must be clean before we link to it, or a later change
        // would stop at the already-dirty target and never reach us.
        self.try_get_untracked(target)?;
        let mut g = self.inner.borrow_mut();
        g.link_watch(scope, target, f, behind, NodeState::Clean)
    }

    /// An effect that is told of a change instead of running again. `run`
    /// runs as [`Graph::effect`]'s closure does, and what it read stays the
    /// node's sources; a change of one of them later calls `told`,
    /// untracked and with the graph free, when the change has spread and
    /// before the effects it set off run. A mark that only may change a
    /// value (through a binding) tells too.
    ///
    /// For an owner that reads the values itself when it has use for them,
    /// a scene at its next frame, and does not need a run per change. It
    /// has to read them after each `told`: a binding it does not read is
    /// not brought up to date, and its further changes stop there.
    ///
    /// `run` runs again, tracked, where an effect would and telling cannot
    /// do: in a scope that was frozen when the change came, once it thaws;
    /// when a source is disposed; and when it is marked while running.
    pub fn effect_told(
        &self,
        scope: ScopeId,
        run: impl FnMut(&Graph<V>) + 'static,
        told: impl Fn() + 'static,
    ) -> Result<NodeId, ReactiveError> {
        let n = {
            let mut i = self.inner.borrow_mut();
            let n = i.insert_node(
                scope,
                Kind::Told {
                    run: Some(Box::new(run)),
                    told: Rc::new(told),
                    due: None,
                },
                None,
                NodeState::Dirty,
            )?;
            let Inner { nodes, queues, .. } = &mut *i;
            enqueue(queues, n, &mut nodes[n]);
            n
        };
        self.flush_if_idle();
        Ok(n)
    }

    /// Disposes the nodes of `ids` that are alive, as [`Graph::dispose`]
    /// would one by one from the last to the first, but in one pass: an
    /// edge between two of them is not unlinked, observers that stay are
    /// marked, and marks spread and effects run once. For a few nodes, such
    /// as the effects that show one item; a whole scope goes with
    /// [`Graph::dispose_scope`].
    pub fn dispose_all(&self, ids: &[NodeId]) {
        self.dispose_together(Going::These(ids), ids);
    }

    /// Disposes `ids`, which are what `going` says goes (newest last).
    /// A scope's own nodes mostly observe each other, so most edges need no
    /// unlinking when both ends go.
    fn dispose_together(&self, going: Going<'_>, ids: &[NodeId]) {
        let mut dead = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let stays = |nodes: &Slots<NodeId, Node<V>>, m: NodeId| {
                nodes.get(m).is_some_and(|o| match going {
                    // A node never changes scope, so the scope says which go.
                    Going::Scope(scope) => o.scope != scope,
                    Going::These(these) => !these.contains(&m),
                })
            };
            let mut stack = core::mem::take(&mut i.mark_stack);
            for (k, &n) in ids.iter().enumerate().rev() {
                // Nodes disposed one by one earlier are already gone.
                let Some(node) = i.nodes.get(n) else {
                    continue;
                };
                // Unlinked twice, the second would undo a stranger's slot.
                if matches!(going, Going::These(_)) && ids[k + 1..].contains(&n) {
                    continue;
                }
                // By index, with the node in place: a swap in a list that
                // stays repairs the back-index of a dying node not yet seen.
                for k in 0..node.sources.len() {
                    let e = i.nodes[n].sources[k];
                    if stays(&i.nodes, e.node) {
                        drop_observer_slot(&mut i.nodes, e.node, e.back);
                    }
                }
                for k in 0..i.nodes[n].observers.len() {
                    let e = i.nodes[n].observers[k];
                    if stays(&i.nodes, e.node)
                        && drop_source_slot(&mut i.nodes, e.node, e.back).is_some()
                    {
                        stack.push((e.node, NodeState::Dirty, ALWAYS_STALE));
                    }
                }
            }
            i.mark_stack = stack;
            let has_tags = !i.tags.is_empty();
            let has_kept = !i.kept.is_empty();
            let mut dead = core::mem::take(&mut i.dead_nodes);
            dead.reserve(ids.len());
            for &n in ids.iter().rev() {
                let Some(node) = i.nodes.get_mut(n) else {
                    continue;
                };
                let scope = node.scope;
                let kind = core::mem::replace(&mut node.kind, Kind::Effect(None));
                dead.push((kind, node.value.take()));
                if let Some(last) = i.seldom.forget_base_last(n) {
                    dead.push((Kind::Effect(None), Some(last)));
                }
                // What is left of it runs no user code when dropped.
                i.nodes.delete(n);
                // A scope that is going keeps no count.
                if let Going::These(_) = going
                    && let Some(s) = i.scopes.get_mut(scope)
                {
                    s.dead += 1;
                    if s.dead * 2 > s.nodes.len() {
                        let nodes = &i.nodes;
                        s.nodes.retain(|id| nodes.contains_key(*id));
                        s.dead = 0;
                    }
                }
            }
            // Once for all of them: one at a time would move what is
            // after each in turn.
            if has_tags {
                let nodes = &i.nodes;
                i.tags.retain(|n| nodes.contains_key(n));
            }
            if has_kept {
                let nodes = &i.nodes;
                i.kept.retain(|n| nodes.contains_key(n));
            }
            i.propagate_marks();
            dead
        };
        // User closures may own graph handles; drop them unborrowed.
        dead.clear();
        {
            let mut i = self.inner.borrow_mut();
            if dead.capacity() <= 256 && dead.capacity() > i.dead_nodes.capacity() {
                i.dead_nodes = dead;
            }
        }
        self.flush_if_idle();
    }

    /// Disposes one node. Its observers are marked dirty: their next run
    /// reads a dead node (`try_get` returns `None`) and drops the edge.
    pub fn dispose(&self, n: NodeId) -> Result<(), ReactiveError> {
        let node = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let node = i.nodes.remove(n).ok_or(ReactiveError::DeadNode(n))?;
            if !i.tags.is_empty() {
                i.tags.remove(n);
            }
            if !i.kept.is_empty() {
                i.kept.remove(n);
            }
            let last = i.seldom.forget_base_last(n);
            for e in &node.sources {
                drop_observer_slot(&mut i.nodes, e.node, e.back);
            }
            let mut stack = core::mem::take(&mut i.mark_stack);
            for e in &node.observers {
                if drop_source_slot(&mut i.nodes, e.node, e.back).is_some() {
                    stack.push((e.node, NodeState::Dirty, ALWAYS_STALE));
                }
            }
            i.mark_stack = stack;
            i.propagate_marks();
            if let Some(s) = i.scopes.get_mut(node.scope) {
                s.dead += 1;
                if s.dead * 2 > s.nodes.len() {
                    let nodes = &i.nodes;
                    s.nodes.retain(|id| nodes.contains_key(*id));
                    s.dead = 0;
                }
            }
            (node, last)
        };
        // User closures may own graph handles; drop them unborrowed.
        drop(node);
        self.flush_if_idle();
        Ok(())
    }

    // --------------------------------------------------------------- reads

    /// Reads a property, evaluating it if needed and recording the
    /// dependency when called from a binding or effect.
    ///
    /// # Panics
    ///
    /// If `n` is disposed or is an effect. Use [`Graph::try_get`] where the
    /// node may be gone.
    pub fn get(&self, n: NodeId) -> V {
        match self.try_get(n) {
            Some(v) => v,
            None => panic!("ljos_reactive: read of disposed or non-property node {n:?}"),
        }
    }

    /// Like [`Graph::get`], but `None` for a dead node or an effect.
    pub fn try_get(&self, n: NodeId) -> Option<V> {
        // The node is looked up once: a clean read is most of what a page
        // does, and each lookup is a page, a slot and a version compared.
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let node = i.nodes.get_mut(n)?;
            node.value.as_ref()?;
            if node.state == NodeState::Clean {
                record_read_of(n, node, &mut i.frames, &mut i.hidden, &mut i.stats);
                return node.value.clone();
            }
        }
        self.read_slow(n)
    }

    /// [`Graph::try_get`] of what `f` makes of the value, which is looked
    /// at where it is held rather than cloned out: a scene reads two
    /// numbers of every item that moved, every frame.
    pub fn try_get_with<R>(&self, n: NodeId, f: impl FnOnce(&V) -> R) -> Option<R> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let node = i.nodes.get_mut(n)?;
            node.value.as_ref()?;
            if node.state == NodeState::Clean {
                record_read_of(n, node, &mut i.frames, &mut i.hidden, &mut i.stats);
                return node.value.as_ref().map(f);
            }
        }
        self.read_slow(n).as_ref().map(f)
    }

    /// Reads without recording a dependency (still evaluates if dirty).
    pub fn get_untracked(&self, n: NodeId) -> V {
        self.untrack(|| self.get(n))
    }

    /// The value the property holds right now: nothing is evaluated and no
    /// dependency is recorded, so a dirty binding gives its last result
    /// (or the value it was installed over). `None` for a dead node or an
    /// effect.
    pub fn peek(&self, n: NodeId) -> Option<V> {
        self.inner.borrow().nodes.get(n)?.value.clone()
    }

    /// What [`Graph::try_get`] gives without recording a read, at the cost
    /// of a [`Graph::peek`] when the node is up to date: after a write it
    /// nearly always is.
    pub fn settled(&self, n: NodeId) -> Option<V> {
        {
            let i = self.inner.borrow();
            let node = i.nodes.get(n)?;
            if node.state == NodeState::Clean {
                return node.value.clone();
            }
        }
        self.untrack(|| self.try_get(n))
    }

    fn try_get_untracked(&self, n: NodeId) -> Result<V, ReactiveError> {
        {
            let i = self.inner.borrow();
            let node = i.nodes.get(n).ok_or(ReactiveError::DeadNode(n))?;
            if node.value.is_none() {
                return Err(ReactiveError::NotAProperty(n));
            }
        }
        self.untrack(|| self.try_get(n))
            .ok_or(ReactiveError::DeadNode(n))
    }

    #[cold]
    fn read_slow(&self, n: NodeId) -> Option<V> {
        if let Some(v) = self.read_as_it_was(n) {
            return Some(v);
        }
        // Update before recording the read: marks that `n` sends to the
        // reader while it catches up are not news to the reader.
        self.update(n);
        let v = {
            let mut i = self.inner.borrow_mut();
            i.nodes.contains_key(n).then(|| i.record_read(n));
            i.nodes.get(n)?.value.clone()
        };
        self.dispatch_diagnostics();
        v
    }

    /// In a [`Graph::watch_ahead`] handler, a binding the change it is
    /// told of, or one still waiting to be told, reached gives the value it
    /// had, and is brought up to date at the end of the flush.
    fn read_as_it_was(&self, n: NodeId) -> Option<V> {
        let mut g = self.inner.borrow_mut();
        let change = g.ahead?;
        let node = g.nodes.get(n)?;
        let bound = matches!(&node.kind, Kind::Property(p) if p.is_bound());
        let as_it_was = node.marked_by == change || waits_on(&g.waiting_changes, node.marked_by);
        if !bound || !as_it_was || node.state == NodeState::Computing {
            return None;
        }
        g.read_ahead.push(n);
        g.record_read(n);
        g.nodes[n].value.clone()
    }

    /// Runs `f` without recording reads as dependencies of the running
    /// binding or effect.
    pub fn untrack<R>(&self, f: impl FnOnce() -> R) -> R {
        // Called from a thousand places: what does not depend on `f` is a
        // call each way, not a copy in every caller.
        self.enter_untracked();
        let _guard = UntrackGuard(self);
        f()
    }

    #[inline(never)]
    fn enter_untracked(&self) {
        self.inner.borrow_mut().frames.push(Frame {
            node: None,
            stamp: 0,
            reads: Vec::new(),
            cut_short: false,
        });
    }

    #[inline(never)]
    fn leave_untracked(&self) {
        // An untracked frame reads nothing and so hides nothing.
        self.inner.borrow_mut().frames.pop();
    }

    /// Whether a read right now would be recorded as a dependency: true
    /// while a binding or effect evaluates, false at top level and inside
    /// [`Graph::untrack`]. Callers use it to skip work (creating a node for
    /// a property that nothing listens to) when no one is observing.
    pub fn is_tracking(&self) -> bool {
        self.inner
            .borrow()
            .frames
            .last()
            .is_some_and(|f| f.node.is_some())
    }

    /// Takes back the running binding's reads of its own value so far, as if
    /// it had not made them: true where it had. A binding made of parts (a
    /// value type's members, each bound alone in Qt) asks after each part,
    /// and gives a read back with [`Graph::self_read`] only where that
    /// part's own result changed what it read. A self-read leaves no edge;
    /// it is what makes a change of the binding's result its change coming
    /// back, a loop.
    pub fn take_self_read(&self) -> bool {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        let Some(n) = i.frames.last().and_then(|f| f.node) else {
            return false;
        };
        i.nodes
            .get_mut(n)
            .is_some_and(|node| node.flags.take(Flags::SELF_READ))
    }

    /// Records that the running binding read its own value
    /// ([`Graph::take_self_read`]).
    pub fn self_read(&self) {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        if let Some(n) = i.frames.last().and_then(|f| f.node)
            && let Some(node) = i.nodes.get_mut(n)
        {
            node.flags.set(Flags::SELF_READ, true);
        }
    }

    /// Says that the run going on now (the innermost binding or effect, past
    /// any [`Graph::untrack`]) was stopped by a fault that may not come
    /// again, such as a full heap or an interrupt, before it read all it
    /// would have. It keeps the sources of its last run as well as what it
    /// read this time: the reads it never got to would otherwise wake it no
    /// more, and its value would stay stale after the fault has passed.
    /// What its last whole run and the cut-short runs since read without
    /// a node ([`Graph::reader`]) stays [current](Graph::is_current) the
    /// same way. A run that finishes as it should drops them again.
    ///
    /// A run cut short with no whole run before it, a binding's first,
    /// has no sources but what it read: what it never got to cannot wake
    /// it. Running it again once the fault has passed is for whoever was
    /// told of the fault.
    pub fn cut_short(&self) {
        let mut i = self.inner.borrow_mut();
        if let Some(f) = i.frames.iter_mut().rev().find(|f| f.node.is_some()) {
            f.cut_short = true;
        }
    }

    /// The run that a read right now belongs to: `None` where
    /// [`Graph::is_tracking`] is false. For a caller that keeps what was
    /// read without a node, and makes the node only when it changes.
    pub fn reader(&self) -> Option<Reader> {
        let i = self.inner.borrow();
        let f = i.frames.last()?;
        Some(Reader {
            node: f.node?,
            run: f.stamp,
        })
    }

    /// How many sources the running binding or effect has read so far:
    /// `None` where [`Graph::is_tracking`] is false.
    pub fn reads_len(&self) -> Option<usize> {
        let i = self.inner.borrow();
        let f = i.frames.last()?;
        f.node?;
        Some(f.reads.len())
    }

    /// Takes back the sources the running binding or effect read after its
    /// first `at`, as if it had not read them: a read of one again records
    /// it. For a caller that runs the same code two ways in one run and
    /// keeps the reads of one of them. They go to `out`, which the caller
    /// may keep between runs.
    pub fn take_reads_since(&self, at: usize, out: &mut impl Extend<NodeId>) {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        let Some(f) = i.frames.last_mut() else {
            return;
        };
        if f.node.is_none() || at >= f.reads.len() {
            return;
        }
        let stamp = f.stamp;
        // Out and back in, not copied: the frames are looked at meanwhile.
        let mut reads = core::mem::take(&mut f.reads);
        let (kept, taken) = reads.split_at(at);
        for &n in taken {
            if let Some(node) = i.nodes.get_mut(n)
                && node.read_stamp == stamp
                // Still held through a read it keeps. That takes an outer
                // run adopted as reading the node while this one held it,
                // which hid this one: only then is the scan made.
                && !(i.hidden.iter().any(|h| h.node == n && h.stamp == stamp) && kept.contains(&n))
            {
                // The run this one hid is named again, as when this one
                // ends. Else no run: stamp 0, and the next read records it
                // again. A stamp an adopted reader took stays its.
                node.read_stamp = 0;
                if let Some(k) = i.hidden.iter().rposition(|h| {
                    h.node == n && h.by == stamp && running(&i.frames, h.stamp).is_some()
                }) {
                    node.read_stamp = i.hidden.remove(k).stamp;
                }
            }
            out.extend([n]);
        }
        // Hidden no more: this run no longer holds what it gave back.
        if !i.hidden.is_empty() {
            i.hidden
                .retain(|h| h.stamp != stamp || !taken.contains(&h.node) || kept.contains(&h.node));
        }
        reads.truncate(at);
        if let Some(f) = i.frames.last_mut() {
            f.reads = reads;
        }
    }

    /// The sources the running binding or effect read after its first
    /// `at`, to `out`.
    pub fn reads_since(&self, at: usize, out: &mut impl Extend<NodeId>) {
        let i = self.inner.borrow();
        if let Some(reads) = i
            .frames
            .last()
            .filter(|f| f.node.is_some())
            .and_then(|f| f.reads.get(at..))
        {
            out.extend(reads.iter().copied());
        }
    }

    /// Whether what `r` read still counts: the run is in progress, or it
    /// is the reader's last one and its reads are the reader's sources.
    pub fn is_current(&self, r: Reader) -> bool {
        self.inner.borrow().is_current(r)
    }

    /// Makes `n` a source of the readers that read what it stands for, as
    /// if they had read `n`: a run in progress gets it among its reads, a
    /// finished one as a source, and the next change of `n` reaches them.
    /// Readers that are not [current](Graph::is_current) are passed over.
    /// For a node made after the reads, for a value that had none.
    pub fn adopt_readers(&self, n: NodeId, readers: impl IntoIterator<Item = Reader>) {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        if !i.nodes.contains_key(n) {
            return;
        }
        for r in readers {
            if r.node == n {
                continue;
            }
            if let Some(at) = i.frames.iter().rposition(|f| f.node == Some(r.node))
                && i.frames[at].stamp == r.run
            {
                let node = &mut i.nodes[n];
                // Not a run that holds `n` already, named or hidden.
                if node.read_stamp != r.run
                    && !i.hidden.iter().any(|h| h.node == n && h.stamp == r.run)
                {
                    hide(&mut i.hidden, &i.frames, n, node.read_stamp, r.run);
                    node.read_stamp = r.run;
                    i.frames[at].reads.push(n);
                }
                continue;
            }
            let Some(reader) = i.nodes.get(r.node) else {
                continue;
            };
            if !finished(&i.kept, r.node, reader, r.run)
                || i.nodes[n].observers.iter().any(|e| e.node == r.node)
            {
                continue;
            }
            let back = reader.sources.len() as u32;
            let slot = i.nodes[n].observers.len() as u32;
            let height = i.nodes[n].height + 1;
            let reader = &mut i.nodes[r.node];
            reader.height = reader.height.max(height);
            reader.sources.push(Edge {
                node: n,
                back: slot,
            });
            room::push_small(&mut i.nodes[n].observers, Edge { node: r.node, back });
            i.edge_added();
        }
    }

    /// What [`Graph::dispose`] does to the observers of a node, for reads
    /// that never had one: each reader whose last finished run made the
    /// read is marked dirty, and finds what it read gone when it runs.
    pub fn readers_lost(&self, readers: impl IntoIterator<Item = Reader>) {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let mut stack = core::mem::take(&mut i.mark_stack);
            for r in readers {
                if i.nodes
                    .get(r.node)
                    .is_some_and(|n| finished(&i.kept, r.node, n, r.run))
                {
                    stack.push((r.node, NodeState::Dirty, ALWAYS_STALE));
                }
            }
            if stack.is_empty() {
                i.mark_stack = stack;
                return;
            }
            i.mark_stack = stack;
            i.propagate_marks();
        }
        self.flush_if_idle();
    }

    // -------------------------------------------------------------- writes

    /// An imperative write (`x = v` from JS): breaks the binding on the top
    /// layer, sets provenance to [`Provenance::Assigned`], notifies if the
    /// value changed and flushes effects before returning (unless batched).
    ///
    /// # Panics
    ///
    /// If `n` is disposed or an effect. See [`Graph::write`].
    pub fn set(&self, n: NodeId, v: V) {
        if let Err(e) = self.write(n, v, WriteKind::Imperative) {
            panic!("ljos_reactive: {e}");
        }
    }

    /// Writes with explicit binding semantics; see [`WriteKind`].
    pub fn write(&self, n: NodeId, v: V, how: WriteKind) -> Result<(), ReactiveError> {
        // A host write leaves the binding in place, and only a change of
        // what the binding reads may take the value back. A binding that
        // is due (never run, or not run since such a change) would run on
        // the next read and take it back at once; one that never ran has
        // no sources yet, so marking it clean instead would leave it deaf
        // to every later change. Qt's bindings run when they are made and
        // when what they read changes, so there the write comes last: the
        // binding catches up first, with the run the next read would have
        // made anyway. A binding nobody writes over still runs only when read.
        if how == WriteKind::Host && self.binding_due(n) {
            self.update(n);
            // What that run found is told now, as a read's run tells it;
            // the write itself may flush nothing.
            self.dispatch_diagnostics();
        }
        let dropped;
        let mut last = None;
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if !i.nodes.contains_key(n) {
                return Err(ReactiveError::DeadNode(n));
            }
            if !matches!(i.nodes[n].kind, Kind::Property(_)) {
                return Err(ReactiveError::NotAProperty(n));
            }
            i.writer_becomes_eager(n);
            let was = provenance_in(i, n);
            let eq = i.options.equals;
            let node = &mut i.nodes[n];
            let shown = node.value.as_ref();
            let Kind::Property(p) = &mut node.kind else {
                unreachable!()
            };
            match how {
                WriteKind::Imperative => {
                    let (at, covered) = (p.written_at(), p.is_covered());
                    if let Some(idx) = at {
                        p.overrides[idx].written_over(shown, &v, eq);
                    }
                    let layer = p.layer_mut(at);
                    layer.provenance = Provenance::Assigned;
                    if covered {
                        // The item's own value, kept for when the cover
                        // comes off: what reads the property sees no change.
                        dropped = core::mem::replace(&mut layer.content, Content::Value(Some(v)));
                    } else {
                        dropped = core::mem::replace(&mut layer.content, Content::Value(None));
                        p.animated = false;
                        i.make_plain(n);
                        i.set_value(n, v);
                    }
                }
                WriteKind::Initial => {
                    p.animated = false;
                    if p.overrides.is_empty() {
                        dropped = core::mem::replace(&mut p.base.content, Content::Value(None));
                        p.base.provenance = Provenance::Assigned;
                        i.make_plain(n);
                        i.set_value(n, v);
                    } else {
                        dropped = core::mem::replace(&mut p.base.content, Content::Value(Some(v)));
                        p.base.provenance = Provenance::Assigned;
                        p.base.from = BoundBy::Author;
                    }
                }
                WriteKind::Animation | WriteKind::Host => {
                    dropped = Content::Value(None);
                    p.overrides.stepped_over(shown, &v, eq);
                    p.animated = true;
                    p.host = how == WriteKind::Host;
                    i.set_value(n, v);
                }
                WriteKind::Layout if p.is_bound() => {
                    // The binding and its edges stay; a run that was
                    // already due still comes and wins.
                    dropped = Content::Value(None);
                    i.set_value(n, v);
                }
                WriteKind::Layout => {
                    p.overrides.stepped_over(shown, &v, eq);
                    let top = p.top_mut();
                    dropped = core::mem::replace(&mut top.content, Content::Value(None));
                    top.provenance = Provenance::Assigned;
                    p.animated = false;
                    i.make_plain(n);
                    i.set_value(n, v);
                }
                WriteKind::Override(id) => {
                    let idx = p
                        .overrides
                        .position(id)
                        .ok_or(ReactiveError::UnknownOverride(n, id))?;
                    let is_top = idx + 1 == p.overrides.len();
                    let over = &mut p.overrides[idx];
                    if over.giver == Giver::Other {
                        over.giver = Giver::Owner;
                        last = over.last.take();
                    }
                    let layer = &mut over.layer;
                    layer.provenance = Provenance::Assigned;
                    if is_top {
                        dropped = core::mem::replace(&mut layer.content, Content::Value(None));
                        p.animated = false;
                        i.make_plain(n);
                        i.set_value(n, v);
                    } else {
                        dropped = core::mem::replace(&mut layer.content, Content::Value(Some(v)));
                    }
                }
            }
            i.tell_if_set(n, was);
        }
        drop(dropped);
        drop(last);
        self.flush_if_idle();
        Ok(())
    }

    /// [`Graph::write`] of an animation's step inside an open batch, then
    /// [`Graph::settled`], in one look at the node: an animation writes
    /// each of its properties every frame and reads back what it holds.
    /// `held` is given what the property holds after the write, where it
    /// holds it when it is up to date (nearly always), so it is not cloned
    /// out; it must not use the graph. Outside a batch it is the two calls.
    pub fn write_animated(
        &self,
        n: NodeId,
        v: V,
        held: impl FnOnce(&V),
    ) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if i.batch_depth == 0 {
                drop(g);
                self.write(n, v, WriteKind::Animation)?;
                if let Some(v) = self.settled(n) {
                    held(&v);
                }
                return Ok(());
            }
            // `write`, with the node looked up once rather than at each
            // step of it.
            let eq = i.options.equals;
            // As `write` has it: a property made animated is not news to
            // what asked how it was given (`tell_if_set`).
            let was = provenance_in(i, n);
            let Some(node) = i.nodes.get_mut(n) else {
                return Err(ReactiveError::DeadNode(n));
            };
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            p.overrides.stepped_over(node.value.as_ref(), &v, eq);
            p.animated = true;
            p.host = false;
            let changed = !node.value.as_ref().is_some_and(|old| eq(old, &v));
            if changed {
                if let Some(j) = i.seldom.journal_mut() {
                    j.keep(n, node.value.clone(), &v);
                }
                node.value = Some(v);
            }
            // Animated now: what asked how it was given is told when it
            // was given otherwise (`tell_if_set`).
            let tell = node.flags.has(Flags::ASKED_IF_SET)
                && giver(was) != giver(Some(Provenance::Animated));
            i.writer_becomes_eager(n);
            if changed {
                i.stats.propagations += 1;
                i.mark_observers(n, NodeState::Dirty);
            }
            if tell {
                i.mark_observers(n, NodeState::Dirty);
            }
            let node = &i.nodes[n];
            if node.state == NodeState::Clean {
                if let Some(v) = &node.value {
                    held(v);
                }
                return Ok(());
            }
        }
        if let Some(v) = self.settled(n) {
            held(&v);
        }
        Ok(())
    }

    /// Takes a property back to a value nothing gave it (`x = undefined` on
    /// a property with a reset): as an imperative write, the binding on the
    /// top layer goes and observers are told if the value changed, but the
    /// provenance is [`Provenance::Default`] again, so what follows the
    /// property only while it is unset ([`Graph::provenance_tracked`])
    /// follows it again.
    pub fn reset(&self, n: NodeId, v: V) -> Result<(), ReactiveError> {
        let dropped = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if !i.nodes.contains_key(n) {
                return Err(ReactiveError::DeadNode(n));
            }
            let was = provenance_in(i, n);
            let eq = i.options.equals;
            let node = &mut i.nodes[n];
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            if let Some(top) = p.overrides.last_mut() {
                top.written_over(node.value.as_ref(), &v, eq);
            }
            let top = p.top_mut();
            let dropped = core::mem::replace(&mut top.content, Content::Value(None));
            top.provenance = Provenance::Default;
            p.animated = false;
            i.make_plain(n);
            i.set_value(n, v);
            i.tell_if_set(n, was);
            dropped
        };
        // Outside the borrow: dropping a binding may run the embedder's code.
        drop(dropped);
        self.flush_if_idle();
        Ok(())
    }

    /// [`Graph::reset`] of the property's own base layer, whatever override
    /// is over it: `v` shows once that is gone.
    pub fn reset_base(&self, n: NodeId, v: V) -> Result<(), ReactiveError> {
        let dropped = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let was = provenance_in(i, n);
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            if p.overrides.is_empty() {
                None
            } else {
                p.base.provenance = Provenance::Default;
                p.base.from = BoundBy::Author;
                let kept = Content::Value(Some(v.clone()));
                let old = core::mem::replace(&mut p.base.content, kept);
                // A cover shows its value, not its provenance.
                i.tell_if_set(n, was);
                Some(old)
            }
        };
        match dropped {
            // Outside the borrow: dropping a binding may run the embedder's
            // code.
            Some(old) => drop(old),
            None => self.reset(n, v)?,
        }
        Ok(())
    }

    /// Changes the value of a plain property where it sits, and notifies as
    /// a write does. What it is for: a value that is costly to copy (a long
    /// list) and changes a little (one more item); [`Graph::write`] needs
    /// the whole new value, and making it costs a copy each time.
    ///
    /// `f` must change the value (observers are told it changed without a
    /// comparison) and must not use the graph. It runs only when the
    /// property holds a plain value with nothing over it: no binding, no
    /// override, not animated. Otherwise this returns `false` and the
    /// caller writes the usual way.
    pub fn modify(&self, n: NodeId, f: impl FnOnce(&mut V)) -> Result<bool, ReactiveError> {
        self.modify_impl(n, f, true)
    }

    /// Changes a plain property where it sits without notifying observers,
    /// under the same conditions as [`Graph::modify`].
    pub fn modify_quietly(&self, n: NodeId, f: impl FnOnce(&mut V)) -> Result<bool, ReactiveError> {
        self.modify_impl(n, f, false)
    }

    fn modify_impl(
        &self,
        n: NodeId,
        f: impl FnOnce(&mut V),
        notify: bool,
    ) -> Result<bool, ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let plain = p.overrides.is_empty()
                && !p.animated
                && matches!(p.base.content, Content::Value(None))
                && node.state == NodeState::Clean
                && !node.flags.has(Flags::HELD);
            let Some(v) = node.value.as_mut().filter(|_| plain) else {
                return Ok(false);
            };
            // Journaled, the value before is kept too: a copy, which is
            // what the change in place saves everyone else.
            let old = i.seldom.journal().is_some().then(|| v.clone());
            f(v);
            if let Some(j) = i.seldom.journal_mut() {
                j.keep(n, old, v);
            }
            i.writer_becomes_eager(n);
            if let Kind::Property(p) = &mut i.nodes[n].kind {
                p.base.provenance = Provenance::Assigned;
            }
            if notify {
                i.stats.propagations += 1;
                i.mark_observers(n, NodeState::Dirty);
            }
        }
        if notify {
            self.flush_if_idle();
        }
        Ok(true)
    }

    /// Changes what a plain property reads as and tells nobody. A later read
    /// finds the new value; what read the old one is not run again for it.
    ///
    /// What it is for: a value that stops being there rather than changes
    /// (a role of a model row that was removed). Qt has no change signal
    /// for that either, and a binding that read the value keeps its result.
    ///
    /// Only for a property that holds a plain value with nothing over it,
    /// as in [`Graph::modify`]; otherwise this returns `false`, nothing is
    /// changed, and the caller writes the usual way.
    pub fn replace_quietly(&self, n: NodeId, v: V) -> Result<bool, ReactiveError> {
        self.swap_value(n, v, |p| {
            !p.animated && matches!(p.base.content, Content::Value(None))
        })
    }

    /// [`Graph::replace_quietly`] for a property the host writes over a
    /// binding ([`WriteKind::Host`]): the binding stays, and takes the value
    /// back when what it reads changes. The host tells later, with a write
    /// of the same value and [`Graph::notify`].
    ///
    /// What it is for: state that others hear about before the property
    /// itself says that it changed, and read there already as it is now.
    pub fn show_quietly(&self, n: NodeId, v: V) -> Result<bool, ReactiveError> {
        self.swap_value(n, v, |p| !p.animated || p.host)
    }

    /// Gives `n` the value `v` and marks nothing, where it has a value that
    /// is up to date, nothing covers it and `may` says so.
    fn swap_value(
        &self,
        n: NodeId,
        v: V,
        may: impl FnOnce(&Prop<V>) -> bool,
    ) -> Result<bool, ReactiveError> {
        let old = {
            let mut g = self.inner.borrow_mut();
            let node = g.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let plain = p.overrides.is_empty()
                && node.state == NodeState::Clean
                && !node.flags.has(Flags::HELD)
                && may(p);
            if !plain || node.value.is_none() {
                return Ok(false);
            }
            node.value.replace(v)
        };
        // Outside the borrow: dropping a value may run the embedder's code.
        drop(old);
        Ok(true)
    }

    /// An animation's step to a property nothing observes, given without
    /// marking or running anything: what [`Graph::write_animated`] would
    /// leave behind when no edge leads out of `n`, for a read in the middle
    /// of another node's run. Only for a property with no observer,
    /// binding, override, hold or note handler, that no run still going has
    /// read, while nothing is journaled; otherwise this returns `false`,
    /// nothing is changed, and the caller writes the usual way.
    pub fn give_animated_quietly(&self, n: NodeId, v: V) -> Result<bool, ReactiveError> {
        let old = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            if i.seldom.journal().is_some() {
                return Ok(false);
            }
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            // A run still going that read `n` would keep the old value with
            // no mark to run again (`mark_observers` sends it one).
            let read_by_a_run = read_by_a_run(&i.frames, n, node.read_stamp);
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let quiet = node.observers.is_empty()
                && !read_by_a_run
                && !node.flags.has(Flags::NOTED)
                && p.overrides.is_empty()
                && !p.is_bound()
                && node.state == NodeState::Clean
                && !node.flags.has(Flags::HELD)
                && !node.flags.has(Flags::ASKED_IF_SET);
            if !quiet {
                return Ok(false);
            }
            p.animated = true;
            p.host = false;
            node.value.replace(v)
        };
        // Outside the borrow: dropping a value may run the embedder's code.
        drop(old);
        Ok(true)
    }

    /// Installs a binding (`x = Qt.binding(...)`), replacing what was on the
    /// layer an imperative write would use. A cover stays active; an
    /// uncovered property becomes dirty and its observers re-check.
    pub fn bind(
        &self,
        n: NodeId,
        f: impl FnMut(&Graph<V>) -> V + 'static,
    ) -> Result<(), ReactiveError> {
        self.bind_boxed(n, Box::new(f))
    }

    /// [`Graph::bind`] of a closure in its box already.
    pub fn bind_boxed(&self, n: NodeId, f: BindingFn<V>) -> Result<(), ReactiveError> {
        self.bind_layer(n, f, BoundBy::Author, false)
    }

    /// [`Graph::bind`] of what a type works out for a property of its own
    /// (the `childrenRect` of an item), which Qt's types write when what it
    /// comes from changes. A change that comes to an author's binding
    /// through it is held up at that binding and not at this one
    /// ([`Inner::on_the_way_to`]): a loop ends at what an author wrote.
    pub fn bind_made(
        &self,
        n: NodeId,
        f: impl FnMut(&Graph<V>) -> V + 'static,
    ) -> Result<(), ReactiveError> {
        self.bind_made_boxed(n, Box::new(f))
    }

    /// [`Graph::bind_made`] of a closure in its box already.
    pub fn bind_made_boxed(&self, n: NodeId, f: BindingFn<V>) -> Result<(), ReactiveError> {
        self.bind_layer(n, f, BoundBy::Type, false)
    }

    /// [`Graph::bind`] on the property's own base layer, whatever override
    /// is over it: what a [`WriteKind::Initial`] write is to a value. Under
    /// an override it shows, and first runs, once that is gone.
    pub fn bind_base(&self, n: NodeId, f: BindingFn<V>) -> Result<(), ReactiveError> {
        self.bind_layer(n, f, BoundBy::Author, true)
    }

    /// [`Graph::bind_made`] on the property's own base layer, as
    /// [`Graph::bind_base`] is.
    pub fn bind_base_made(&self, n: NodeId, f: BindingFn<V>) -> Result<(), ReactiveError> {
        self.bind_layer(n, f, BoundBy::Type, true)
    }

    fn bind_layer(
        &self,
        n: NodeId,
        f: BindingFn<V>,
        from: BoundBy,
        base: bool,
    ) -> Result<(), ReactiveError> {
        let dropped = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let was = provenance_in(i, n);
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let (at, covered) = match base {
                true => (None, !p.overrides.is_empty()),
                false => (p.written_at(), p.is_covered()),
            };
            // An animation over an override is not the base's to end.
            if !base || !covered {
                p.animated = false;
            }
            if let Some(idx) = at {
                p.overrides[idx].given_over(node.value.as_ref());
            }
            let layer = p.layer_mut(at);
            layer.provenance = Provenance::Bound;
            layer.from = from;
            let mut old = core::mem::replace(&mut layer.content, Content::Binding(Some(f)));
            // The binding does not run while it is covered: the value here is
            // the last there is of the base until then.
            let last = match &mut old {
                Content::Value(v) if base && covered => v.take(),
                _ => None,
            };
            let kept = last.and_then(|v| i.seldom.keep_base_last(n, v));
            if !covered {
                i.make_bound_dirty(n);
            }
            i.tell_if_set(n, was);
            (old, kept)
        };
        // Outside the borrow: dropping a binding may run the embedder's code.
        drop(dropped);
        self.flush_if_idle();
        Ok(())
    }

    /// Sets a binding that has not run yet aside: until [`Graph::release`]
    /// the property reads as the value the binding was installed over, and
    /// reading it does not run the binding. Does nothing unless `n` is a
    /// dirty binding.
    ///
    /// Qt installs the bindings of some properties after all others of a
    /// component have run; an engine that wants the same results (which
    /// member of a binding loop is reported, and what it is left with)
    /// holds those back with this.
    pub fn hold(&self, n: NodeId) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
        let Kind::Property(p) = &node.kind else {
            return Err(ReactiveError::NotAProperty(n));
        };
        if p.is_bound() && node.state == NodeState::Dirty {
            node.state = NodeState::Clean;
            node.flags.set(Flags::HELD, true);
        }
        Ok(())
    }

    /// Ends [`Graph::hold`]: the binding is dirty again and its observers
    /// re-check, as if it had been installed now. Does nothing if `n` is
    /// not held any more (it ran, or was written or bound since).
    pub fn release(&self, n: NodeId) -> Result<(), ReactiveError> {
        {
            let mut i = self.inner.borrow_mut();
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            if !node.flags.has(Flags::HELD) {
                return Ok(());
            }
            i.make_bound_dirty(n);
        }
        self.flush_if_idle();
        Ok(())
    }

    /// Whether [`Graph::hold`] has set `n` aside.
    pub fn is_held(&self, n: NodeId) -> bool {
        self.inner
            .borrow()
            .nodes
            .get(n)
            .is_some_and(|x| x.flags.has(Flags::HELD))
    }

    /// Forces a change notification (`emit xChanged()`): observers re-run
    /// even if the value is equal. This is also how an external revision
    /// counter (for example a translation revision) invalidates readers.
    pub fn notify(&self, n: NodeId) -> Result<(), ReactiveError> {
        {
            let mut i = self.inner.borrow_mut();
            if !i.nodes.contains_key(n) {
                return Err(ReactiveError::DeadNode(n));
            }
            i.stats.propagations += 1;
            i.mark_observers(n, NodeState::Dirty);
        }
        self.flush_if_idle();
        Ok(())
    }

    /// Whether a [`Graph::batch`] is open: effects wait for its end, so a
    /// batch inside it would change nothing.
    pub fn batching(&self) -> bool {
        self.inner.borrow().batch_depth > 0
    }

    /// Whether the innermost computation running now is a property's
    /// binding, untracked reads inside it included: that property's value
    /// is still to come, and what reads it meanwhile reads it as it was.
    pub fn binding_evaluating(&self) -> bool {
        let i = self.inner.borrow();
        i.eval_stack
            .last()
            .and_then(|n| i.nodes.get(*n))
            .is_some_and(|n| matches!(n.kind, Kind::Property(_)))
    }

    /// Defers the effect flush until `f` returns (Qt's property update
    /// group). Nested batches flush once, at the outermost end. Reads
    /// inside the batch pull current values.
    pub fn batch<R>(&self, f: impl FnOnce() -> R) -> R {
        self.inner.borrow_mut().batch_depth += 1;
        let _guard = BatchGuard(self);
        f()
    }

    /// Re-evaluates the active binding (or effect) in place: it becomes
    /// dirty and observers re-check, but provenance, the override stack and
    /// the installed closure are untouched. Hot reload and the engine use it
    /// where [`Graph::bind`] would reset provenance to bound. A plain value
    /// has nothing to re-run, so this does nothing. Called from inside the
    /// node's own evaluation it schedules one more run afterwards.
    pub fn refresh(&self, n: NodeId) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let all = i.options.eager;
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let reruns = match &node.kind {
                Kind::Property(p) => p.is_bound(),
                Kind::Effect(_) | Kind::Told { .. } => true,
            };
            if !reruns {
                return Ok(());
            }
            if node.state == NodeState::Computing {
                // `finish` re-dirties it.
                node.flags.set(Flags::PENDING, true);
            } else {
                node.state = NodeState::Dirty;
                if node.is_eager(all) {
                    enqueue(&mut i.queues, n, node);
                }
                i.waiting_again(n);
                i.mark_observers(n, NodeState::Check);
            }
        }
        self.flush_if_idle();
        Ok(())
    }

    // ----------------------------------------------------------- overrides

    /// Pushes an override (`Binding {}`, `PropertyChanges`) above the
    /// property's own layers and below any covers. The covered layer is kept
    /// for restore; an override under a cover changes nothing until then.
    pub fn push_override(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
    ) -> Result<OverrideId, ReactiveError> {
        self.push_layer(n, value, Push::OVERRIDE)
    }

    /// [`Graph::push_override`] as Qt writes a `Binding`'s or a state's
    /// value: a value the property only follows ([`Graph::mark_following`])
    /// is, from here on, the value it gives now, as if written. That is
    /// what comes back when the override goes, and what it followed no
    /// longer moves it.
    pub fn push_override_as_write(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
    ) -> Result<OverrideId, ReactiveError> {
        self.push_layer(n, value, Push::WRITE)
    }

    /// [`Graph::push_override_as_write`] for an owner that will let go of
    /// the property with [`Graph::let_go_override`], as a `Binding` does:
    /// what the owner gave is kept once something else is given over it.
    pub fn push_override_to_let_go(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
    ) -> Result<OverrideId, ReactiveError> {
        self.push_layer(n, value, Push::LET_GO)
    }

    /// Pushes an override that covers the property's own value without
    /// taking it over: the property reads what `value` gives, and an
    /// imperative write while the cover is on top goes to the property's own
    /// base, unseen until every cover is removed. Qt's `visible` and `enabled`
    /// under an ancestor that is off keep the item's own value this way.
    pub fn push_cover(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
    ) -> Result<OverrideId, ReactiveError> {
        self.push_layer(n, value, Push::COVER)
    }

    /// Pushes an override that decides the property against every imperative
    /// write: such a write goes where a cover's does, unseen, and is forgotten
    /// when the hold comes off with [`RestoreMode::None`]. Overrides pushed
    /// later still go above it. Qt's anchors keep what they place this way.
    pub fn push_hold(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
    ) -> Result<OverrideId, ReactiveError> {
        self.push_layer(n, value, Push::HOLD)
    }

    /// Whether a hold is what an imperative write of `n` meets now
    /// ([`Graph::push_hold`]).
    pub fn is_held_against_writes(&self, n: NodeId) -> bool {
        matches!(
            self.inner.borrow().nodes.get(n).map(|node| &node.kind),
            Some(Kind::Property(p)) if p.overrides.last().is_some_and(|layer| layer.hold)
        )
    }

    fn push_layer(
        &self,
        n: NodeId,
        value: OverrideValue<V>,
        how: Push,
    ) -> Result<OverrideId, ReactiveError> {
        let Push {
            cover,
            hold,
            write,
            giver,
        } = how;
        // The value a write leaves is the one the following binding gives
        // now, which it may not have worked out yet.
        if write && self.is_following(n) {
            self.try_get_untracked(n)?;
        }
        let (id, dropped) = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let id = OverrideId(i.next_override);
            let was = provenance_in(i, n);
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            i.next_override += 1;
            p.animated = false;
            let covered = !cover && p.overrides.last().is_some_and(|layer| layer.cover);
            let mut followed = None;
            if write && !covered && p.top().from == BoundBy::Following {
                let top = p.top_mut();
                top.from = BoundBy::Author;
                top.provenance = Provenance::Assigned;
                followed = Some(core::mem::replace(&mut top.content, Content::Value(None)));
                i.make_plain(n);
            }
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            if !covered && let Content::Value(saved) = &mut p.top_mut().content {
                *saved = node.value.clone();
            }
            // A binding covered has no value of its own.
            let bound = p.overrides.is_empty() && matches!(p.base.content, Content::Binding(_));
            let last = match write && bound {
                true => node.value.clone(),
                false => None,
            };
            let kept = last.and_then(|v| i.seldom.keep_base_last(n, v));
            match value {
                OverrideValue::Value(v) => {
                    let (content, active) = if covered {
                        (Content::Value(Some(v)), None)
                    } else {
                        (Content::Value(None), Some(v))
                    };
                    p.overrides.push(
                        id,
                        Layer {
                            content,
                            provenance: Provenance::Assigned,
                            cover,
                            hold,
                            giver,
                            from: BoundBy::Author,
                        },
                    );
                    if let Some(v) = active {
                        i.make_plain(n);
                        i.set_value(n, v);
                    }
                }
                OverrideValue::Binding(f) => {
                    p.overrides.push(
                        id,
                        Layer {
                            content: Content::Binding(Some(f)),
                            provenance: Provenance::Bound,
                            cover,
                            hold,
                            giver,
                            from: BoundBy::Author,
                        },
                    );
                    if !covered {
                        i.make_bound_dirty(n);
                    }
                }
            }
            i.tell_if_set(n, was);
            (id, (followed, kept))
        };
        drop(dropped);
        self.flush_if_idle();
        Ok(id)
    }

    /// Removes an override. If it is on top, `mode` decides whether the
    /// layer below comes back or the current value stays (see
    /// [`RestoreMode`]). Removing a covered override just drops it.
    pub fn remove_override(
        &self,
        n: NodeId,
        id: OverrideId,
        mode: RestoreMode,
    ) -> Result<(), ReactiveError> {
        // "Keep the current value" needs the current value, which a lazy
        // binding may not have computed yet.
        self.try_get_untracked(n)?;
        let dropped = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let was = provenance_in(i, n);
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let idx = p
                .overrides
                .position(id)
                .ok_or(ReactiveError::UnknownOverride(n, id))?;
            let removed = p.overrides.remove(idx);
            let last = match p.overrides.is_empty() {
                true => i.seldom.forget_base_last(n),
                false => None,
            };
            if idx < p.overrides.len() {
                (removed, last)
            } else {
                p.animated = false;
                let below = p.top_mut();
                if !mode.restores(below.has_binding()) {
                    let old = core::mem::replace(&mut below.content, Content::Value(None));
                    below.provenance = Provenance::Assigned;
                    below.from = BoundBy::Author;
                    i.make_plain(n);
                    drop(old);
                } else if let Content::Value(saved) = &mut below.content {
                    let v = saved.take();
                    i.make_plain(n);
                    if let Some(v) = v {
                        i.set_value(n, v);
                    }
                } else {
                    i.make_bound_dirty(n);
                }
                i.tell_if_set(n, was);
                (removed, last)
            }
        };
        drop(dropped);
        self.flush_if_idle();
        Ok(())
    }

    /// [`Graph::remove_override`] for an owner that gave the property what
    /// it has ([`Graph::push_override_to_let_go`]) and lets go of it, as a
    /// `Binding` does. Something else given over that since stays, a binding
    /// going on from where it is, whatever `mode` says; the value the owner
    /// last gave, given again by someone else, is still the owner's. Only
    /// what is the owner's goes by `mode`: where that brings nothing back it
    /// stays too, a binding going on.
    ///
    /// Under another override the same is left on the layer beneath, for
    /// when the other goes; a binding given there stays whatever it would
    /// give, since it does not run while it is covered. Over a cover or a
    /// hold the property is not the layer's to leave anything on. Returns
    /// whether anything was left, and where.
    pub fn let_go_override(
        &self,
        n: NodeId,
        id: OverrideId,
        mode: RestoreMode,
    ) -> Result<Leftover, ReactiveError> {
        // A binding given over the owner's value is compared by what it
        // gives, which it may not have worked out yet.
        if self.is_bound_over_a_value(n, id)? {
            self.try_get_untracked(n)?;
        }
        let left = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let was = provenance_in(i, n);
            let eq = i.options.equals;
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            let Kind::Property(p) = &mut node.kind else {
                return Err(ReactiveError::NotAProperty(n));
            };
            let idx = p
                .overrides
                .position(id)
                .ok_or(ReactiveError::UnknownOverride(n, id))?;
            let on_top = idx + 1 == p.overrides.len();
            let beneath = idx.checked_sub(1);
            let under = beneath.map(|idx| p.overrides[idx].id);
            let over = &p.overrides[idx];
            let has = match &over.content {
                _ if on_top => node.value.as_ref(),
                Content::Value(saved) => saved.as_ref(),
                // It does not run while it is covered, and Qt too lets it
                // stay whatever it would give.
                Content::Binding(_) => None,
            };
            let owners = over.giver != Giver::Other
                || over
                    .last
                    .as_deref()
                    .zip(has)
                    .is_some_and(|(last, has)| eq(last, has));
            let below = p.layer(beneath);
            let goes = owners && mode.restores(below.has_binding());
            if goes || below.cover || below.hold {
                None
            } else {
                let removed = p.overrides.remove(idx);
                let last = match p.overrides.is_empty() {
                    true => i.seldom.forget_base_last(n),
                    false => None,
                };
                if let Some(idx) = beneath {
                    p.overrides[idx].given_over(None);
                }
                if on_top && owners {
                    p.animated = false;
                }
                let below = p.layer_mut(beneath);
                below.provenance = removed.layer.provenance;
                below.from = removed.layer.from;
                // While a value's layer is on top the value lives in the
                // node, and it goes on living there.
                let old = core::mem::replace(&mut below.content, removed.layer.content);
                i.tell_if_set(n, was);
                Some((under, (old, removed.last, last)))
            }
        };
        let Some((under, old)) = left else {
            self.remove_override(n, id, mode)?;
            return Ok(Leftover::Gone);
        };
        // Outside the borrow: dropping a value may run the embedder's code.
        drop(old);
        self.flush_if_idle();
        Ok(Leftover::Left(under))
    }

    /// Whether the override `id` is on top with a binding someone gave over
    /// its owner's value. Not while that binding runs: what lets go from in
    /// there compares what the property had until then.
    fn is_bound_over_a_value(&self, n: NodeId, id: OverrideId) -> Result<bool, ReactiveError> {
        let g = self.inner.borrow();
        let node = g.nodes.get(n).ok_or(ReactiveError::DeadNode(n))?;
        let Kind::Property(p) = &node.kind else {
            return Err(ReactiveError::NotAProperty(n));
        };
        Ok(node.state != NodeState::Computing
            && p.is_bound()
            && p.overrides
                .last()
                .is_some_and(|top| top.id == id && top.last.is_some()))
    }

    /// The override an imperative write or [`Graph::bind`] goes to: the
    /// top one, or the highest under covers and holds. `None` when it is
    /// the property's own base.
    pub fn written_override(&self, n: NodeId) -> Option<OverrideId> {
        let g = self.inner.borrow();
        let Kind::Property(p) = &g.nodes.get(n)?.kind else {
            return None;
        };
        p.written_at().map(|idx| p.overrides[idx].id)
    }

    /// Whether the layer an imperative write or [`Graph::bind`] goes to
    /// ([`Graph::written_override`]) is a binding: under a cover or a hold,
    /// one that does not run until that is gone.
    pub fn written_is_bound(&self, n: NodeId) -> bool {
        let g = self.inner.borrow();
        let Some(Kind::Property(p)) = g.nodes.get(n).map(|n| &n.kind) else {
            return false;
        };
        matches!(p.written().content, Content::Binding(_))
    }

    /// Whether the binding on the layer an imperative write or
    /// [`Graph::bind`] goes to ([`Graph::written_override`]) is running, in
    /// whatever runs inside its run too: false once a write or another
    /// binding has taken its place.
    pub fn written_is_running(&self, n: NodeId) -> bool {
        let g = self.inner.borrow();
        let Some(Kind::Property(p)) = g.nodes.get(n).map(|n| &n.kind) else {
            return false;
        };
        matches!(p.written().content, Content::Binding(None))
    }

    /// Whether what is read now is read by `n`'s run: it is the innermost
    /// one, and no [`Graph::untrack`] is open in it.
    pub fn is_reading(&self, n: NodeId) -> bool {
        let g = self.inner.borrow();
        g.frames.last().is_some_and(|f| f.node == Some(n))
    }

    /// Whether a cover ([`Graph::push_cover`]) or a hold
    /// ([`Graph::push_hold`]) is what the property shows, over the layer an
    /// imperative write goes to.
    pub fn is_covered(&self, n: NodeId) -> bool {
        matches!(
            self.inner.borrow().nodes.get(n).map(|n| &n.kind),
            Some(Kind::Property(p)) if p.is_covered()
        )
    }

    /// Number of active overrides on a property.
    pub fn override_count(&self, n: NodeId) -> usize {
        match self.inner.borrow().nodes.get(n).map(|n| &n.kind) {
            Some(Kind::Property(p)) => p.overrides.len(),
            _ => 0,
        }
    }

    /// The active overrides on a property, bottom first.
    pub fn override_ids(&self, n: NodeId) -> Vec<OverrideId> {
        match self.inner.borrow().nodes.get(n).map(|n| &n.kind) {
            Some(Kind::Property(p)) => p.overrides.iter().map(|over| over.id).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether an override other than a hold ([`Graph::push_hold`]) is
    /// on a property: one that took it over, not one that only lays it
    /// out.
    pub fn has_override_but_holds(&self, n: NodeId) -> bool {
        match self.inner.borrow().nodes.get(n).map(|n| &n.kind) {
            Some(Kind::Property(p)) => p.overrides.iter().any(|layer| !layer.hold),
            _ => false,
        }
    }

    // ------------------------------------------------------------ inspection

    /// Provenance of the current value: the top layer's, or
    /// [`Provenance::Animated`] after an animation write, or
    /// [`Provenance::Host`] after a host's.
    pub fn provenance(&self, n: NodeId) -> Option<Provenance> {
        provenance_in(&self.inner.borrow(), n)
    }

    /// [`Graph::provenance`] of each node of `nodes`, told to `f` with the
    /// key beside it, in one look at the graph.
    pub fn provenance_each<K>(
        &self,
        nodes: impl IntoIterator<Item = (K, NodeId)>,
        mut f: impl FnMut(K, Option<Provenance>),
    ) {
        let inner = self.inner.borrow();
        for (k, n) in nodes {
            f(k, provenance_in(&inner, n));
        }
    }

    /// [`Graph::provenance`] as a tracked read: what reads it runs again
    /// when who gave the property its value changes (it stops being
    /// [`Provenance::Default`] or becomes it again, say), whether or not the
    /// value changes with that. For a default that means something else
    /// than the same value given on purpose (a margin that follows another
    /// until it is set). A value and a binding are both the author's, so
    /// one given in place of the other is no news.
    pub fn provenance_tracked(&self, n: NodeId) -> Option<Provenance> {
        let p = self.provenance(n)?;
        let mut g = self.inner.borrow_mut();
        g.nodes[n].flags.set(Flags::ASKED_IF_SET, true);
        g.record_read(n);
        Some(p)
    }

    /// The value a property was given under the covers and holds on top of
    /// it ([`Graph::push_cover`]): the layer an imperative write goes to,
    /// which nothing reads until they come off. `None` when nothing covers
    /// the property, and when that layer is a binding, which does not run
    /// while it is covered and so keeps no value of its own.
    pub fn covered_value(&self, n: NodeId) -> Option<V> {
        let g = self.inner.borrow();
        let Kind::Property(p) = &g.nodes.get(n)?.kind else {
            return None;
        };
        if !p.is_covered() {
            return None;
        }
        match &p.written().content {
            Content::Value(v) => v.clone(),
            Content::Binding(_) => None,
        }
    }

    /// Who gave the property the value an animation or the toolkit writes
    /// over, if one does: the top layer's provenance, which such a write
    /// leaves as it was ([`Graph::write`] with [`WriteKind::Animation`] or
    /// [`WriteKind::Host`]). A `Behavior` on a value the author bound
    /// animates it, and it is still the author's.
    pub fn given_provenance(&self, n: NodeId) -> Option<Provenance> {
        given_in(&self.inner.borrow(), n)
    }

    /// [`Graph::given_provenance`] as a tracked read, as
    /// [`Graph::provenance_tracked`] is. Under an animation the top layer
    /// changes only by a write that ends the animation, which
    /// [`Graph::provenance`] tells.
    pub fn given_provenance_tracked(&self, n: NodeId) -> Option<Provenance> {
        let p = self.given_provenance(n)?;
        let mut g = self.inner.borrow_mut();
        g.nodes[n].flags.set(Flags::ASKED_IF_SET, true);
        g.record_read(n);
        Some(p)
    }

    /// The value of the base layer, whatever override is over it. `None`
    /// when the base is a binding. What an animation wrote over a plain
    /// value is that value: nothing keeps the one it had before, and a
    /// property whose animation stops half-way stays there.
    pub fn base_value(&self, n: NodeId) -> Option<V> {
        let g = self.inner.borrow();
        let node = g.nodes.get(n)?;
        let Kind::Property(p) = &node.kind else {
            return None;
        };
        match &p.base.content {
            // The top layer's value is the node's own, an animation's too.
            Content::Value(_) if p.overrides.is_empty() => node.value.clone(),
            Content::Value(v) => v.clone(),
            Content::Binding(_) => None,
        }
    }

    /// The last value the base layer had, whatever override is over it:
    /// [`Graph::base_value`], or what its binding gave last. A binding given
    /// under an override has not run yet, so there it is what the base had
    /// before that. `None` when the base never had a value, and when it was
    /// bound already as something else than a write
    /// ([`Graph::push_override_as_write`]) went over it first: a hidden
    /// parent's cover would keep a value for every item under it.
    pub fn base_last(&self, n: NodeId) -> Option<V> {
        let g = self.inner.borrow();
        let node = g.nodes.get(n)?;
        let Kind::Property(p) = &node.kind else {
            return None;
        };
        match &p.base.content {
            // The top layer's value is the node's own.
            _ if p.overrides.is_empty() => node.value.clone(),
            Content::Value(v) => v.clone(),
            Content::Binding(_) => g.seldom.base_last(n).cloned(),
        }
    }

    /// Provenance of the base layer, ignoring overrides and animation. Hot
    /// reload uses it to tell assigned state from bound state.
    pub fn base_provenance(&self, n: NodeId) -> Option<Provenance> {
        match &self.inner.borrow().nodes.get(n)?.kind {
            Kind::Property(p) => Some(p.base.provenance),
            Kind::Effect(_) | Kind::Told { .. } => None,
        }
    }

    /// Whether an imperative [`Graph::write`] of `v` would change nothing:
    /// the property's active layer is a value it was given, no animation
    /// is over it, and it holds `v`. Then nothing is written and nothing
    /// flushed; a binding that asks still becomes a root, as one that
    /// writes does.
    pub fn holds_assigned(&self, n: NodeId, v: &V) -> bool {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        let eq = i.options.equals;
        let Some(node) = i.nodes.get(n) else {
            return false;
        };
        let Kind::Property(p) = &node.kind else {
            return false;
        };
        let top = p.top();
        let same = !p.animated
            && top.provenance == Provenance::Assigned
            && matches!(top.content, Content::Value(_))
            && node.state == NodeState::Clean
            && node.value.as_ref().is_some_and(|old| eq(old, v));
        if same {
            i.writer_becomes_eager(n);
        }
        same
    }

    /// Whether the active layer is a binding.
    pub fn is_bound(&self, n: NodeId) -> bool {
        matches!(
            self.inner.borrow().nodes.get(n).map(|n| &n.kind),
            Some(Kind::Property(p)) if p.is_bound()
        )
    }

    /// Whether the node still exists.
    /// Whether the node ran in the flush that is under way: a change that
    /// is still spreading reached it, and it has run again for it. A run
    /// that is due is made first, as it is part of that change.
    pub fn ran_this_flush(&self, n: NodeId) -> bool {
        self.settled(n);
        let i = self.inner.borrow();
        i.flush_depth > 0
            && i.nodes
                .get(n)
                .is_some_and(|node| node.run_epoch == i.flush_epoch)
    }

    pub fn is_alive(&self, n: NodeId) -> bool {
        self.inner.borrow().nodes.contains_key(n)
    }

    /// Property or effect.
    pub fn kind(&self, n: NodeId) -> Option<NodeKind> {
        Some(match self.inner.borrow().nodes.get(n)?.kind {
            Kind::Property(_) => NodeKind::Property,
            Kind::Effect(_) | Kind::Told { .. } => NodeKind::Effect,
        })
    }

    /// The node's colour.
    pub fn state(&self, n: NodeId) -> Option<NodeState> {
        Some(self.inner.borrow().nodes.get(n)?.state)
    }

    /// The node's height as of its last evaluation (sources are 0).
    pub fn height(&self, n: NodeId) -> Option<u32> {
        Some(self.inner.borrow().nodes.get(n)?.height & !BEHIND)
    }

    /// The scope that owns the node.
    pub fn scope_of(&self, n: NodeId) -> Option<ScopeId> {
        Some(self.inner.borrow().nodes.get(n)?.scope)
    }

    /// Dependencies captured by the last evaluation.
    pub fn sources(&self, n: NodeId) -> Vec<NodeId> {
        self.inner
            .borrow()
            .nodes
            .get(n)
            .map_or_else(Vec::new, |n| n.sources.iter().map(|e| e.node).collect())
    }

    /// Nodes that read this one in their last evaluation.
    pub fn observers(&self, n: NodeId) -> Vec<NodeId> {
        self.inner
            .borrow()
            .nodes
            .get(n)
            .map_or_else(Vec::new, |n| n.observers.iter().map(|e| e.node).collect())
    }

    /// Whether anything observes the node: [`Graph::observers`] without
    /// gathering them.
    pub fn has_observers(&self, n: NodeId) -> bool {
        self.inner
            .borrow()
            .nodes
            .get(n)
            .is_some_and(|n| !n.observers.is_empty())
    }

    /// Whether the node is evaluated eagerly (effects, promoted bindings,
    /// explicit roots, or every binding in eager mode).
    pub fn is_eager(&self, n: NodeId) -> bool {
        let i = self.inner.borrow();
        i.nodes
            .get(n)
            .is_some_and(|node| node.is_eager(i.options.eager))
    }

    /// Makes a binding an effect root (or demotes it). Polish effects and
    /// accessibility observers use this.
    pub fn set_eager(&self, n: NodeId, eager: bool) -> Result<(), ReactiveError> {
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let all = i.options.eager;
            let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
            node.flags.set(Flags::EAGER, eager);
            if node.state != NodeState::Clean
                && node.state != NodeState::Computing
                && node.is_eager(all)
            {
                enqueue(&mut i.queues, n, node);
            }
        }
        self.flush_if_idle();
        Ok(())
    }

    /// Says whether the property `n` holds what its type works out for
    /// itself (a picture's implicit size from the size it was loaded at,
    /// each button's share of a box's width) rather than an author's
    /// binding. Qt works such a value out whenever it is asked, so it has
    /// no update of its own for a loop to end in: a loop that closes at a
    /// placed property goes on to the next binding on its path, which runs
    /// once more against the placed value and keeps the value it then has,
    /// while every placed value on the loop agrees with what it reads.
    pub fn set_placed(&self, n: NodeId, placed: bool) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        match i.nodes.get_mut(n).map(|node| &mut node.kind) {
            Some(Kind::Property(p)) => {
                p.placed = placed;
                Ok(())
            }
            Some(_) => Err(ReactiveError::NotAProperty(n)),
            None => Err(ReactiveError::DeadNode(n)),
        }
    }

    /// Says that the binding the property `n` now has is only what its type
    /// makes it follow (an item's size, its implicit size) and no author's.
    /// Qt keeps such a value by writing it when what it follows changes, so
    /// a handler of its change that changes that again runs inside that
    /// write, without a binding for the change to come back to. An author's
    /// binding in its place takes the mark away.
    pub fn mark_following(&self, n: NodeId) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        match i.nodes.get_mut(n).map(|node| &mut node.kind) {
            Some(Kind::Property(p)) => {
                p.top_mut().from = BoundBy::Following;
                Ok(())
            }
            Some(_) => Err(ReactiveError::NotAProperty(n)),
            None => Err(ReactiveError::DeadNode(n)),
        }
    }

    /// [`Graph::mark_following`] for the binding on the property's own base
    /// layer ([`Graph::bind_base_made`]).
    pub fn mark_base_following(&self, n: NodeId) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        match i.nodes.get_mut(n).map(|node| &mut node.kind) {
            Some(Kind::Property(p)) => {
                p.base.from = BoundBy::Following;
                Ok(())
            }
            Some(_) => Err(ReactiveError::NotAProperty(n)),
            None => Err(ReactiveError::DeadNode(n)),
        }
    }

    /// [`Graph::is_following`] of the binding on the property's own base
    /// layer, whatever override is over it.
    pub fn is_base_following(&self, n: NodeId) -> bool {
        matches!(
            self.inner.borrow().nodes.get(n).map(|node| &node.kind),
            Some(Kind::Property(p)) if p.base.from == BoundBy::Following
        )
    }

    /// Whether the property's binding is one [`Graph::mark_following`] says
    /// only follows.
    pub fn is_following(&self, n: NodeId) -> bool {
        matches!(
            self.inner.borrow().nodes.get(n).map(|node| &node.kind),
            Some(Kind::Property(p)) if p.top().from == BoundBy::Following
        )
    }

    /// Has the note handler ([`Graph::set_note_handler`]) told of each
    /// change of the property `n` from now on: a value written to it, a
    /// binding put on it, or a change reaching its binding. Told after the
    /// change has spread, as a [`Graph::effect_told`] effect is, and once
    /// however many changes come before; a binding is not run for it, but
    /// may be out of date until it is read. What follows many properties
    /// that each change on their own (a scene, the geometry of its items)
    /// keeps a mark instead of an effect each.
    pub fn set_noted(&self, n: NodeId) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        let node = i.nodes.get_mut(n).ok_or(ReactiveError::DeadNode(n))?;
        if !matches!(node.kind, Kind::Property(_)) {
            return Err(ReactiveError::NotAProperty(n));
        }
        node.flags.set(Flags::NOTED, true);
        Ok(())
    }

    /// Whether the note handler is told of the property's changes
    /// ([`Graph::set_noted`]).
    pub fn is_noted(&self, n: NodeId) -> bool {
        self.inner
            .borrow()
            .nodes
            .get(n)
            .is_some_and(|node| node.flags.has(Flags::NOTED))
    }

    /// Whether a run still going, other than `n`'s own, has read `n`: run
    /// again now, `n` would change what that run already holds.
    pub fn is_read_by_a_run(&self, n: NodeId) -> bool {
        let i = self.inner.borrow();
        i.nodes
            .get(n)
            .is_some_and(|node| read_by_a_run(&i.frames, n, node.read_stamp))
    }

    /// Who is told of the noted properties' changes ([`Graph::set_noted`]).
    /// Told outside any internal borrow, so the handler may use the graph.
    pub fn set_note_handler(&self, handler: impl Fn(NodeId) + 'static) {
        self.inner.borrow_mut().note_handler = Some(Rc::new(handler));
    }

    /// Attaches an opaque tag to a node. The graph never interprets it; the
    /// caller can use it to map a node back to what it stands for when it
    /// prints a [`Diagnostic`].
    pub fn set_node_data(&self, n: NodeId, data: u64) -> Result<(), ReactiveError> {
        let mut i = self.inner.borrow_mut();
        if !i.nodes.contains_key(n) {
            return Err(ReactiveError::DeadNode(n));
        }
        i.tags.insert(n, data);
        Ok(())
    }

    /// The tag set by [`Graph::set_node_data`]; `None` if unset or the node
    /// is dead.
    pub fn node_data(&self, n: NodeId) -> Option<u64> {
        let i = self.inner.borrow();
        i.nodes.get(n)?;
        i.tags.get(n)
    }

    /// Verifies the internal indices: every source entry has a mirror entry
    /// in the source's observer list pointing back at it, and the same for
    /// observers; the scope child lists are consistent in both directions.
    /// Costs O(graph); meant for tests and debug builds.
    pub fn check_invariants(&self) -> Result<(), String> {
        let i = self.inner.borrow();
        for (id, node) in i.nodes.iter() {
            for (idx, e) in node.sources.iter().enumerate() {
                let src = i
                    .nodes
                    .get(e.node)
                    .ok_or_else(|| format!("{id:?}: source {:?} is dead", e.node))?;
                match src.observers.get(e.back as usize) {
                    Some(m) if m.node == id && m.back as usize == idx => {}
                    _ => {
                        return Err(format!(
                            "{id:?}: sources[{idx}] -> {:?}.observers[{}] does not point back",
                            e.node, e.back
                        ));
                    }
                }
            }
            for (idx, e) in node.observers.iter().enumerate() {
                let obs = i
                    .nodes
                    .get(e.node)
                    .ok_or_else(|| format!("{id:?}: observer {:?} is dead", e.node))?;
                match obs.sources.get(e.back as usize) {
                    Some(m) if m.node == id && m.back as usize == idx => {}
                    _ => {
                        return Err(format!(
                            "{id:?}: observers[{idx}] -> {:?}.sources[{}] does not point back",
                            e.node, e.back
                        ));
                    }
                }
            }
        }
        for (id, scope) in i.scopes.iter() {
            let mut seen = 0usize;
            let mut prev = None;
            let mut cur = scope.first_child;
            while let Some(c) = cur {
                let child = i
                    .scopes
                    .get(c)
                    .ok_or_else(|| format!("{id:?}: child {c:?} is dead"))?;
                if child.parent != Some(id) || child.prev != prev {
                    return Err(format!("{id:?}: child {c:?} has wrong parent or prev link"));
                }
                seen += 1;
                if seen > i.scopes.len() {
                    return Err(format!("{id:?}: child list loops"));
                }
                prev = Some(c);
                cur = child.next;
            }
            if scope.last_child != prev {
                return Err(format!("{id:?}: last_child does not end the child list"));
            }
        }
        Ok(())
    }

    /// Live nodes.
    pub fn len(&self) -> usize {
        self.inner.borrow().nodes.len()
    }

    /// The live nodes by kind, and the live scopes. One pass over the
    /// nodes, for tests that pin what an instance costs.
    pub fn census(&self) -> Census {
        let i = self.inner.borrow();
        let mut c = Census {
            scopes: i.scopes.len(),
            ..Census::default()
        };
        for n in i.nodes.values() {
            match &n.kind {
                Kind::Property(p) if p.is_bound() => c.bindings += 1,
                Kind::Property(_) => c.values += 1,
                Kind::Effect(_) | Kind::Told { .. } => c.effects += 1,
            }
        }
        c
    }

    /// About the bytes the graph holds: its node and scope tables as
    /// allocated, the edges and node lists that outgrew their inline
    /// room, and the node lists kept for scopes to come. The values and
    /// closures the nodes hold are not counted. One pass over the nodes,
    /// for a tool that is asked where memory went.
    pub fn bytes(&self) -> usize {
        let i = self.inner.borrow();
        let edges = |e: &Edges| {
            if e.spilled() {
                e.capacity() * core::mem::size_of::<Edge>()
            } else {
                0
            }
        };
        let id = core::mem::size_of::<NodeId>();
        let nodes: usize = i
            .nodes
            .values()
            .map(|n| edges(&n.sources) + edges(&n.observers))
            .sum();
        let scopes: usize = i
            .scopes
            .values()
            .map(|s| (s.nodes.capacity() + s.deferred.capacity()) * id)
            .sum();
        let pooled: usize = i
            .node_lists
            .iter()
            .map(|l| l.capacity() * id)
            .sum::<usize>()
            + i.dead_nodes.capacity() * core::mem::size_of::<(Kind<V>, Option<V>)>();
        i.nodes.bytes()
            + i.scopes.capacity() * core::mem::size_of::<Scope>()
            + i.tags.capacity() * (id + 8)
            + i.kept.capacity() * (id + 8)
            + i.seldom.0.as_ref().map_or(0, |k| k.base_lasts.bytes())
            + nodes
            + scopes
            + pooled
    }

    /// No live nodes.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Evaluation counters.
    pub fn stats(&self) -> Stats {
        self.inner.borrow().stats
    }

    // --------------------------------------------------------------- journal

    /// Keeps each change of a node's value, old and new, until taken
    /// ([`Graph::take_journal`]), or stops and forgets them. Off, a change
    /// pays one look at an option.
    pub fn set_journaled(&self, on: bool) {
        let mut i = self.inner.borrow_mut();
        if on {
            i.seldom.made().journal = Some(Journal {
                changes: Vec::new(),
                dropped: 0,
            });
        } else if let Some(kept) = i.seldom.0.as_mut() {
            kept.journal = None;
        }
    }

    pub fn is_journaled(&self) -> bool {
        self.inner.borrow().seldom.journal().is_some()
    }

    /// How many changes are kept: where the next one goes.
    pub fn journal_len(&self) -> usize {
        self.inner
            .borrow()
            .seldom
            .journal()
            .map_or(0, |j| j.changes.len())
    }

    /// The changes kept since the last take, in the order they were made,
    /// and how many past [`MAX_JOURNAL`] were not kept.
    pub fn take_journal(&self) -> (Vec<Changed<V>>, u64) {
        let mut i = self.inner.borrow_mut();
        match i.seldom.journal_mut() {
            Some(j) => (
                core::mem::take(&mut j.changes),
                core::mem::take(&mut j.dropped),
            ),
            None => (Vec::new(), 0),
        }
    }

    // ----------------------------------------------------------- diagnostics

    /// Routes diagnostics to `handler` as they happen (outside any internal
    /// borrow, so the handler may use the graph). Without a handler they
    /// are retained for [`Graph::take_diagnostics`].
    pub fn set_diagnostic_handler(&self, handler: impl FnMut(&Diagnostic) + 'static) {
        self.inner.borrow_mut().handler = Some(Box::new(handler));
        self.dispatch_diagnostics();
    }

    /// Drains retained diagnostics.
    pub fn take_diagnostics(&self) -> Vec<Diagnostic> {
        core::mem::take(&mut self.inner.borrow_mut().diagnostics)
    }

    fn dispatch_diagnostics(&self) {
        let (mut handler, diags) = {
            let mut i = self.inner.borrow_mut();
            if i.diagnostics.is_empty() || i.handler.is_none() {
                return;
            }
            (i.handler.take(), core::mem::take(&mut i.diagnostics))
        };
        if let Some(h) = handler.as_mut() {
            for d in &diags {
                h(d);
            }
        }
        let mut i = self.inner.borrow_mut();
        if i.handler.is_none() {
            i.handler = handler;
        }
    }

    // ------------------------------------------------------------ algorithm

    fn flush_if_idle(&self) {
        if self.inner.borrow().batch_depth == 0 {
            self.flush();
        }
    }

    /// Runs queued effect roots in (height, creation) order until none are
    /// left. Re-entrant: a write inside an effect flushes synchronously, as
    /// Qt's `onXChanged` handlers do.
    fn flush(&self) {
        {
            let mut i = self.inner.borrow_mut();
            if i.batch_depth > 0 || i.all_told() {
                return;
            }
            if i.flush_depth == 0 {
                i.flush_epoch += 1;
                i.stats.flushes += 1;
            }
            i.flush_depth += 1;
        }
        let _guard = FlushGuard(self);
        // The roots a change reached are part of its spreading, as Qt's
        // handlers run inside the update that announced it: a binding that
        // settles in this flush settles until the flush is done.
        let walk = WalkGuard::open(self);
        loop {
            self.tell();
            // A statement, so the borrow ends before user code runs. A
            // root run by a flush nested in a handler ahead is no part of
            // that handler: it reads as it would have outside it.
            let (next, ahead) = {
                let mut i = self.inner.borrow_mut();
                let next = i.next_to_run();
                let ahead = if next.is_some() { i.ahead.take() } else { None };
                (next, ahead)
            };
            let _ahead = ahead.map(|a| AheadGuard(self, Some(a)));
            let Some(n) = next else {
                let late = {
                    let mut i = self.inner.borrow_mut();
                    if i.flush_depth == 1 {
                        i.read_ahead.pop()
                    } else {
                        None
                    }
                };
                match late {
                    Some(n) => {
                        self.update(n);
                        continue;
                    }
                    // What that works out may have more to run.
                    None if self.end_held() => continue,
                    None => break,
                }
            };
            let _level = {
                let mut i = self.inner.borrow_mut();
                (i.flush_depth >= SHARED_FLUSH_DEPTH).then(|| {
                    i.forget_pull_walks();
                    i.queues.push(Queue::new());
                    LevelGuard(self, i.waiting_changes.len(), None)
                })
            };
            self.update(n);
        }
        drop(walk);
        self.run_after_flush(0);
        self.dispatch_diagnostics();
    }

    /// Runs `f` when the effects of the change that is spreading have run,
    /// those that change something else in their turn included: at once
    /// when none is spreading. For what a binding's evaluation sets off
    /// that is over once whoever listens to the property has heard of its
    /// value. In a handler that makes a change of its own, that change's
    /// effects are the ones waited for, not the handler's.
    ///
    /// A binding also runs because it is read, before the effects of the
    /// change that reached it: inside a [`Graph::batch`], which holds them
    /// back, or in an effect of a change made since. `f` waits for those
    /// effects then: for the batch to end, or for the flush that has them.
    ///
    /// `f` never runs while a binding computes, whichever asked for it:
    /// what it gives is still to be heard. With no flush under way, `f`
    /// runs once the outermost one has its value.
    ///
    /// Where the flush `f` waits for unwinds, as an effect panics, `f` is
    /// kept, as the effects still queued are: it runs after the next flush
    /// that is done.
    pub fn after_flush(&self, f: impl FnOnce() + 'static) {
        let mut i = self.inner.borrow_mut();
        let top = i.queues.len() - 1;
        let level = i.listeners_level(top);
        let batching = i.batch_depth > 0;
        if i.flush_depth == 0 && !batching && level == top && !i.binding_computes() {
            drop(i);
            f();
            return;
        }
        // No flush is under way, or a batch holds back the next one: the
        // one waited for is still to come, a level further in. So is what
        // `run_after` does for a binding no flush runs.
        let to_come = batching || i.flush_depth == 0;
        let depth = i.flush_depth + u32::from(to_come);
        let until = Until::Flushed {
            depth: depth as u16,
            level: level as u16,
        };
        i.after.push((until, Box::new(f)));
    }

    /// What waited for the flush that is ending, in the order it was put
    /// off, and what a flush within it left as it unwound. `further` is 1
    /// for the flush a batch ends with, once it is over. While a binding
    /// computes it all waits on: for the flush that runs the binding, or
    /// for its value ([`Graph::run_after`]).
    fn run_after_flush(&self, further: u32) {
        loop {
            let f = {
                let mut i = self.inner.borrow_mut();
                if i.after.is_empty() || i.binding_computes() {
                    return;
                }
                let depth = i.flush_depth + further;
                let top = i.queues.len() - 1;
                let over = |(until, _): &(Until, _)| match *until {
                    Until::Flushed { depth: d, level } => {
                        u32::from(d) >= depth && usize::from(level) >= top
                    }
                    Until::Valued(_) => false,
                };
                let Some(at) = i.after.iter().position(over) else {
                    return;
                };
                i.after.remove(at).1
            };
            f();
        }
    }

    /// Tells the [`Kind::Told`] nodes a change reached, before the
    /// effects run: what they are told to read is what those see.
    fn tell(&self) {
        self.tell_noted();
        loop {
            let told = {
                let mut g = self.inner.borrow_mut();
                let i = &mut *g;
                let Some(n) = i.told.next() else {
                    return;
                };
                let Some(node) = i.nodes.get_mut(n) else {
                    continue;
                };
                match &mut node.kind {
                    Kind::Told { told, due, .. } => {
                        *due = None;
                        Rc::clone(told)
                    }
                    _ => continue,
                }
            };
            told();
        }
    }

    /// Tells the note handler of each noted property a change reached.
    fn tell_noted(&self) {
        loop {
            let (n, handler) = {
                let mut g = self.inner.borrow_mut();
                let i = &mut *g;
                let Some(n) = i.noted.next() else {
                    return;
                };
                let Some(node) = i.nodes.get_mut(n) else {
                    continue;
                };
                node.flags.set(Flags::NOTE_DUE, false);
                let Some(h) = &i.note_handler else {
                    continue;
                };
                (n, Rc::clone(h))
            };
            handler(n);
        }
    }

    /// How far the changes have counted, for [`Graph::own_queue`]. A count
    /// of 64 bits does not wrap in the life of a program: at a billion
    /// changes a second, it would take centuries.
    pub fn changes_so_far(&self) -> Change {
        self.inner.borrow().change
    }

    /// Counts `n` changes as made, as `n` writes of a property nothing
    /// reads, notes or watches would count them, without making them: for
    /// a test that needs the count far along, further than real writes
    /// reach in its time.
    #[doc(hidden)]
    pub fn count_changes(&self, n: Change) {
        self.inner.borrow_mut().change += n;
    }

    /// A queue of its own for what changes from here on ([`LevelGuard`]):
    /// who changes many properties one after the other, and wants what each
    /// reaches run after the ones below it, opens one for each. The changes
    /// made since `since` wait with what they queued: until the guard drops,
    /// a handler reads a binding they reached as it was, as Qt's bindings
    /// are until their change is told. The noted properties and
    /// [`Kind::Told`] nodes waiting when it opens wait with them, and are
    /// told when it drops: a hook run inside would read its own change as
    /// it was. One a change made inside the queue reaches is told inside
    /// it, before what that change sets off there.
    pub fn own_queue(&self, since: Change) -> LevelGuard<'_, V> {
        let mut i = self.inner.borrow_mut();
        i.forget_pull_walks();
        i.queues.push(Queue::new());
        let open = i.waiting_changes.len();
        // One counted back past the first change is from before it: none
        // waits that came before the first.
        let since = since.min(i.change);
        if since < i.change {
            let now = i.change;
            i.waiting_changes.push((since, now));
        }
        let below = Floors {
            told: i.told.open(),
            noted: i.noted.open(),
        };
        i.forget_lift_walks();
        i.forget_restamp_walks();
        LevelGuard(self, open, Some(below))
    }

    /// Lifts the batches open now while the guard lives, so that what
    /// runs meanwhile runs as with none open: a write flushes, and a batch
    /// flushes as it ends. The flushes run what `own` queues. What the
    /// batches queued before waits for them to end, unless what runs
    /// meanwhile reaches it again: then it moves to `own` and runs with the
    /// rest, as it would with no batch open. The scopes asked to freeze
    /// wait for the batches to end. One who makes something in steps inside a batch, and
    /// needs what each step reaches run before the next, as when no batch
    /// is open, opens a queue of its own and lifts the batches over it.
    pub fn lift_batches<'g>(&'g self, own: &LevelGuard<'g, V>) -> BatchLift<'g, V> {
        debug_assert!(core::ptr::eq(own.0, self), "an own queue of another graph");
        let mut i = self.inner.borrow_mut();
        let depth = core::mem::take(&mut i.batch_depth);
        i.lifted += depth;
        BatchLift(self, depth)
    }

    /// Holds back `n`'s queued direct observers until the guard drops.
    /// A native change hook that writes other properties uses this to keep
    /// nested flushes from running its own observers before that work ends.
    pub fn hold_observers(&self, n: NodeId) -> Option<ObserverHold<'_, V>> {
        let mut i = self.inner.borrow_mut();
        let node = i.nodes.get_mut(n)?;
        // The outer hold already counts these observers; counting them
        // again without a guard to release them would hold them forever.
        if node.flags.has(Flags::NOTE_HOLD) {
            return None;
        }
        node.flags.set(Flags::NOTE_HOLD, true);
        let mut at = 0;
        while let Some(o) = i
            .nodes
            .get(n)
            .and_then(|node| node.observers.get(at))
            .map(|edge| edge.node)
        {
            at += 1;
            let node = &mut i.nodes[o];
            if node.flags.has(Flags::QUEUED) {
                node.note_holds = node.note_holds.saturating_add(1);
            }
        }
        Some(ObserverHold(self, n))
    }

    fn release_observers(&self, n: NodeId) {
        let mut i = self.inner.borrow_mut();
        let Some(node) = i.nodes.get_mut(n) else {
            return;
        };
        node.flags.set(Flags::NOTE_HOLD, false);
        let eager = i.options.eager;
        let mut at = 0;
        while let Some(o) = i
            .nodes
            .get(n)
            .and_then(|node| node.observers.get(at))
            .map(|edge| edge.node)
        {
            at += 1;
            let Inner { nodes, queues, .. } = &mut *i;
            let node = &mut nodes[o];
            if node.note_holds == 0 {
                continue;
            }
            node.note_holds -= 1;
            if node.note_holds == 0
                && !node.flags.has(Flags::QUEUED)
                && matches!(node.state, NodeState::Check | NodeState::Dirty)
                && node.is_eager(eager)
            {
                enqueue(queues, o, node);
            }
        }
    }

    /// Whether `n` is a property whose binding on top would run if read now.
    pub fn binding_due(&self, n: NodeId) -> bool {
        self.inner.borrow().nodes.get(n).is_some_and(|node| {
            matches!(node.state, NodeState::Dirty | NodeState::Check)
                && matches!(&node.kind, Kind::Property(p) if p.is_bound())
        })
    }

    /// Brings `n` up to date: Check walks its sources (iteratively, so long
    /// chains do not grow the call stack) and recomputes only what changed.
    fn update(&self, n: NodeId) {
        let state = match self.inner.borrow().nodes.get(n) {
            Some(node) => node.state,
            None => return,
        };
        match state {
            // A node that is computing is not re-entered: the reader gets
            // the stale value. That alone is not a loop (the reader may be
            // unrelated, run by a nested flush). If it is one, the reader
            // becomes an observer and the node's new value comes back to
            // it in `finish`, where the loop is reported and broken.
            NodeState::Clean | NodeState::Computing => return,
            NodeState::Dirty => {
                let _walk = WalkGuard::open(self);
                self.recompute(n);
                return;
            }
            NodeState::Check => {}
        }
        let _walk = WalkGuard::open(self);
        enum Step {
            Pop,
            Recompute(NodeId),
            Push(NodeId),
            Next,
        }
        let mut stack = {
            let mut i = self.inner.borrow_mut();
            i.nodes[n].flags.set(Flags::WALKING, true);
            let mut s = i.walk_pool.pop().unwrap_or_default();
            s.push((n, 0));
            s
        };
        while let Some(&(top, idx)) = stack.last() {
            let step = {
                let mut g = self.inner.borrow_mut();
                let i = &mut *g;
                match i.nodes.get(top).map(|t| t.state) {
                    None | Some(NodeState::Clean) | Some(NodeState::Computing) => Step::Pop,
                    Some(NodeState::Dirty) => Step::Recompute(top),
                    Some(NodeState::Check) => {
                        let node = &i.nodes[top];
                        if let Some(src) = node.sources.get(idx as usize).map(|e| e.node) {
                            if let Some(e) = stack.last_mut() {
                                e.1 += 1;
                            }
                            match i
                                .nodes
                                .get(src)
                                .map(|s| (s.state, s.flags.has(Flags::WALKING)))
                            {
                                // A source that is computing or already
                                // on a walk counts as unchanged for now.
                                // If it does change, its marks come back
                                // here, and a real cycle is reported when
                                // they return to the node that sent them.
                                None
                                | Some((NodeState::Clean, _))
                                | Some((NodeState::Check, true))
                                | Some((NodeState::Computing, _)) => Step::Next,
                                Some((NodeState::Check, false)) => {
                                    i.nodes[src].flags.set(Flags::WALKING, true);
                                    Step::Push(src)
                                }
                                Some((NodeState::Dirty, _)) => Step::Recompute(src),
                            }
                        } else {
                            i.nodes[top].state = NodeState::Clean;
                            Step::Pop
                        }
                    }
                }
            };
            match step {
                Step::Pop => {
                    self.unwalk(top);
                    stack.pop();
                }
                Step::Recompute(x) => {
                    if x == top {
                        self.unwalk(top);
                        stack.pop();
                    }
                    self.recompute(x);
                }
                Step::Push(src) => stack.push((src, 0)),
                Step::Next => {}
            }
        }
        self.inner.borrow_mut().walk_pool.push(stack);
    }

    fn unwalk(&self, n: NodeId) {
        if let Some(node) = self.inner.borrow_mut().nodes.get_mut(n) {
            node.flags.set(Flags::WALKING, false);
        }
    }

    fn recompute(&self, n: NodeId) {
        let mut ran = self.run_once(n);
        if ran == Ran::Nothing {
            return;
        }
        // Whoever pulled the node reads it next and takes it as up to date.
        // Qt runs a binding when it is put on, so there the new one has run
        // by then.
        let mut runs = 1;
        while ran == Ran::Replaced {
            if self.stop_replacing(n, runs) {
                break;
            }
            ran = self.run_once(n);
            runs += 1;
        }
        self.settle(n);
        self.run_after(n);
    }

    /// Whether `n`'s binding was replaced by each of its last `runs` runs
    /// and that is as often as it may be. It is then left clean, with the
    /// sources it had, so that a later change still wakes it.
    fn stop_replacing(&self, n: NodeId, runs: u32) -> bool {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        if runs < i.options.max_reruns_per_flush {
            return false;
        }
        if let Some(node) = i.nodes.get_mut(n) {
            node.state = NodeState::Clean;
            node.flags.set(Flags::QUEUED, false);
        }
        i.emit(Diagnostic::BindingLoop {
            node: n,
            cycle: vec![n],
        });
        true
    }

    /// One run of `n`'s closure. What its result sets off beyond marks is
    /// [`Graph::recompute`]'s.
    fn run_once(&self, n: NodeId) -> Ran {
        let (compute, gen_) = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let Some(node) = i.nodes.get_mut(n) else {
                return Ran::Nothing;
            };
            let compute = match &mut node.kind {
                Kind::Property(p) => match &mut p.top_mut().content {
                    Content::Binding(f) => f.take().map(Compute::Binding),
                    Content::Value(_) => None,
                },
                Kind::Effect(f) | Kind::Told { run: f, .. } => f.take().map(Compute::Effect),
            };
            let Some(compute) = compute else {
                // A plain value has nothing to run.
                if node.state != NodeState::Computing {
                    node.state = NodeState::Clean;
                }
                return Ran::Nothing;
            };
            node.state = NodeState::Computing;
            node.turns.set_looped(false);
            node.flags.set(Flags::PENDING, false);
            node.flags.set(Flags::RECHECK, false);
            node.flags.set(Flags::HELD, false);
            // A node run by a check below its queue entry: the run is what
            // the entry was waiting for. Left there, the first flush of a
            // write the run makes would find it computing and run it again.
            node.flags.set(Flags::QUEUED, false);
            match compute {
                Compute::Binding(_) => i.stats.evaluations += 1,
                Compute::Effect(_) => i.stats.effect_runs += 1,
            }
            // Also a lazy run, pulled by a reader, marks the flush it ran in
            // (`ran_this_flush`); the re-run cap counts from it as before.
            if node.run_epoch != i.flush_epoch {
                node.run_epoch = i.flush_epoch;
                node.runs = 0;
                node.turns.restart();
            }
            i.tick += 1;
            let reads = i.read_pool.pop().unwrap_or_default();
            i.frames.push(Frame {
                node: Some(n),
                stamp: i.tick,
                reads,
                cut_short: false,
            });
            i.eval_stack.push(n);
            (compute, node.binding_gen)
        };
        let aside = WalksAside::new(self);
        let mut guard = ComputeGuard {
            graph: self,
            node: n,
            gen_,
            compute: Some(compute),
        };
        let value = match guard.compute.as_mut() {
            Some(Compute::Binding(f)) => Some(f(self)),
            Some(Compute::Effect(f)) => {
                f(self);
                None
            }
            None => None,
        };
        let compute = guard.compute.take();
        // It returned: there is nothing left to unwind.
        core::mem::forget(guard);
        let replaced = self.finish(n, gen_, compute, value, true);
        drop(aside);
        match replaced {
            true => Ran::Replaced,
            false => Ran::Done,
        }
    }

    /// Runs `f` when the node that is computing now has its value: at
    /// once when none is. For what a binding's evaluation sets off but may
    /// not do itself, a write to its own property above all; the property
    /// then has the binding's value before the statement that changed the
    /// binding's input returns, and `f` has run too.
    pub fn after_evaluation(&self, f: impl FnOnce() + 'static) {
        let running = self.inner.borrow().eval_stack.last().copied();
        match running {
            Some(n) => {
                let mut i = self.inner.borrow_mut();
                i.after.push((Until::Valued(n), Box::new(f)));
            }
            None => f(),
        }
    }

    /// What waited for `n`, in the order it was put off, then what waited
    /// for a flush where none is to come. Whatever is left when nothing
    /// computes goes too (the node it waited for unwound).
    fn run_after(&self, n: NodeId) {
        if self.inner.borrow().after.is_empty() {
            return;
        }
        self.run_valued(n);
        // What is queued with no flush under way, one that unwound left:
        // the next has it.
        let to_come = {
            let i = self.inner.borrow();
            i.flush_depth > 0 || i.batch_depth > 0 || !i.all_told()
        };
        if !to_come {
            self.run_after_flush(1);
        }
    }

    fn run_valued(&self, n: NodeId) {
        let due: Vec<Box<dyn FnOnce()>> = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let all = i.eval_stack.is_empty();
            let is_due = |(until, _): &(Until, _)| match *until {
                Until::Valued(id) => all || id == n,
                Until::Flushed { .. } => false,
            };
            if !i.after.iter().any(is_due) {
                return;
            }
            let (due, rest) = core::mem::take(&mut i.after).into_iter().partition(is_due);
            i.after = rest;
            due.into_iter().map(|(_, f)| f).collect()
        };
        for f in due {
            f();
        }
    }

    /// Breaks the dependency cycle `finish` found through `n`.
    ///
    /// Qt re-evaluates the bindings a change reaches before the write
    /// returns, and stops with its "Binding loop detected" warning when the
    /// change arrives back at the binding that started it. This does the
    /// same: the rest of the cycle is brought up to date once against `n`'s
    /// new value, and the mark that would make `n` run again is dropped.
    /// Without it the members would re-dirty each other on every read (or
    /// up to the re-run cap in eager mode) and never agree.
    ///
    /// The mark that came back only says the change may travel round. Qt
    /// warns when it does: when a member gives a new value and so the
    /// binding is asked to run again. A cycle whose members settle on the
    /// values they had (two views that follow each other's current index)
    /// is no loop, and is not reported.
    fn settle(&self, n: NodeId) {
        let (sources, cycle, next) = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let Some(node) = i.nodes.get_mut(n) else {
                return;
            };
            if !node.flags.has(Flags::CYCLIC) {
                return;
            }
            node.flags.set(Flags::CYCLIC, false);
            let placed = matches!(&node.kind, Kind::Property(p) if p.placed);
            let sources: SmallVec<[NodeId; 4]> = node.sources.iter().map(|e| e.node).collect();
            // Found now, while the members the change went through are
            // still marked.
            let cycle = i.find_cycle(n);
            if placed && let Some(next) = i.next_binding(&cycle) {
                if i.passed_on.contains(&next) {
                    // Another member of the loop passed it on already; the
                    // update it started brings this one up to date too.
                    return;
                }
                i.passed_on.push(next);
                (sources, cycle, Some(next))
            } else {
                i.nodes[n].flags.set(Flags::SETTLING, true);
                (sources, cycle, None)
            }
        };
        if let Some(next) = next {
            let _passed = PassedOn(self, next);
            // The change goes on to the next binding, which runs once more
            // against the placed value. Its own change need not find its
            // way back as a mark (members already marked pass none on), so
            // the loop is ended there as if it had closed there: it keeps
            // the value it now has and the rest, `n` with them, follow it.
            self.update(next);
            let settle = {
                let mut g = self.inner.borrow_mut();
                match g.nodes.get_mut(next) {
                    Some(node) if !node.flags.has(Flags::SETTLING) => {
                        node.flags.set(Flags::CYCLIC, false);
                        node.flags.set(Flags::SETTLING, true);
                        true
                    }
                    // Its run closed the loop itself and is settling it.
                    _ => false,
                }
            };
            if settle {
                let at = cycle.iter().position(|&m| m == next).unwrap_or(0);
                let mut cycle = cycle;
                cycle.rotate_left(at);
                // Pulled in the order the change travels: a lazy graph
                // marks only the direct readers of a change, so the
                // members further on are not known to be stale until the
                // one before them has run.
                let members = cycle.iter().skip(1).rev().copied().collect();
                self.settle_members(next, members, cycle);
            }
            self.update(n);
            return;
        }
        // Every path from `n` back to itself ends in one of its sources,
        // so pulling those evaluates exactly the members of its cycles.
        self.settle_members(n, sources, cycle);
    }

    /// The rest of [`Graph::settle`] for `n`, already marked settling:
    /// brings the members of its cycle up to date against its value by
    /// pulling `pull` in order, and reports the loop if its change came
    /// back.
    fn settle_members(&self, n: NodeId, pull: SmallVec<[NodeId; 4]>, cycle: Vec<NodeId>) {
        let mut guard = SettleGuard {
            graph: self,
            node: n,
            keep: false,
        };
        for m in pull {
            self.update(m);
        }
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        if i.walks > 0 {
            // A walk that is still open ran `n`: members it is walking
            // through count as unchanged to the pull above, and the walk
            // brings them up to date itself once `n` is done. Qt's binding
            // stays in its update until its change has spread, so their
            // new values still find `n` settling and end the loop there.
            let depth = i.eval_stack.len();
            i.settling.push((depth, n, cycle));
            guard.keep = true;
            return;
        }
        if let Some(node) = i.nodes.get_mut(n)
            && node.flags.take(Flags::CAME_BACK)
        {
            node.turns.set_looped(true);
            i.emit(Diagnostic::BindingLoop { node: n, cycle });
        }
    }

    /// Ends the settling of the bindings the walk that just closed ran
    /// (`settle`), and reports each whose change came back as a change.
    fn end_settling(&self) {
        let mut g = self.inner.borrow_mut();
        let i = &mut *g;
        let depth = i.eval_stack.len();
        let mut k = 0;
        while k < i.settling.len() {
            if i.settling[k].0 < depth {
                k += 1;
                continue;
            }
            let (_, n, cycle) = i.settling.remove(k);
            if let Some(node) = i.nodes.get_mut(n) {
                node.flags.set(Flags::SETTLING, false);
                if node.flags.take(Flags::CAME_BACK) {
                    node.turns.set_looped(true);
                    i.emit(Diagnostic::BindingLoop { node: n, cycle });
                }
            }
        }
    }

    /// Hands a binding this flush holds ([`Inner::end_loop`]) to the walk
    /// the flush is, which ends its settling and reports the loop if its
    /// change came back. Whether there was one.
    fn end_held(&self) -> bool {
        let (n, cycle, sources) = {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let depth = i.flush_depth;
            let Some(held) = i.trace.as_mut().and_then(|t| t.let_go(depth)) else {
                return false;
            };
            let sources: SmallVec<[NodeId; 4]> = match i.nodes.get_mut(held.node) {
                // What only may have changed is worked out while the
                // binding still holds, as when a handler's hold ends.
                Some(node) => {
                    if node.flags.take(Flags::MISSED) {
                        node.sources.iter().map(|e| e.node).collect()
                    } else {
                        SmallVec::new()
                    }
                }
                None => return true,
            };
            (held.node, held.cycle, sources)
        };
        self.settle_members(n, sources, cycle);
        true
    }

    /// Ends a run of `n`, which returned if `ok` and else unwinds. Whether
    /// the binding was given another meanwhile that is still to run.
    fn finish(
        &self,
        n: NodeId,
        gen_: u32,
        compute: Option<Compute<V>>,
        value: Option<V>,
        ok: bool,
    ) -> bool {
        let mut leftover = None;
        let mut leftover_value = None;
        let mut replaced = false;
        {
            let mut g = self.inner.borrow_mut();
            let i = &mut *g;
            let frame = i.frames.pop();
            debug_assert!(frame.as_ref().is_some_and(|f| f.node == Some(n)));
            if let Some(f) = &frame {
                unhide(&mut i.nodes, &mut i.hidden, &i.frames, f.stamp);
            }
            i.eval_stack.pop();
            let stamp = frame.as_ref().map_or(0, |f| f.stamp);
            let cut_short = frame.as_ref().is_some_and(|f| f.cut_short);
            let mut reads = frame.map(|f| f.reads).unwrap_or_default();
            let current = i.nodes.get(n).is_some_and(|node| node.binding_gen == gen_);
            if !current {
                // Disposed, or the binding was replaced while it ran: the
                // result is obsolete and the closure is not reinstalled.
                leftover = compute;
                leftover_value = value;
                if let Some(node) = i.nodes.get_mut(n) {
                    node.flags.forget_run();
                    // One that is held is clean, and one that ran inside
                    // this run is too.
                    replaced = node.state == NodeState::Dirty
                        && matches!(
                            &node.kind,
                            Kind::Property(p)
                                if matches!(p.top().content, Content::Binding(Some(_)))
                        );
                }
            } else {
                let node = &mut i.nodes[n];
                match (&mut node.kind, compute) {
                    (Kind::Property(p), Some(Compute::Binding(f))) => {
                        if let Content::Binding(slot) = &mut p.top_mut().content {
                            *slot = Some(f);
                        }
                    }
                    (
                        Kind::Effect(slot) | Kind::Told { run: slot, .. },
                        Some(Compute::Effect(f)),
                    ) => *slot = Some(f),
                    (_, other) => leftover = other,
                }
                if ok {
                    if cut_short {
                        let node = &i.nodes[n];
                        reads.extend(node.sources.iter().map(|e| e.node));
                        let from = if node.done_stamp != 0 {
                            node.done_stamp
                        } else {
                            stamp
                        };
                        i.kept.insert_absent(n, from);
                    } else if !i.kept.is_empty() {
                        i.kept.remove(n);
                    }
                    i.diff_sources(n, &reads);
                    i.nodes[n].done_stamp = stamp;
                    let node = &mut i.nodes[n];
                    node.state = NodeState::Clean;
                    let self_read = node.flags.take(Flags::SELF_READ);
                    let wrote_back =
                        !node.flags.has(Flags::SETTLING) && node.flags.take(Flags::CAME_BACK);
                    if let Some(v) = value {
                        if let Kind::Property(p) = &mut node.kind {
                            p.animated = false;
                        }
                        // Only the announcement of a binding's own result
                        // can close a cycle; marks sent for other reasons
                        // (writes, `notify`) have no origin.
                        i.wave_origin = Some(n);
                        let changed = i.set_value(n, v);
                        i.wave_origin = None;
                        i.nodes[n].turns.ran();
                        // A self-read leaves no edge, so no mark returns;
                        // a change of what it read is its change coming
                        // back.
                        if changed && self_read {
                            i.nodes[n].flags.set(Flags::CYCLIC, true);
                            i.nodes[n].flags.set(Flags::CAME_BACK, true);
                        }
                    }
                    // Qt stops there, with the binding's result standing
                    // and the write it made kept, and warns.
                    if wrote_back {
                        i.emit(Diagnostic::BindingLoop {
                            node: n,
                            cycle: vec![n],
                        });
                    }
                    let recheck = i.nodes[n].flags.take(Flags::RECHECK);
                    if i.nodes[n].flags.has(Flags::PENDING) {
                        // It runs again anyway; that run settles the cycle
                        // if its result still travels round.
                        i.nodes[n].flags.set(Flags::PENDING, false);
                        i.nodes[n].flags.set(Flags::CYCLIC, false);
                        i.redirty(n);
                    } else if recheck {
                        // Its new edges are in place: the check walks them.
                        let all = i.options.eager;
                        let node = &mut i.nodes[n];
                        node.state = NodeState::Check;
                        if node.is_eager(all) {
                            enqueue(&mut i.queues, n, node);
                        }
                        i.waiting_again(n);
                    }
                } else {
                    // Panicked: keep the old edges so the node still hears
                    // about changes. A binding retries on its next read; an
                    // effect waits for its next change rather than looping.
                    let node = &mut i.nodes[n];
                    node.flags.set(Flags::PENDING, false);
                    node.flags.set(Flags::RECHECK, false);
                    node.flags.forget_run();
                    if matches!(node.kind, Kind::Effect(_) | Kind::Told { .. }) {
                        node.state = NodeState::Clean;
                    } else {
                        node.state = NodeState::Dirty;
                        i.waiting_again(n);
                        i.mark_observers(n, NodeState::Check);
                    }
                }
            }
            reads.clear();
            i.read_pool.push(reads);
        }
        drop(leftover);
        drop(leftover_value);
        replaced
    }
}

/// Mark stamp meaning "the sender is gone or unknown": a computing receiver
/// must assume it read stale data.
const ALWAYS_STALE: u64 = u64::MAX;

/// Where in `cycle` ([`Trace::round`]: each follows the next) the change that
/// goes round came in, among the bindings that may end it (`ends`), and
/// whether held now that one keeps what the change gave it. `n` is the node
/// about to run.
///
/// Qt stops at the binding the change came in at, as soon as it is back
/// there: that binding is still in its update, keeps what it gave, and the
/// rest follow it. Here the change goes round many times before the loop is
/// known to be one, so what came first is found by who is ahead: the bindings
/// from the one it came in at to where the change is now have turned once
/// more than the ones it has yet to come to, and when all are as far on, it
/// comes to that one next. A loop mostly goes back and forth between two
/// values, for what its first gives makes it give the other; held after an
/// odd turn, it keeps the first.
fn entered<V>(
    nodes: &Slots<NodeId, Node<V>>,
    cycle: &[NodeId],
    n: NodeId,
    ends: impl Fn(NodeId) -> bool,
) -> (usize, bool) {
    let len = cycle.len();
    // The way the change goes on from `at`, which comes last.
    let after = |at: usize| (0..len).map(move |k| (at + len - 1 - k) % len);
    let dirty = |at: &usize| {
        nodes
            .get(cycle[*at])
            .is_some_and(|node| node.state == NodeState::Dirty)
    };
    // A dirty one turns as it runs. One that only waits on it has no turn
    // yet, for it may give what it gave.
    let turns = |at: usize| {
        nodes
            .get(cycle[at])
            .map_or(0, |node| node.turns.with(dirty(&at)))
    };
    let runs = cycle.iter().position(|m| *m == n).unwrap_or(0);
    let now = after(runs).rfind(dirty).unwrap_or(runs);
    let mut first: Option<(usize, u8)> = None;
    for at in after(now).filter(|at| ends(cycle[*at])) {
        let turns = turns(at);
        if first.is_none_or(|(_, most)| Turns::ahead(turns, most)) {
            first = Some((at, turns));
        }
    }
    // Held, it takes no more marks, but one that is dirty still runs.
    first.map_or((0, false), |(at, turns)| (at, turns % 2 == 1))
}

/// [`Inner::record_read`] of a node already in hand.
fn record_read_of<V>(
    n: NodeId,
    node: &mut Node<V>,
    frames: &mut [Frame],
    hidden: &mut SmallVec<[Hidden; 4]>,
    stats: &mut Stats,
) {
    let Some((frame, outer)) = frames.split_last_mut() else {
        return;
    };
    match frame.node {
        None => {}
        Some(owner) if owner == n => node.flags.set(Flags::SELF_READ, true),
        Some(_) if node.read_stamp != frame.stamp => {
            // A later stamp is a run nested in this one, which has ended.
            if node.read_stamp < frame.stamp {
                hide(hidden, outer, n, node.read_stamp, frame.stamp);
            }
            node.read_stamp = frame.stamp;
            frame.reads.push(n);
            stats.reads += 1;
        }
        Some(_) => {}
    }
}

/// Which nodes a disposal in one pass takes.
#[derive(Clone, Copy)]
enum Going<'a> {
    /// All of a scope's.
    Scope(ScopeId),
    /// These, once each.
    These(&'a [NodeId]),
}

/// Removes `src.observers[at]` and repairs the back-index of the entry that
/// the swap moved into its place. Returns the removed entry. The mirror
/// entry in the observer's `sources` is the caller's to remove.
fn drop_observer_slot<V>(nodes: &mut Slots<NodeId, Node<V>>, src: NodeId, at: u32) -> Option<Edge> {
    let list = &mut nodes.get_mut(src)?.observers;
    if at as usize >= list.len() {
        debug_assert!(false, "observer slot out of range");
        return None;
    }
    let removed = list.swap_remove(at as usize);
    let moved = list.get(at as usize).copied();
    if let Some(m) = moved
        && let Some(entry) = nodes
            .get_mut(m.node)
            .and_then(|o| o.sources.get_mut(m.back as usize))
    {
        entry.back = at;
    }
    Some(removed)
}

/// The mirror of [`drop_observer_slot`] for `obs.sources[at]`.
fn drop_source_slot<V>(nodes: &mut Slots<NodeId, Node<V>>, obs: NodeId, at: u32) -> Option<Edge> {
    let list = &mut nodes.get_mut(obs)?.sources;
    if at as usize >= list.len() {
        debug_assert!(false, "source slot out of range");
        return None;
    }
    let removed = list.swap_remove(at as usize);
    let moved = list.get(at as usize).copied();
    if let Some(m) = moved
        && let Some(entry) = nodes
            .get_mut(m.node)
            .and_then(|s| s.observers.get_mut(m.back as usize))
    {
        entry.back = at;
    }
    Some(removed)
}

type Entry = (u32, u64, NodeId);

/// The bit of an effect's height that queues it behind every root without
/// it ([`Graph::watch_behind`]). Heights stay far below it; an effect is
/// nothing's source, so no other height is made from it.
const BEHIND: u32 = 1 << 31;

/// The roots waiting on one flush level, smallest (height, creation) first.
///
/// They nearly always come in that order: the effects of a frame's writes
/// are at one height and were made in the order they are written in. Those
/// queue up in `run` and leave from its front at no cost; a heap of the
/// same, sifted on every pop, was most of what queuing an effect cost. One
/// that comes out of order goes to `rest`, and the smaller of the two
/// fronts leaves first.
#[derive(Default)]
struct Queue {
    /// Ascending.
    run: VecDeque<Entry>,
    rest: BinaryHeap<Reverse<Entry>>,
}

impl Queue {
    fn new() -> Self {
        Self::default()
    }

    fn is_empty(&self) -> bool {
        self.run.is_empty() && self.rest.is_empty()
    }

    fn push(&mut self, e: Entry) {
        if self.run.back().is_none_or(|last| *last <= e) {
            self.run.push_back(e);
        } else {
            self.rest.push(Reverse(e));
        }
    }

    fn pop(&mut self) -> Option<Entry> {
        match (self.run.front(), self.rest.peek()) {
            (Some(a), Some(Reverse(b))) if b < a => self.rest.pop().map(|Reverse(e)| e),
            (Some(_), _) => self.run.pop_front(),
            (None, _) => self.rest.pop().map(|Reverse(e)| e),
        }
    }

    fn drain(self) -> impl Iterator<Item = Entry> {
        self.run
            .into_iter()
            .chain(self.rest.into_iter().map(|Reverse(e)| e))
    }
}

/// How deep flushes nest before an effect's writes flush only what they
/// queued (`Inner::queues`).
const SHARED_FLUSH_DEPTH: u32 = 8;

/// Puts a noted `node` (`n`) in `noted`, once until it is told. One that
/// waits already stays where it is: a change that lifts it did so where it
/// met it ([`Inner::propagate`]).
fn note<V>(noted: &mut Waiting, n: NodeId, node: &mut Node<V>) {
    // Only a property is noted ([`Graph::set_noted`]).
    let Kind::Property(p) = &mut node.kind else {
        return;
    };
    if node.flags.has(Flags::NOTED) && !node.flags.has(Flags::NOTE_DUE) {
        node.flags.set(Flags::NOTE_DUE, true);
        p.noted_at = noted.push(n);
    }
}

/// Whether a run still going that is not `n`'s own read `n` (last read in
/// a run stamped `read_stamp`). It has no edge to `n` until it finishes.
/// From the runs' own reads, which say what [`runs_holding`] says, at the
/// cost of a scan: for a caller that asks once, not for every mark.
fn read_by_a_run(frames: &[Frame], n: NodeId, read_stamp: u64) -> bool {
    frames
        .iter()
        .any(|f| f.node.is_some_and(|r| r != n) && (f.stamp == read_stamp || f.reads.contains(&n)))
}

/// The tracked run with stamp `s`, if it is going. Tracked runs start in
/// stamp order (an untracked frame has 0): a stamp from before the
/// outermost, as most are, is none at once, and the walk in from the
/// innermost stops at the first older run.
fn running(frames: &[Frame], s: u64) -> Option<&Frame> {
    if s == 0 || s < frames.iter().find(|f| f.node.is_some())?.stamp {
        return None;
    }
    let f = frames
        .iter()
        .rev()
        .filter(|f| f.node.is_some())
        .find(|f| f.stamp <= s)?;
    (f.stamp == s).then_some(f)
}

/// The runs still going, other than `n`'s own, that read `n`, each with
/// its stamp: the one `read_stamp` names, and those another run hid
/// ([`Hidden`]). A first read gives no edge to `n` until the run finishes.
fn runs_holding<'a>(
    frames: &'a [Frame],
    hidden: &'a [Hidden],
    n: NodeId,
    read_stamp: u64,
) -> impl Iterator<Item = (NodeId, u64)> + 'a {
    let hid = hidden
        .iter()
        .filter(move |h| h.node == n)
        .map(|h| (h.stamp, true));
    core::iter::once((read_stamp, false))
        .chain(hid)
        .filter_map(move |(s, was_hidden)| {
            let f = running(frames, s)?;
            // The table says no more than the run's own reads do.
            debug_assert!(!was_hidden || f.reads.contains(&n));
            Some((f.node.filter(|r| *r != n)?, s))
        })
}

/// Puts on `stack`, as `st`, the runs still going that hold `n` (last
/// read under `stamp`) and that its observers, which `stack` has already,
/// leave out: one with no edge to it yet, and one another run hid, under
/// its own stamp.
fn push_holders(
    frames: &[Frame],
    hidden: &[Hidden],
    n: NodeId,
    stamp: u64,
    observers: &[Edge],
    st: NodeState,
    stack: &mut Vec<(NodeId, NodeState, u64)>,
) {
    for (r, at) in runs_holding(frames, hidden, n, stamp) {
        if at != stamp || !observers.iter().any(|o| o.node == r) {
            stack.push((r, st, at));
        }
    }
}

/// `n` was last read under `old` and is now read under `by`: if a run
/// still going has `old`, it holds `n` and is hidden while `by` does.
fn hide(hidden: &mut SmallVec<[Hidden; 4]>, frames: &[Frame], n: NodeId, old: u64, by: u64) {
    if old != by
        && running(frames, old).is_some()
        && !hidden.iter().any(|h| h.node == n && h.stamp == old)
    {
        hidden.push(Hidden {
            node: n,
            stamp: old,
            by,
        });
    }
}

/// The run stamped `by` ended. What it hid is named again, if that run
/// is still going and no other run going is named; if one is, it hides
/// it now. What hid `by` hides nothing any more. An untracked frame hides
/// nothing.
fn unhide<V>(
    nodes: &mut Slots<NodeId, Node<V>>,
    hidden: &mut SmallVec<[Hidden; 4]>,
    frames: &[Frame],
    by: u64,
) {
    if by == 0 || hidden.is_empty() {
        return;
    }
    if frames.is_empty() {
        hidden.clear();
        return;
    }
    let mut k = hidden.len();
    while k > 0 {
        k -= 1;
        let h = hidden[k];
        // A run that hid nothing more once the run it hid ended.
        if h.stamp == by {
            hidden.remove(k);
            continue;
        }
        if h.by != by {
            continue;
        }
        let Some(node) = nodes
            .get_mut(h.node)
            .filter(|_| running(frames, h.stamp).is_some())
        else {
            hidden.remove(k);
            continue;
        };
        let now = node.read_stamp;
        if now != h.stamp && running(frames, now).is_some() {
            hidden[k].by = now;
        } else {
            node.read_stamp = h.stamp;
            hidden.remove(k);
        }
    }
}

/// Lifts ([`lift`]) what of `node` (`n`) waits to be told, its hook or,
/// for a [`Kind::Told`] node, its telling. Whether it has either.
fn lift_own<V>(told: &mut Waiting, noted: &mut Waiting, n: NodeId, node: &mut Node<V>) -> bool {
    match &mut node.kind {
        Kind::Property(p) if node.flags.has(Flags::NOTE_DUE) => lift(noted, n, &mut p.noted_at),
        Kind::Told { due: Some(at), .. } => lift(told, n, at),
        _ => return false,
    }
    true
}

/// Whether `change` is one an own queue waits on ([`Graph::own_queue`]).
fn waits_on(waiting: &[(Change, Change)], change: Change) -> bool {
    waiting
        .iter()
        .any(|&(since, until)| since < change && change <= until)
}

/// What a change [`Inner::begin_change`] stamped does to what a change an
/// own queue waits on left.
#[derive(Clone, Copy)]
struct Reach {
    /// It lifts the hooks and told effects it reaches that wait below the
    /// queue's floors ([`lift_own`]).
    lifting: bool,
    /// The bindings it reaches that a change the queue waits on marked
    /// are its own ([`Inner::restamp_behind`]).
    restamping: bool,
    /// The queue waits on it: what it marks waits behind whatever a
    /// restamp walk went past ([`Inner::restamp_behind`]).
    waited_on: bool,
}

/// Moves `n`, waiting in `list` at `at` below the floor for the level
/// under an own queue, to its top. A change made inside the queue reached
/// it, and its watchers move into the queue with that change: told below,
/// it would be told after they run, and they would read what it keeps up
/// to date as it was. The entry it leaves is a dead id, skipped when it
/// comes up, so it is told once and the floors below stay where they are.
/// Nothing below a floor is taken off its list while the floor stands, so
/// `at` still holds `n`: lifting each costs one step, however many wait.
fn lift(list: &mut Waiting, n: NodeId, at: &mut u32) {
    let i = *at as usize;
    if i < list.floor.len.min(list.ids.len()) {
        debug_assert_eq!(list.ids[i], n, "a waiting hook's entry moved");
        list.ids[i] = NodeId::default();
        list.dead += 1;
        list.floor.below = list.floor.below.saturating_sub(1);
        *at = list.push(n);
    }
}

/// Queues `n` on the innermost flush level. A node already waiting on an
/// outer level moves in; its old entry is skipped when it comes up, as it
/// is no longer queued there.
fn enqueue<V>(queues: &mut [Queue], n: NodeId, node: &mut Node<V>) {
    let top = queues.len().saturating_sub(1);
    if node.flags.has(Flags::DEFERRED)
        || (node.flags.has(Flags::QUEUED) && node.queued_level as usize >= top)
    {
        return;
    }
    node.flags.set(Flags::QUEUED, true);
    node.queued_level = top as u16;
    queues[top].push((node.height, node.seq, n));
}

impl<V: Clone + 'static> Inner<V> {
    /// A binding that writes `n` is side-effecting: laziness would make the
    /// side effect depend on who reads it, so it becomes a root.
    #[inline]
    fn writer_becomes_eager(&mut self, n: NodeId) {
        if let Some(&running) = self.eval_stack.last()
            && running != n
            && let Some(r) = self.nodes.get_mut(running)
            && matches!(r.kind, Kind::Property(_))
        {
            r.flags.set(Flags::EAGER, true);
        }
    }

    /// Keeps an empty node list for a scope to come. Lists past a few
    /// hundred nodes, and lists past what a churning view needs, are freed.
    fn give_back_node_list(&mut self, list: Vec<NodeId>) {
        debug_assert!(list.is_empty());
        if list.capacity() > 0 && list.capacity() <= 256 && self.node_lists.len() < 256 {
            self.node_lists.push(list);
        }
    }

    fn insert_node(
        &mut self,
        scope: ScopeId,
        kind: Kind<V>,
        value: Option<V>,
        state: NodeState,
    ) -> Result<NodeId, ReactiveError> {
        if !self.scopes.contains_key(scope) {
            return Err(ReactiveError::DeadScope(scope));
        }
        self.seq += 1;
        let n = self.nodes.insert(Node {
            kind,
            value,
            state,
            queued_level: 0,
            flags: Flags::default(),
            height: 0,
            seq: self.seq,
            scope,
            sources: Edges::new(),
            observers: Edges::new(),
            mark: 0,
            scratch: 0,
            read_stamp: 0,
            done_stamp: 0,
            runs: 0,
            run_epoch: 0,
            binding_gen: 0,
            marked_by: 0,
            note_holds: 0,
            turns: Turns::default(),
        });
        room::push(&mut self.scopes[scope].nodes, n);
        Ok(n)
    }

    /// Whether a flush would find nothing to run.
    fn all_told(&self) -> bool {
        self.queues.last().is_none_or(Queue::is_empty)
            && self.told.is_empty()
            && self.noted.is_empty()
    }

    /// Whether a binding is computing, be it one that waits for what runs
    /// inside it.
    fn binding_computes(&self) -> bool {
        let is_binding = |n: &NodeId| {
            let node = self.nodes.get(*n);
            node.is_some_and(|n| matches!(n.kind, Kind::Property(_)))
        };
        self.eval_stack.iter().any(is_binding)
    }

    /// The lowest queue that has an effect still to hear of the binding
    /// that is computing, through other bindings too: `top`, the one that
    /// is filled now, when no lower one has any.
    fn listeners_level(&self, top: usize) -> usize {
        let mut level = top;
        // All there is to find is on the one level.
        if top == 0 {
            return level;
        }
        let mut next: Vec<NodeId> = self.eval_stack.last().copied().into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(n) = next.pop() {
            for edge in self.nodes.get(n).into_iter().flat_map(|n| &n.observers) {
                // What the change did not reach, or has heard, passes
                // nothing on.
                let Some(node) = self.nodes.get(edge.node) else {
                    continue;
                };
                if node.state == NodeState::Clean || !seen.insert(edge.node) {
                    continue;
                }
                if node.flags.has(Flags::QUEUED) {
                    level = level.min(node.queued_level as usize);
                }
                next.push(edge.node);
            }
        }
        level
    }

    /// A new effect that runs `f` when `target` changes, in `state`.
    fn link_watch(
        &mut self,
        scope: ScopeId,
        target: NodeId,
        f: EffectFn<V>,
        behind: bool,
        state: NodeState,
    ) -> Result<NodeId, ReactiveError> {
        let n = self.insert_node(scope, Kind::Effect(Some(f)), None, state)?;
        let h = self.nodes[target].height;
        // `n` is new, so the target is its only source: index 0.
        room::push_small(&mut self.nodes[target].observers, Edge { node: n, back: 0 });
        let at = self.nodes[target].observers.len() as u32 - 1;
        let node = &mut self.nodes[n];
        node.sources.push(Edge {
            node: target,
            back: at,
        });
        node.height = (h & !BEHIND) + 1;
        if behind {
            node.height |= BEHIND;
        }
        Ok(n)
    }

    /// Pops the next runnable root, parking frozen ones and enforcing the
    /// per-flush re-run cap.
    fn next_to_run(&mut self) -> Option<NodeId> {
        let level = self.queues.len() - 1;
        while let Some((_, _, n)) = self.queues[level].pop() {
            let Some(node) = self.nodes.get_mut(n) else {
                continue;
            };
            if !node.flags.has(Flags::QUEUED) || node.queued_level as usize != level {
                continue;
            }
            node.flags.set(Flags::QUEUED, false);
            if node.note_holds > 0 {
                continue;
            }
            match node.state {
                NodeState::Clean => continue,
                NodeState::Computing => {
                    node.flags.set(Flags::PENDING, true);
                    continue;
                }
                NodeState::Check | NodeState::Dirty => {}
            }
            if let Some(scope) = self.scopes.get_mut(node.scope)
                && scope.frozen
            {
                node.flags.set(Flags::DEFERRED, true);
                scope.deferred.push(n);
                continue;
            }
            if node.run_epoch != self.flush_epoch {
                node.run_epoch = self.flush_epoch;
                node.runs = 0;
                node.turns.restart();
            }
            node.runs = node.runs.saturating_add(1);
            let runs = node.runs;
            let cap = self.options.max_reruns_per_flush;
            if runs > cap - Trace::rounds(cap) && !self.may_rerun(n, runs) {
                continue;
            }
            return Some(n);
        }
        None
    }

    /// Whether `n`, near the re-run cap or past it with this its `runs`th
    /// run in the flush, still runs. From here on the flush keeps who
    /// writes what, and at the cap a loop through a binding ends there.
    #[cold]
    fn may_rerun(&mut self, n: NodeId, runs: u32) -> bool {
        let cap = self.options.max_reruns_per_flush;
        let more = self.trace.get_or_insert_default().more;
        let most = cap.saturating_add(more);
        // A second cap's worth at most: each binding held ends one loop,
        // and one of a nested flush may hold it only until its own end.
        if runs <= most || (runs != u32::MAX && more < cap && self.end_loop(n)) {
            return true;
        }
        if runs != u32::MAX && self.only_hears(n) {
            self.nodes[n].runs = runs - Trace::rounds(cap);
            return true;
        }
        let node = &mut self.nodes[n];
        // Leave it clean so later changes can still wake it.
        node.state = NodeState::Clean;
        // Out for the rest of the flush, also when another loop's end gives
        // the others more runs: it is reported once.
        node.runs = u32::MAX;
        if runs == u32::MAX {
            return false;
        }
        let changed = match &self.trace {
            Some(trace) => node
                .sources
                .iter()
                .map(|e| e.node)
                .filter(|s| trace.has_changed(*s))
                .collect(),
            None => Vec::new(),
        };
        self.emit(Diagnostic::RerunLimit {
            node: n,
            runs: most,
            changed,
        });
        false
    }

    /// Whether `n` is run again and again by a loop it is no part of, as a
    /// handler of a value that goes round is. It is not cut off: it would
    /// miss the value the loop ends at.
    fn only_hears(&mut self, n: NodeId) -> bool {
        let nodes = &self.nodes;
        self.trace.as_mut().is_some_and(|trace| {
            let sources = |m: NodeId| {
                nodes.get(m).map_or_else(Vec::new, |node| {
                    node.sources.iter().map(|e| e.node).collect()
                })
            };
            trace.round(n, sources, |_| true).is_none()
                && trace.hears_on(n, self.options.max_reruns_per_flush)
        })
    }

    /// Ends the loop that keeps running `n`, when an author's binding is on
    /// its way round: the one the change came in at ([`Inner::entered`]) is
    /// held until the flush is done, as one that settles is, and the rest of
    /// the loop has some runs more to follow the value it keeps. Whether
    /// there is one; it may take another run or two until it is held.
    fn end_loop(&mut self, n: NodeId) -> bool {
        let Some(trace) = self.trace.as_mut() else {
            return false;
        };
        let nodes = &self.nodes;
        let ends = |m: NodeId| {
            nodes.get(m).is_some_and(|node| {
                node.state != NodeState::Computing
                    && !node.flags.has(Flags::SETTLING)
                    && matches!(
                        &node.kind,
                        Kind::Property(p)
                            if p.is_bound()
                                && !p.placed
                                && p.top().from != BoundBy::Following
                    )
            })
        };
        let cycle = trace.round(
            n,
            |m| {
                nodes.get(m).map_or_else(Vec::new, |node| {
                    node.sources.iter().map(|e| e.node).collect()
                })
            },
            ends,
        );
        let Some(mut cycle) = cycle else {
            return false;
        };
        let (at, first_kept) = entered(nodes, &cycle, n, ends);
        if !first_kept && trace.wait() {
            return true;
        }
        cycle.rotate_left(at);
        // A member that runs now has this flush within its run, which goes
        // round again after it: the binding is held until all of them end.
        let depth = if cycle.iter().any(|m| {
            nodes
                .get(*m)
                .is_some_and(|node| node.state == NodeState::Computing)
        }) {
            1
        } else {
            self.flush_depth
        };
        cycle.retain(|m| {
            matches!(
                nodes.get(*m).map(|node| &node.kind),
                Some(Kind::Property(_))
            )
        });
        let held = cycle[0];
        trace.forget();
        trace.more += Trace::rounds(self.options.max_reruns_per_flush);
        trace.held.push(Held {
            depth,
            node: held,
            cycle,
        });
        let node = &mut self.nodes[held];
        node.flags.set(Flags::SETTLING, true);
        node.flags.set(Flags::CAME_BACK, false);
        node.flags.set(Flags::MISSED, false);
        true
    }

    fn emit(&mut self, d: Diagnostic) {
        if self.handler.is_none() && self.diagnostics.len() >= self.options.max_retained_diagnostics
        {
            self.dropped_diagnostics += 1;
            return;
        }
        self.diagnostics.push(d);
    }

    /// The first author's binding that the change of `cycle[0]` reaches
    /// on its way round `cycle` ([`Inner::find_cycle`]'s order is against
    /// the change's): where a loop through a placed property ends.
    fn next_binding(&self, cycle: &[NodeId]) -> Option<NodeId> {
        cycle.iter().skip(1).rev().copied().find(|&m| {
            matches!(
                self.nodes.get(m).map(|node| &node.kind),
                Some(Kind::Property(p)) if p.is_bound() && !p.placed
            )
        })
    }

    /// The bindings of an author's that `target`'s last change came through:
    /// its own, then those that lead to it and changed in the same change.
    /// One that this change reached and that gave what it gave before is
    /// none of them, nor is one that changed in another change of the same
    /// flush; and what lies behind a property the change was written to is
    /// not asked, for it has no binding. A value a type works out
    /// ([`Graph::bind_made`], [`Graph::mark_following`],
    /// [`Graph::set_placed`]) is gone past. With `under_way` the change is
    /// still being made: what the binding of `target` gave has not gone in.
    fn on_the_way_to(&mut self, target: NodeId, under_way: bool) -> SmallVec<[NodeId; 2]> {
        let mut found = SmallVec::new();
        let Some(node) = self.nodes.get(target) else {
            return found;
        };
        let Kind::Property(p) = &node.kind else {
            return found;
        };
        if !p.is_bound() {
            return found;
        }
        if p.top().from != BoundBy::Following {
            found.push(target);
        }
        if !under_way && !node.turns.changed() {
            return found;
        }
        let change = node.marked_by;
        self.tick += 1;
        let seen = self.tick;
        let mut next: SmallVec<[NodeId; 4]> = SmallVec::from_slice(&[target]);
        while let Some(n) = next.pop() {
            for at in 0..self.nodes[n].sources.len() {
                let src = self.nodes[n].sources[at].node;
                let Some(node) = self.nodes.get_mut(src) else {
                    continue;
                };
                let Kind::Property(p) = &node.kind else {
                    continue;
                };
                if node.mark == seen
                    || node.marked_by != change
                    || !node.turns.changed()
                    || !p.is_bound()
                {
                    continue;
                }
                node.mark = seen;
                if !p.placed && p.top().from == BoundBy::Author {
                    found.push(src);
                }
                next.push(src);
            }
        }
        found
    }

    /// The cycle through `n`: `n`, then one chain of sources that its
    /// change just dirtied and that leads back to it.
    fn find_cycle(&mut self, n: NodeId) -> Vec<NodeId> {
        self.tick += 1;
        let seen = self.tick;
        let mut cycle = vec![n];
        // (node, next source to try); the path is the stack.
        let mut stack: Vec<(NodeId, usize)> = vec![(n, 0)];
        self.nodes[n].mark = seen;
        'search: while let Some(&(top, idx)) = stack.last() {
            let Some(src) = self.nodes[top].sources.get(idx).map(|e| e.node) else {
                stack.pop();
                continue;
            };
            if let Some(e) = stack.last_mut() {
                e.1 += 1;
            }
            let Some(node) = self.nodes.get_mut(src) else {
                continue;
            };
            // The change only went through nodes it left non-clean.
            if node.mark == seen || node.state == NodeState::Clean {
                continue;
            }
            node.mark = seen;
            stack.push((src, 0));
            if node.sources.iter().any(|e| e.node == n) {
                cycle = stack.iter().map(|(id, _)| *id).collect();
                break 'search;
            }
        }
        cycle
    }

    /// Stores `v` if it differs and marks direct observers dirty. Returns
    /// whether it differed.
    fn set_value(&mut self, n: NodeId, v: V) -> bool {
        let eq = self.options.equals;
        let node = &mut self.nodes[n];
        if node.value.as_ref().is_some_and(|old| eq(old, &v)) {
            return false;
        }
        if let Some(j) = self.seldom.journal_mut() {
            j.keep(n, node.value.clone(), &v);
        }
        node.value = Some(v);
        self.stats.propagations += 1;
        self.mark_observers(n, NodeState::Dirty);
        true
    }

    /// After a change of the active layer: tells the observers of a
    /// property that was asked about ([`Graph::provenance_tracked`]) that
    /// another than the one who gave it what it `was` gives it now: set
    /// where it was not, or the other way round, and also the toolkit's
    /// value now the author's (`Host` to `Assigned`), which a reader may
    /// tell apart though the value is the same. A change of the value has
    /// told them already; telling twice costs nothing.
    fn tell_if_set(&mut self, n: NodeId, was: Option<Provenance>) {
        if self
            .nodes
            .get(n)
            .is_some_and(|node| node.flags.has(Flags::ASKED_IF_SET))
            && giver(provenance_in(self, n)) != giver(was)
        {
            self.mark_observers(n, NodeState::Dirty);
        }
    }

    /// The active layer is now a plain value: drop dependency edges.
    fn make_plain(&mut self, n: NodeId) {
        // Back-indices in the (detached) list are only touched through the
        // mirror entries, so draining it in any order is fine.
        let sources = core::mem::take(&mut self.nodes[n].sources);
        for e in &sources {
            drop_observer_slot(&mut self.nodes, e.node, e.back);
        }
        let node = &mut self.nodes[n];
        node.binding_gen = node.binding_gen.wrapping_add(1);
        // Its last run's reads are no longer its sources: what it read
        // without a node (`Graph::reader`) must not reach it either.
        node.done_stamp = 0;
        if !self.kept.is_empty() {
            self.kept.remove(n);
        }
        node.flags.set(Flags::HELD, false);
        node.height = 0;
        if node.state != NodeState::Computing {
            node.state = NodeState::Clean;
        } else {
            node.flags.set(Flags::PENDING, false);
        }
    }

    /// The active layer is now a (new) binding: re-run it, observers check.
    fn make_bound_dirty(&mut self, n: NodeId) {
        let all = self.options.eager;
        let in_batch = self.batch_depth + self.lifted > 0;
        let node = &mut self.nodes[n];
        node.binding_gen = node.binding_gen.wrapping_add(1);
        // One set aside in a batch is put on with the batch's others.
        node.turns
            .put_on(in_batch || node.flags.has(Flags::HELD) && node.turns.first());
        node.flags.set(Flags::HELD, false);
        node.state = NodeState::Dirty;
        node.flags.set(Flags::PENDING, false);
        // It may run inside the run of the one it replaces.
        node.flags.forget_run();
        if node.is_eager(all) {
            enqueue(&mut self.queues, n, node);
        }
        self.waiting_again(n);
        self.mark_observers(n, NodeState::Check);
        // What it gives is this change's, as what follows from it is.
        self.nodes[n].marked_by = self.marking;
    }

    /// The node was marked while it ran: it is dirty again.
    fn redirty(&mut self, n: NodeId) {
        let all = self.options.eager;
        let node = &mut self.nodes[n];
        node.state = NodeState::Dirty;
        if node.is_eager(all) {
            enqueue(&mut self.queues, n, node);
        }
        self.waiting_again(n);
        self.mark_observers(n, NodeState::Check);
    }

    fn is_current(&self, r: Reader) -> bool {
        let Some(node) = self.nodes.get(r.node) else {
            return false;
        };
        finished(&self.kept, r.node, node, r.run)
            || self
                .frames
                .iter()
                .rev()
                .find(|f| f.node == Some(r.node))
                .is_some_and(|f| f.stamp == r.run)
    }

    /// Records a read of `n` in the innermost tracking frame.
    fn record_read(&mut self, n: NodeId) {
        let Inner {
            nodes,
            frames,
            hidden,
            stats,
            ..
        } = self;
        record_read_of(n, &mut nodes[n], frames, hidden, stats);
    }

    /// Stamps the change about to spread, and says what it does to what
    /// a change an own queue waits on left ([`Reach`]). Every mark that
    /// enters the graph comes through here, a write, a disposal or a
    /// reader lost alike, so none spreads under the stamp of a change the
    /// queue waits on. `of` is the change a binding's new result belongs
    /// to; anything else is a change of its own, counted afresh, and so
    /// one no queue waits on. One made inside an own queue lifts what it
    /// reaches and makes the bindings it reaches read as they are; one the
    /// queue waits on leaves them, to be told when the queue drops; and
    /// with nothing waiting, no change looks at all.
    fn begin_change(&mut self, of: Option<Change>) -> Reach {
        let inside = match of {
            Some(change) => {
                self.marking = change;
                !waits_on(&self.waiting_changes, change)
            }
            None => {
                self.change += 1;
                self.marking = self.change;
                true
            }
        };
        Reach {
            lifting: inside && self.told.floor.below + self.noted.floor.below > 0,
            restamping: inside && !self.waiting_changes.is_empty(),
            waited_on: !inside,
        }
    }

    /// Gives what lies behind `from`, a node a change made inside an own
    /// queue reached and went no further from, that change's stamp, where
    /// a change the queue waits on reached it first: the change made
    /// inside reached it too, and in a handler ahead it reads as it is,
    /// as do the hooks it lifts. What a change the queue waits on reached
    /// and the one made inside did not keeps reading as it was. The walk
    /// goes everywhere the change would have, past a node that is clean or
    /// that a change that does not wait marked as well: a dependency
    /// adopted inside the queue puts a binding the queue waits on behind
    /// one marked before it opened. Each property is gone past once in an
    /// own queue ([`Past::RESTAMPED`]), so a cycle or a diamond ends,
    /// and a change that reaches it again walks nothing: behind it nothing
    /// waits, and only an edge, or a node a change the queue waits on
    /// marks again, brings anything that does ([`Inner::waiting_again`]).
    fn restamp_behind(&mut self, from: NodeId) {
        let mut stack = core::mem::take(&mut self.lift_stack);
        stack.push(from);
        while let Some(n) = stack.pop() {
            let Some(node) = self.nodes.get_mut(n) else {
                continue;
            };
            // `from`'s own was restamped where the change met it.
            if n != from {
                self.stats.restamp_steps += 1;
                if node.state != NodeState::Clean && waits_on(&self.waiting_changes, node.marked_by)
                {
                    node.marked_by = self.marking;
                }
            }
            let Kind::Property(p) = &mut node.kind else {
                continue;
            };
            if p.past.has(Past::RESTAMPED) {
                continue;
            }
            p.past.set(Past::RESTAMPED, true);
            self.restamp_walked.push(n);
            stack.extend(node.observers.iter().map(|o| o.node));
        }
        stack.clear();
        self.lift_stack = stack;
    }

    /// Lets [`Inner::restamp_behind`] go past every property again: what
    /// the queue waits on changed, or something behind a property it went
    /// past may wait on it now.
    fn forget_restamp_walks(&mut self) {
        for n in self.restamp_walked.drain(..) {
            if let Some(Node {
                kind: Kind::Property(p),
                ..
            }) = self.nodes.get_mut(n)
            {
                p.past.set(Past::RESTAMPED, false);
            }
        }
    }

    /// `n` became non-clean without a change marking it, under the stamp
    /// it had: if a change the queue waits on made that, it waits again,
    /// maybe behind a property a restamp walk went past.
    fn waiting_again(&mut self, n: NodeId) {
        if !self.restamp_walked.is_empty()
            && self
                .nodes
                .get(n)
                .is_some_and(|node| waits_on(&self.waiting_changes, node.marked_by))
        {
            self.forget_restamp_walks();
        }
    }

    /// Lifts ([`lift_own`]) what waits below the floors behind `from`, a
    /// node a lifting change reached and went no further from: what lies
    /// past is marked already, or is running. The change reaches what
    /// waits there all the same: a hook or a told effect left below would
    /// be told after the watchers the change runs inside the queue, and
    /// they would read what it keeps up to date as it was. Nothing is
    /// marked: the walk goes everywhere the change would have, whatever
    /// state each node is in. Each property is gone past once in an own
    /// queue ([`Past::LIFTED`]), so a cycle or a diamond ends, and a
    /// change that reaches it again walks nothing: nothing comes to wait
    /// below a floor while it stands, and what is past a property only
    /// grows with an edge, which forgets the walks ([`Inner::edge_added`]).
    /// Once nothing waits below the floors (`Floor::below`), none walks.
    fn lift_behind(&mut self, from: NodeId) {
        let mut stack = core::mem::take(&mut self.lift_stack);
        stack.push(from);
        while self.told.floor.below + self.noted.floor.below > 0
            && let Some(n) = stack.pop()
        {
            let Some(node) = self.nodes.get_mut(n) else {
                continue;
            };
            // `from`'s own was lifted where the change met it.
            if n != from {
                self.stats.lift_steps += 1;
                lift_own(&mut self.told, &mut self.noted, n, node);
            }
            let Kind::Property(p) = &mut node.kind else {
                continue;
            };
            if p.past.has(Past::LIFTED) {
                continue;
            }
            p.past.set(Past::LIFTED, true);
            self.lift_walked.push(n);
            stack.extend(node.observers.iter().map(|o| o.node));
        }
        stack.clear();
        self.lift_stack = stack;
    }

    /// Queues on the innermost flush level the effects behind `from` that
    /// wait on an outer one: a node a change reached and went no further
    /// from, as a change before it marked it already. The change is news
    /// to them all the same, and they run with its flush, as the ones it
    /// marks do (`propagate`). Left outside, an effect would run after the
    /// handler whose write reached it, and the handler would read what it
    /// keeps up to date as it was, where on Qt the write has run it. Only
    /// what the change would have gone through is gone past, and none of
    /// it when nothing waits outside. Each property is gone past once on
    /// a level ([`Past::PULLED_IN`]), as [`Inner::lift_behind`] goes past
    /// it once in an own queue: a handler that writes into one dirty
    /// region many times walks it once.
    fn pull_in_behind(&mut self, from: NodeId) {
        let top = self.queues.len() - 1;
        if self.queues[..top].iter().all(Queue::is_empty) {
            return;
        }
        let all = self.options.eager;
        let mut stack = core::mem::take(&mut self.lift_stack);
        stack.push(from);
        while let Some(n) = stack.pop() {
            let Some(node) = self.nodes.get_mut(n) else {
                continue;
            };
            if n != from {
                self.stats.pull_steps += 1;
            }
            // A change goes no further than a clean, a settling or a
            // running node: past the first it marks nothing, the second
            // drops it, the third runs again and marks what lies past
            // itself.
            if node.state == NodeState::Clean
                || node.state == NodeState::Computing
                || node.flags.has(Flags::SETTLING)
            {
                continue;
            }
            // `from` was queued where the change met it.
            if n != from && node.is_eager(all) && node.flags.has(Flags::QUEUED) {
                enqueue(&mut self.queues, n, node);
            }
            let Kind::Property(p) = &mut node.kind else {
                continue;
            };
            if p.past.has(Past::PULLED_IN) {
                continue;
            }
            p.past.set(Past::PULLED_IN, true);
            self.pull_walked.push(n);
            stack.extend(node.observers.iter().map(|o| o.node));
        }
        stack.clear();
        self.lift_stack = stack;
    }

    /// Lets [`Inner::pull_in_behind`] go past every property again: a
    /// flush level opened or closed, and what waited on the innermost one
    /// may wait outside the new one.
    fn forget_pull_walks(&mut self) {
        for n in self.pull_walked.drain(..) {
            if let Some(Node {
                kind: Kind::Property(p),
                ..
            }) = self.nodes.get_mut(n)
            {
                p.past.set(Past::PULLED_IN, false);
            }
        }
    }

    /// Lets [`Inner::lift_behind`] go past every property again: an own
    /// queue that opens or drops moves the floors, and what lay above the
    /// old ones may lie below the new.
    fn forget_lift_walks(&mut self) {
        for n in self.lift_walked.drain(..) {
            if let Some(Node {
                kind: Kind::Property(p),
                ..
            }) = self.nodes.get_mut(n)
            {
                p.past.set(Past::LIFTED, false);
            }
        }
    }

    /// An edge was made: what lies past its source, and what is past every
    /// property behind that, has grown, and a walk that went past them
    /// ([`Inner::lift_behind`], [`Inner::restamp_behind`]) did not see
    /// what grew.
    fn edge_added(&mut self) {
        if !self.lift_walked.is_empty() {
            self.forget_lift_walks();
        }
        if !self.restamp_walked.is_empty() {
            self.forget_restamp_walks();
        }
        if !self.pull_walked.is_empty() {
            self.forget_pull_walks();
        }
    }

    fn mark_observers(&mut self, n: NodeId, first: NodeState) {
        // A binding's new result is the change that made it dirty, still
        // spreading; anything else is a change of its own.
        let result = self.wave_origin == Some(n);
        let of = match self.nodes.get(n) {
            Some(node) if result => Some(node.marked_by),
            _ => None,
        };
        if first == NodeState::Dirty
            && let Some(trace) = self.trace.as_mut()
        {
            let by = match self.eval_stack.last() {
                Some(by) if !result => *by,
                _ => n,
            };
            trace.changed(n, by);
        }
        let reach = self.begin_change(of);
        let mut stack = core::mem::take(&mut self.mark_stack);
        if let Some(node) = self.nodes.get_mut(n) {
            // The node's own hook or telling comes along, as what the
            // change reaches does (`propagate`). A binding's result too: the
            // mark that made it dirty noted it, maybe below an own queue
            // that does not wait on that mark's change, and what the result
            // reaches is told inside it. Left below, the hook would be told
            // after the watchers it reaches there, which read the binding
            // as the hook does not yet keep it.
            if reach.lifting && lift_own(&mut self.told, &mut self.noted, n, node) {
                self.stats.lift_steps += 1;
            }
            if !result {
                // A binding rebound or run again inside the queue is this
                // change's, as what it reaches is (`propagate`): it comes
                // out of it, and its hook, lifted, reads it as it is.
                if reach.restamping
                    && node.state != NodeState::Clean
                    && waits_on(&self.waiting_changes, node.marked_by)
                {
                    node.marked_by = self.marking;
                }
                // A binding's own result was noted by the mark that made
                // it dirty, as a told effect is.
                note(&mut self.noted, n, node);
            } else {
                node.turns.turn();
            }
        }
        if let Some(node) = self.nodes.get(n) {
            let stamp = node.read_stamp;
            stack.extend(node.observers.iter().map(|o| (o.node, first, stamp)));
            // A run still going that read `n` for the first time has no
            // edge to it yet: a flush nested in that run (a write it
            // made) changed what it read, and only `finish` would have
            // linked it. It runs again. One that another run hid
            // (`hidden`), edge or none, would keep what it read with
            // nothing to run it again: it is told under its own stamp.
            push_holders(
                &self.frames,
                &self.hidden,
                n,
                stamp,
                &node.observers,
                first,
                &mut stack,
            );
        }
        // Passed on as it is: every write of a property comes here, most
        // with one observer, and the stack was taken out and put back
        // twice for it.
        self.propagate(&mut stack, reach);
        self.mark_stack = stack;
    }

    /// Spreads the marks a disposal or a reader lost left on `mark_stack`,
    /// as a change of its own. Dirty for direct observers, Check for
    /// everything downstream. A node that was already non-clean has
    /// already passed Check on.
    fn propagate_marks(&mut self) {
        if self.mark_stack.is_empty() {
            return;
        }
        let reach = self.begin_change(None);
        let mut stack = core::mem::take(&mut self.mark_stack);
        self.propagate(&mut stack, reach);
        self.mark_stack = stack;
    }

    /// [`Inner::propagate_marks`] of `stack`, taken out of `mark_stack`,
    /// for a change [`Inner::begin_change`] stamped. `reach` is what it
    /// said. Where the change meets what a change an own queue waits on
    /// left is here, at one place for every node it reaches, and at one
    /// more for every node it goes no further from ([`Inner::lift_behind`],
    /// [`Inner::restamp_behind`]).
    fn propagate(&mut self, stack: &mut Vec<(NodeId, NodeState, u64)>, reach: Reach) {
        let all = self.options.eager;
        // Stamps the nodes on a walk this pass carried a binding's result
        // through (below), so a cycle of them is passed once.
        self.tick += 1;
        let pass = self.tick;
        let mut waits_again = false;
        while let Some((m, st, from_stamp)) = stack.pop() {
            let Some(node) = self.nodes.get_mut(m) else {
                continue;
            };
            // Its hook or its telling, if it waits below an own queue,
            // comes along, whatever the node is doing; and, if a change
            // the queue waits on marked it, it is this change's now.
            if reach.lifting && lift_own(&mut self.told, &mut self.noted, m, node) {
                self.stats.lift_steps += 1;
            }
            if reach.restamping
                && node.state != NodeState::Clean
                && waits_on(&self.waiting_changes, node.marked_by)
            {
                node.marked_by = self.marking;
            }
            let passed_on = 'node: {
                if self.wave_origin == Some(m) {
                    // The node's own change came back: a dependency cycle.
                    // `settle` reports it and brings the members up to
                    // date. What lies past it is what this change marks.
                    node.flags.set(Flags::CYCLIC, true);
                    break 'node true;
                }
                if node.flags.has(Flags::SETTLING) {
                    // Its cycle is settling against the value it just
                    // produced. Running it again would be the loop; a
                    // source that changed says the change came back.
                    if st == NodeState::Dirty {
                        node.flags.set(Flags::CAME_BACK, true);
                    }
                    node.flags.set(Flags::MISSED, true);
                    break 'node false;
                }
                if node.turns.looped() && from_stamp == ALWAYS_STALE {
                    break 'node false;
                }
                if node.state == NodeState::Computing {
                    // Only news if the running node already read the
                    // sender in this run; otherwise it is about to read
                    // the fresh value.
                    let read = from_stamp == ALWAYS_STALE
                        || self
                            .frames
                            .iter()
                            .rev()
                            .find(|f| f.node == Some(m))
                            .is_some_and(|f| f.stamp == from_stamp);
                    if read {
                        let bound = matches!(&node.kind, Kind::Property(p) if p.is_bound());
                        if bound && from_stamp != ALWAYS_STALE {
                            node.flags.set(Flags::CAME_BACK, true);
                        } else if st == NodeState::Check
                            && from_stamp != ALWAYS_STALE
                            && matches!(node.kind, Kind::Effect(_))
                        {
                            node.flags.set(Flags::RECHECK, true);
                        } else {
                            node.flags.set(Flags::PENDING, true);
                        }
                    }
                    break 'node false;
                }
                if let Kind::Told { due, .. } = &mut node.kind
                    && node.state == NodeState::Clean
                    && node.done_stamp != 0
                    && from_stamp != ALWAYS_STALE
                    && !self.scopes.get(node.scope).is_some_and(|s| s.frozen)
                {
                    // Its sources stay what they are, so it is only told.
                    // A source that went, or a scope that thaws, runs it
                    // again. A binding's result comes after the mark that
                    // made it dirty, which told it already: the owner
                    // reading it is what brought the result.
                    if self.wave_origin.is_none() && due.is_none() {
                        *due = Some(self.told.push(m));
                    }
                    break 'node true;
                }
                // A node on a check walk is non-clean, yet what lies past
                // it may have been brought up to date already: a walk that
                // meets a node it is walking from takes it as unchanged,
                // and that is how a cycle looks from inside a pull. A
                // binding's new result that reaches it goes on, so that it
                // comes back round to the binding and the loop ends there,
                // at the first binding the change entered, as Qt ends it,
                // and not at whichever member was read first.
                let through_walk = self.wave_origin.is_some()
                    && node.flags.has(Flags::WALKING)
                    && node.mark != pass;
                let was_clean = node.state == NodeState::Clean;
                if node.state.rank() < st.rank() {
                    node.state = st;
                }
                // Already waiting, maybe on an outer flush level, or not:
                // this change is news to it, so it runs with this
                // change's flush.
                if node.is_eager(all) {
                    enqueue(&mut self.queues, m, node);
                }
                if was_clean {
                    // A bound property may come out otherwise: its owner
                    // reads it when it gets to it, which brings it up to
                    // date.
                    note(&mut self.noted, m, node);
                    // Not when a binding it was waiting on has changed:
                    // what it waits on still came from the change that
                    // reached it.
                    node.marked_by = self.marking;
                    node.turns.marked();
                    // An effect is behind a property, which may have been
                    // gone past; a property gone past, past which nothing
                    // waited, has something now.
                    waits_again |= reach.waited_on
                        && !self.restamp_walked.is_empty()
                        && match &node.kind {
                            Kind::Property(p) => p.past.has(Past::RESTAMPED),
                            Kind::Effect(_) | Kind::Told { .. } => true,
                        };
                } else if !through_walk {
                    // What lies past is marked already, by this change or
                    // one before it.
                    break 'node false;
                }
                if through_walk {
                    node.mark = pass;
                }
                let stamp = node.read_stamp;
                stack.extend(
                    node.observers
                        .iter()
                        .map(|o| (o.node, NodeState::Check, stamp)),
                );
                // A run still going that read it with no edge yet, or that
                // another run hid, as in `mark_observers`.
                push_holders(
                    &self.frames,
                    &self.hidden,
                    m,
                    stamp,
                    &node.observers,
                    NodeState::Check,
                    stack,
                );
                true
            };
            if !passed_on {
                if reach.lifting {
                    self.lift_behind(m);
                }
                if reach.restamping {
                    self.restamp_behind(m);
                }
                if self.queues.len() > 1 {
                    self.pull_in_behind(m);
                }
            }
        }
        if waits_again {
            self.forget_restamp_walks();
        }
    }

    /// Replaces `n`'s sources with this run's reads, touching only edges
    /// that changed, and recomputes its height.
    fn diff_sources(&mut self, n: NodeId, reads: &[NodeId]) {
        // Most runs read what the last one did, in the same order: an
        // effect that follows a few properties of an item every frame.
        // Then every edge stays where it is, and only the height may move.
        if let Some(height) = self.same_sources(n, reads) {
            let node = &mut self.nodes[n];
            node.height = height | (node.height & BEHIND);
            return;
        }
        self.stats.source_rebuilds += 1;
        self.tick += 1;
        let old_tag = self.tick;
        self.tick += 1;
        let new_tag = self.tick;
        // `n.sources` is detached while it is rebuilt, so every back-index
        // that points into it is fixed by hand below. Entries that move in
        // another node's list never belong to `n`: an edge is unique per
        // pair, and the only entry of `n` that moves is the one removed.
        let old = core::mem::take(&mut self.nodes[n].sources);
        for e in &old {
            if let Some(src) = self.nodes.get_mut(e.node) {
                src.mark = old_tag;
                src.scratch = e.back;
            }
        }
        // Sized once: a binding that reads a dozen properties would
        // otherwise grow its list three times.
        let mut fresh = Edges::with_capacity(reads.len());
        let mut height = 0;
        let mut added = false;
        for &r in reads {
            if r == n {
                continue;
            }
            let Some(src) = self.nodes.get_mut(r) else {
                continue;
            };
            if src.mark == new_tag {
                continue;
            }
            let slot = if src.mark == old_tag {
                // Kept: only the position inside `n.sources` changes.
                let slot = src.scratch;
                src.observers[slot as usize].back = fresh.len() as u32;
                slot
            } else {
                added = true;
                let edge = Edge {
                    node: n,
                    back: fresh.len() as u32,
                };
                room::push_small(&mut src.observers, edge);
                src.observers.len() as u32 - 1
            };
            src.mark = new_tag;
            height = height.max(src.height + 1);
            fresh.push(Edge {
                node: r,
                back: slot,
            });
        }
        for e in &old {
            let stale = self
                .nodes
                .get(e.node)
                .is_some_and(|src| src.mark == old_tag);
            if stale {
                let slot = self.nodes[e.node].scratch;
                drop_observer_slot(&mut self.nodes, e.node, slot);
            }
        }
        let node = &mut self.nodes[n];
        node.sources = fresh;
        node.height = height.max(1) | (node.height & BEHIND);
        if added {
            self.edge_added();
        }
    }

    /// `n`'s height if `reads` are its sources as they stand, in order and
    /// all alive; `None` if they have to be rebuilt.
    fn same_sources(&self, n: NodeId, reads: &[NodeId]) -> Option<u32> {
        let old = &self.nodes[n].sources;
        if old.len() != reads.len() {
            return None;
        }
        let mut height = 0;
        for (e, &r) in old.iter().zip(reads) {
            if e.node != r {
                return None;
            }
            height = height.max(self.nodes.get(r)?.height + 1);
        }
        Some(height.max(1))
    }

    /// Recomputes the effective frozen state of `scope` and its subtree
    /// from the parent's and each scope's own flags; parked effects of
    /// scopes that thawed are queued.
    fn refreeze(&mut self, scope: ScopeId) {
        let Some(s) = self.scopes.get(scope) else {
            return;
        };
        let parent_frozen = s
            .parent
            .and_then(|p| self.scopes.get(p))
            .is_some_and(|p| p.frozen);
        let mut thawed = Vec::new();
        let mut stack = vec![(scope, parent_frozen)];
        while let Some((sid, parent_frozen)) = stack.pop() {
            let Some(s) = self.scopes.get_mut(sid) else {
                continue;
            };
            let eff = parent_frozen || s.frozen_self || s.parked;
            if eff == s.frozen && sid != scope {
                continue;
            }
            let was = s.frozen;
            s.frozen = eff;
            if was && !eff {
                thawed.append(&mut s.deferred);
            }
            let mut child = s.first_child;
            while let Some(c) = child {
                stack.push((c, eff));
                child = self.scopes.get(c).and_then(|c| c.next);
            }
        }
        let all = self.options.eager;
        for n in thawed {
            if let Some(node) = self.nodes.get_mut(n) {
                node.flags.set(Flags::DEFERRED, false);
                if node.state != NodeState::Clean && node.is_eager(all) {
                    enqueue(&mut self.queues, n, node);
                }
            }
        }
    }

    /// Unlinks a removed scope from its parent's child list.
    fn unlink_scope(&mut self, s: &Scope) {
        self.unlink_links(s.parent, s.prev, s.next);
    }

    /// Unlinks the scope with these links from its parent's child list.
    fn unlink_links(
        &mut self,
        parent: Option<ScopeId>,
        prev: Option<ScopeId>,
        next: Option<ScopeId>,
    ) {
        if let Some(p) = prev.and_then(|p| self.scopes.get_mut(p)) {
            p.next = next;
        } else if let Some(p) = parent.and_then(|p| self.scopes.get_mut(p)) {
            p.first_child = next;
        }
        if let Some(x) = next.and_then(|x| self.scopes.get_mut(x)) {
            x.prev = prev;
        } else if let Some(p) = parent.and_then(|p| self.scopes.get_mut(p)) {
            p.last_child = prev;
        }
    }
}

/// Who gave a property its value, as the readers of
/// [`Graph::provenance_tracked`] are told of it: nobody, the toolkit, an
/// animation or the author. A value and a binding are both the author's:
/// one put in place of the other leaves the property as given as it was,
/// and an item that asks whether it was given has nothing to do again.
fn giver(p: Option<Provenance>) -> Option<Provenance> {
    match p {
        Some(Provenance::Bound) => Some(Provenance::Assigned),
        p => p,
    }
}

fn given_in<V>(inner: &Inner<V>, n: NodeId) -> Option<Provenance> {
    match &inner.nodes.get(n)?.kind {
        Kind::Property(p) => Some(p.top().provenance),
        Kind::Effect(_) | Kind::Told { .. } => None,
    }
}

fn provenance_in<V>(inner: &Inner<V>, n: NodeId) -> Option<Provenance> {
    match &inner.nodes.get(n)?.kind {
        Kind::Property(p) if p.animated && p.host => Some(Provenance::Host),
        Kind::Property(p) if p.animated => Some(Provenance::Animated),
        Kind::Property(p) => Some(p.top().provenance),
        Kind::Effect(_) | Kind::Told { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use slotmap::KeyData;

    use super::*;

    #[test]
    fn the_queue_gives_the_smallest_first_however_it_was_filled() {
        let n = NodeId::from(KeyData::from_ffi(1));
        let mut q = Queue::new();
        // In order, then out of it, then a tie with the front.
        for e in [
            (0, 1),
            (0, 2),
            (1, 5),
            (0, 3),
            (2, 0),
            (0, 0),
            (1, 5),
            (3, 9),
            (1, 1),
        ] {
            q.push((e.0, e.1, n));
        }
        let mut out = Vec::new();
        while let Some((h, s, _)) = q.pop() {
            out.push((h, s));
            if out.len() == 4 {
                q.push((0, 4, n));
            }
        }
        let mut want = vec![
            (0, 0),
            (0, 1),
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 1),
            (1, 5),
            (1, 5),
            (2, 0),
            (3, 9),
        ];
        want.sort_unstable();
        assert_eq!(out, want);
        assert!(q.is_empty());
    }

    /// Every property and effect of an application is a node, and the node
    /// table only grows: a thermostat holds 36 863 nodes in room for 65 536.
    /// What a node holds inline is paid in every slot.
    #[test]
    fn a_node_holds_little_inline() {
        assert_eq!(core::mem::size_of::<Edges>(), 32);
        // A value of two words with room for `None` in them, as the
        // engine's is: an override's id beside it and the flags as bits
        // took a node from 216 bytes to 200. The change that marked it
        // took 8 back: as one byte it wrapped after 256 changes, and an own
        // queue took a change it did not wait on for one it did. The byte
        // it had was the last spare one, so any wider count costs 8.
        assert!(core::mem::size_of::<Node<(Box<u8>, u64)>>() <= 208);
        assert!(core::mem::size_of::<Node<[u64; 2]>>() <= 216);
    }
}
