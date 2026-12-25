//! What a list of objects takes from Rust: objects of the type it holds
//! (`PropertyInfo::holds`), and a `null` where it has room for one
//! (`PropertyFlags::NULLS`). What a script sees of it is in
//! `features/language/native-list-types.feature`.

use ljos_engine::{
    Cx, Difference, Engine, EngineError, LjosList, LjosObject, LjosType, ObjectId, PropIndex,
    QtObject, Value, WriteKind,
};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Peg", extends = QtObject)]
struct Peg {
    #[ljos(base)]
    object: QtObject,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "RoundPeg", extends = Peg)]
struct RoundPeg {
    #[ljos(base)]
    peg: Peg,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Board", extends = QtObject)]
struct Board {
    #[ljos(base)]
    object: QtObject,
    /// Only kept.
    #[ljos(notify, list, nulls, holds = "Peg")]
    kept: LjosList,
    /// Only kept, without room for a `null`.
    #[ljos(notify, list, holds = "Peg")]
    full: LjosList,
    /// The board does something with each.
    #[ljos(notify, list, append = peg_append, holds = "Peg")]
    hooked: LjosList,
    /// The same, and it has its entries replaced.
    #[ljos(notify, list, replaces, append = peg_append_twice, holds = "Peg")]
    replaced: LjosList,
    /// What is no peg goes in `full`'s place: nowhere.
    #[ljos(notify, list, takes_any, append = any_append, holds = "Peg")]
    any: LjosList,
    /// How often a hook ran.
    #[ljos(notify)]
    given: i32,
}

fn count(cx: &Cx) -> Result<(), EngineError> {
    let e = cx.engine;
    let n = e.with::<Board, _>(cx.this, |b| b.given).unwrap_or(0);
    e.write(
        cx.this,
        Board::GIVEN.index,
        Value::Int(n + 1),
        WriteKind::Imperative,
    )
}

fn peg_append(cx: &Cx, peg: ObjectId) -> Result<(), EngineError> {
    count(cx)?;
    cx.engine.list_push(cx.this, Board::HOOKED.index, peg)
}

fn peg_append_twice(cx: &Cx, peg: ObjectId) -> Result<(), EngineError> {
    count(cx)?;
    cx.engine.list_push(cx.this, Board::REPLACED.index, peg)
}

fn any_append(cx: &Cx, _: ObjectId) -> Result<(), EngineError> {
    count(cx)
}

struct Set {
    e: Engine,
    board: ObjectId,
    a: ObjectId,
    b: ObjectId,
    round: ObjectId,
    other: ObjectId,
}

fn set() -> Set {
    let e = Engine::new();
    let make = |meta| e.create(meta, None).expect("an object");
    let [board, other] = [(); 2].map(|()| make(Board::static_meta()));
    let [a, b] = [(); 2].map(|()| make(Peg::static_meta()));
    let round = make(RoundPeg::static_meta());
    Set {
        e,
        board,
        a,
        b,
        round,
        other,
    }
}

impl Set {
    fn list(&self, prop: PropIndex) -> Vec<Option<ObjectId>> {
        match self.e.read(self.board, prop) {
            Value::List(l) => l.iter().map(Value::as_object).collect(),
            other => panic!("a list is {other:?}"),
        }
    }

    /// The warnings about an object of the wrong type since the last call.
    fn refused(&self) -> usize {
        let said = self.e.take_warnings();
        let is = |w: &&String| w.contains(" a QML list of ") && w.contains("Peg");
        let n = said.iter().filter(is).count();
        assert_eq!(n, said.len(), "{said:?}");
        n
    }

    fn given(&self) -> i32 {
        self.e.with::<Board, _>(self.board, |b| b.given).unwrap()
    }
}

const KEPT: PropIndex = Board::KEPT.index;
const FULL: PropIndex = Board::FULL.index;
const HOOKED: PropIndex = Board::HOOKED.index;
const REPLACED: PropIndex = Board::REPLACED.index;

#[test]
fn an_object_of_another_type_is_warned_about_whichever_way_it_comes() {
    let s = set();
    let (e, board, a, other) = (&s.e, s.board, s.a, s.other);
    for (prop, instead) in [(KEPT, Some(None)), (FULL, None), (HOOKED, None)] {
        let with = |entries: &[Option<ObjectId>]| -> Vec<_> {
            instead.into_iter().chain(entries.iter().copied()).collect()
        };
        e.list_append(board, prop, other).unwrap();
        assert_eq!((s.list(prop), s.refused()), (with(&[]), 1));

        let given = Value::list(vec![Value::Object(other), Value::Object(a)]);
        e.list_assign(board, prop, &given).unwrap();
        assert_eq!((s.list(prop), s.refused()), (with(&[Some(a)]), 1));

        e.list_truncate(board, prop, 0).unwrap();
        e.list_push(board, prop, other).unwrap();
        assert_eq!((s.list(prop), s.refused()), (with(&[]), 1));

        e.list_truncate(board, prop, 0).unwrap();
        e.list_push(board, prop, a).unwrap();
        e.list_insert_before(board, prop, other, a).unwrap();
        assert_eq!((s.list(prop), s.refused()), (with(&[Some(a)]), 1));

        e.list_truncate(board, prop, 0).unwrap();
        let change = Difference {
            at: 0,
            gone: 0,
            put: vec![other, a],
        };
        e.list_splice(board, prop, &change).unwrap();
        assert_eq!((s.list(prop), s.refused()), (with(&[Some(a)]), 1));
    }
    // A write of the whole property, as an MCP tool or a binding makes it.
    for (prop, want) in [(KEPT, vec![None, Some(a)]), (FULL, vec![Some(a)])] {
        let given = Value::list(vec![Value::Object(other), Value::Object(a)]);
        e.write(board, prop, given, WriteKind::Imperative).unwrap();
        assert_eq!((s.list(prop), s.refused()), (want, 1));
    }
}

#[test]
fn an_object_of_a_derived_type_is_one_of_the_type() {
    let s = set();
    for prop in [KEPT, FULL, HOOKED] {
        s.e.list_append(s.board, prop, s.round).unwrap();
        assert_eq!((s.list(prop), s.refused()), (vec![Some(s.round)], 0));
    }
}

/// The hook of a list that does something with each object hears only of
/// those the list holds, unless it says it takes any.
#[test]
fn a_hook_is_given_what_its_list_holds() {
    let s = set();
    s.e.list_append(s.board, HOOKED, s.other).unwrap();
    assert_eq!((s.given(), s.refused()), (0, 1));
    s.e.list_append(s.board, Board::ANY.index, s.other).unwrap();
    assert_eq!((s.given(), s.refused()), (1, 0));
}

#[test]
fn a_list_with_room_for_a_null_grows_and_the_others_do_not() {
    let s = set();
    s.e.list_append(s.board, KEPT, s.a).unwrap();
    assert!(s.e.list_grow(s.board, KEPT, 3).unwrap());
    assert_eq!(s.list(KEPT), [Some(s.a), None, None]);
    // One that is as long already is left as it is.
    assert!(s.e.list_grow(s.board, KEPT, 1).unwrap());
    assert_eq!(s.list(KEPT).len(), 3);
    for prop in [FULL, HOOKED, REPLACED] {
        assert!(!s.e.list_grow(s.board, prop, 3).unwrap());
        assert_eq!(s.list(prop), []);
    }
    // Rust reads the objects.
    let objects = s.e.with::<Board, _>(s.board, |b| b.kept.objects()).unwrap();
    assert_eq!(objects, [s.a]);
}

#[test]
fn an_entry_is_replaced_where_the_list_has_that() {
    let s = set();
    let (e, board, a, b, round) = (&s.e, s.board, s.a, s.b, s.round);
    for prop in [KEPT, FULL, REPLACED] {
        for o in [a, b] {
            e.list_append(board, prop, o).unwrap();
        }
        assert!(e.list_replaces(board, prop));
        assert!(e.list_replace(board, prop, 0, Some(round)).unwrap());
        assert_eq!(s.list(prop), [Some(round), Some(b)]);
        // There is no third.
        assert!(!e.list_replace(board, prop, 2, Some(a)).unwrap());
        // A `null` is one in the list that has them, and takes the entry out
        // of any other.
        assert!(e.list_replace(board, prop, 0, None).unwrap());
        let null = (prop == KEPT).then_some(None);
        let want: Vec<_> = null.into_iter().chain([Some(b)]).collect();
        assert_eq!(s.list(prop), want);
    }
    e.list_append(board, HOOKED, a).unwrap();
    assert!(!e.list_replaces(board, HOOKED));
    assert!(!e.list_replace(board, HOOKED, 0, Some(b)).unwrap());
    assert_eq!((s.list(HOOKED), s.refused()), (vec![Some(a)], 0));
}

/// A write of the same entries is no change, and a `null` is an entry.
#[test]
fn lists_are_equal_when_their_nulls_are_in_the_same_places() {
    let s = set();
    let list = |entries: &[Option<ObjectId>]| {
        let l = Value::list(
            entries
                .iter()
                .map(|o| o.map_or(Value::Null, Value::Object))
                .collect(),
        );
        s.e.write(s.board, KEPT, l, WriteKind::Imperative).unwrap();
        s.e.with::<Board, _>(s.board, |b| b.kept.clone()).unwrap()
    };
    let (a, b) = (Some(s.a), Some(s.b));
    assert_eq!(list(&[a, None]), list(&[a, None]));
    assert_ne!(list(&[a, None]), list(&[None, a]));
    assert_ne!(list(&[a, None]), list(&[a]));
    assert_ne!(list(&[a, None]), list(&[a, b]));
}
