//! Tables under generational keys whose room comes in pages.
//!
//! A slot map in one vector keeps the room of the most values there ever
//! were at once, and grows it by doubling: a table of 2,049 values holds
//! room for 4,096, and while it grows the old room and the new are both
//! held. On a device whose whole heap is a few megabytes, the engine's
//! objects, the render tree's nodes, the graph's scopes and the tables
//! beside them were 1.5 MB of such room for one watch face (#1544).
//!
//! Here a table's room comes in pages: of 1024 slots with the standard
//! library, and without it of as many as fit [`PAGE_BYTES`], from 8 to 1024.
//! A page of slots of any size would bound the slack in slots and not in
//! bytes: one page of 1024 render nodes is 475,136 bytes, whatever part of it
//! a face draws (#1585). A page of a primary
//! table ([`Slots`]) whose values have all gone is kept until another page
//! empties, so one value made and dropped over and over makes no page each
//! time; then it goes back to the allocator, and the newly emptied page is
//! the one kept. A page of a secondary table ([`SecondarySlots`]) goes back
//! as soon as its last value goes. New values fill the lowest pages first
//! so the high ones empty. With the standard library a
//! page is made whole ([`Slots::whole`]), so the room its values keep has
//! none spare for a doubling to leave (MEM3). Without it a page's slots are
//! made as it fills ([`Slots::growing`]), its room doubling up to the
//! page's size: a table of a few values holds room for a few, and one of
//! thousands holds at most part of a page spare, never as much again as it
//! has.
//!
//! [`Table`] and [`SecondaryTable`] are what the runtime's crates keep
//! their tables in: `slotmap`'s with the standard library, where a desktop
//! has the room and its lookups are what they were measured at, and these
//! paged ones without it. Their keys are `slotmap` keys either way.

use alloc::vec::Vec;
use core::marker::PhantomData;

use slotmap::{Key, KeyData};

/// The most bytes a page of slots takes, unless 8 slots take more: a table
/// has at most this much spare at its end. No bound with the standard
/// library, where a page is 1024 slots of any size.
#[cfg(feature = "std")]
pub const PAGE_BYTES: usize = usize::MAX;
/// The most bytes a page of slots takes, unless 8 slots take more: a table
/// has at most this much spare at its end. The books of a page are 28 bytes
/// on a 32-bit device, so 16 KiB keeps them under a five-hundredth.
#[cfg(not(feature = "std"))]
pub const PAGE_BYTES: usize = 16 * 1024;

/// How many bits of a key's index name the slot in its page, for slots of
/// `each` bytes in pages of at most `bytes`: a power of two, so a key is
/// taken apart by a shift, from 8 slots to 1024.
const fn page_bits(bytes: usize, each: usize) -> u32 {
    let fit = bytes / each;
    if fit < 8 {
        3
    } else if fit > 1024 {
        10
    } else {
        fit.ilog2()
    }
}

struct Slot<T> {
    /// Odd while it holds a value.
    version: u32,
    value: Option<T>,
}

/// The slots made so far, at most [`Slots::PAGE`].
type Page<T> = Vec<Slot<T>>;

/// Values of type `T` under generational keys `K`, the room of an emptied
/// page given back. A page takes at most `BYTES` bytes ([`PAGE_BYTES`]).
pub struct Slots<K, T, const BYTES: usize = PAGE_BYTES> {
    /// `None` for a page given back.
    pages: Vec<Option<Page<T>>>,
    /// Per page, its made slots that are empty, the next to fill last.
    free: Vec<Vec<u16>>,
    /// Per page, the version its slots start at when it is made: above
    /// every key into the page it was before, so none of those reads what
    /// it holds now.
    floors: Vec<u32>,
    /// A bit per page with an empty slot, gone ones too: the lowest is
    /// filled first.
    open: Vec<u64>,
    /// No word of `open` below this one has a bit set.
    low: usize,
    /// The page that emptied last stays: one value made and dropped over
    /// and over makes no page each time. It goes when another empties.
    kept: Option<u32>,
    /// A new page is made with all its slots, not as it fills.
    whole: bool,
    len: usize,
    _key: PhantomData<fn(K) -> K>,
}

/// What the runtime's crates keep a table of values in: `slotmap`'s with
/// the standard library, pages that grow as they fill without it.
#[cfg(feature = "std")]
pub type Table<K, V> = slotmap::SlotMap<K, V>;
/// What the runtime's crates keep a table of values in: `slotmap`'s with
/// the standard library, pages that grow as they fill without it.
#[cfg(not(feature = "std"))]
pub type Table<K, V> = Slots<K, V>;

/// What the runtime's crates keep values beside another table's keys in:
/// `slotmap`'s with the standard library, pages made as keys reach them
/// without it.
#[cfg(feature = "std")]
pub type SecondaryTable<K, V> = slotmap::SecondaryMap<K, V>;
/// What the runtime's crates keep values beside another table's keys in:
/// `slotmap`'s with the standard library, pages made as keys reach them
/// without it.
#[cfg(not(feature = "std"))]
pub type SecondaryTable<K, V> = SecondarySlots<K, V>;

impl<K, T, const BYTES: usize> Slots<K, T, BYTES> {
    const PAGE_BITS: u32 = page_bits(BYTES, core::mem::size_of::<Slot<T>>());
    /// The slots of a page.
    const PAGE: usize = 1 << Self::PAGE_BITS;
}

impl<K: Key, T, const BYTES: usize> Slots<K, T, BYTES> {
    /// Pages made whole with the standard library and as they fill
    /// without it.
    pub fn new() -> Self {
        Self::made(cfg!(feature = "std"))
    }

    /// Pages made with all their slots: no doubling leaves room spare, and
    /// a value's slot is never moved.
    pub fn whole() -> Self {
        Self::made(true)
    }

    /// Pages whose slots are made as they fill, their room doubling up to
    /// the page's size: a few values hold room for a few.
    pub fn growing() -> Self {
        Self::made(false)
    }

    fn made(whole: bool) -> Self {
        Slots {
            pages: Vec::new(),
            free: Vec::new(),
            floors: Vec::new(),
            open: Vec::new(),
            low: 0,
            kept: None,
            whole,
            len: 0,
            _key: PhantomData,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The slots made, filled or not.
    pub fn capacity(&self) -> usize {
        self.pages.iter().flatten().map(Vec::capacity).sum()
    }

    pub fn insert(&mut self, value: T) -> K {
        let p = match self.first_open() {
            Some(p) => p,
            None => {
                self.pages.push(None);
                self.free.push(Vec::new());
                self.floors.push(0);
                let p = self.pages.len() - 1;
                self.set_open(p, true);
                p
            }
        };
        if self.kept == Some(p as u32) {
            self.kept = None;
        }
        if self.pages[p].is_none() {
            self.make_page(p);
        }
        let page = self.pages[p].as_mut().expect("made above");
        let free = &mut self.free[p];
        let at = match free.pop() {
            Some(at) => usize::from(at),
            None => make_slot(page, self.floors[p], Self::PAGE),
        };
        let full = free.is_empty() && page.len() == Self::PAGE;
        let slot = &mut page[at];
        slot.version = slot.version.wrapping_add(1) | 1;
        slot.value = Some(value);
        let version = slot.version;
        if full {
            self.set_open(p, false);
        }
        self.len += 1;
        let index = u32::try_from(p << Self::PAGE_BITS).expect("fewer than 2^32 slots") | at as u32;
        KeyData::from_ffi((u64::from(version) << 32) | u64::from(index)).into()
    }

    #[inline]
    pub fn get(&self, key: K) -> Option<&T> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        let slot = self.pages.get(p)?.as_ref()?.get(at)?;
        if slot.version != version {
            return None;
        }
        slot.value.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, key: K) -> Option<&mut T> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        let slot = self.pages.get_mut(p)?.as_mut()?.get_mut(at)?;
        if slot.version != version {
            return None;
        }
        slot.value.as_mut()
    }

    #[inline]
    pub fn contains_key(&self, key: K) -> bool {
        self.get(key).is_some()
    }

    /// Takes the value out.
    pub fn remove(&mut self, key: K) -> Option<T> {
        let slot = self.live_mut(key)?;
        slot.version = slot.version.wrapping_add(1);
        let value = slot.value.take();
        self.vacated(key);
        value
    }

    /// Drops the value where it lies, which saves moving it out. Whether
    /// the key was live.
    pub fn delete(&mut self, key: K) -> bool {
        let Some(slot) = self.live_mut(key) else {
            return false;
        };
        slot.version = slot.version.wrapping_add(1);
        slot.value = None;
        self.vacated(key);
        true
    }

    #[inline]
    fn live_mut(&mut self, key: K) -> Option<&mut Slot<T>> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        let slot = self.pages.get_mut(p)?.as_mut()?.get_mut(at)?;
        (slot.version == version && slot.value.is_some()).then_some(slot)
    }

    /// Books the slot of `key`, emptied, as free.
    fn vacated(&mut self, key: K) {
        let (p, at, _) = parts(key, Self::PAGE_BITS);
        self.len -= 1;
        let made = self.pages[p].as_ref().map_or(0, Vec::len);
        let free = &mut self.free[p];
        let was_full = free.is_empty() && made == Self::PAGE;
        free.push(at as u16);
        let empty = free.len() == made;
        if was_full {
            self.set_open(p, true);
        }
        if empty && let Some(q) = self.kept.replace(p as u32) {
            self.give_back(q as usize);
        }
    }

    fn first_open(&mut self) -> Option<usize> {
        while let Some(&word) = self.open.get(self.low) {
            if word != 0 {
                return Some(self.low * 64 + word.trailing_zeros() as usize);
            }
            self.low += 1;
        }
        None
    }

    fn set_open(&mut self, p: usize, open: bool) {
        let (word, bit) = (p / 64, 1u64 << (p % 64));
        if word >= self.open.len() {
            self.open.resize(word + 1, 0);
        }
        if open {
            self.open[word] |= bit;
            self.low = self.low.min(word);
        } else {
            self.open[word] &= !bit;
        }
    }

    /// Makes page `p`: all its slots empty at its floor when pages are made
    /// whole, none yet when they grow.
    #[cold]
    fn make_page(&mut self, p: usize) {
        let mut page = Vec::new();
        if self.whole {
            let floor = self.floors[p];
            page.reserve_exact(Self::PAGE);
            page.extend((0..Self::PAGE).map(|_| Slot {
                version: floor,
                value: None,
            }));
            self.free[p] = (0..Self::PAGE as u16).rev().collect();
        }
        self.pages[p] = Some(page);
    }

    /// Lets the page go if it is still empty.
    #[cold]
    fn give_back(&mut self, p: usize) {
        let made = self.pages[p].as_ref().map_or(0, Vec::len);
        if self.free[p].len() < made {
            return;
        }
        if let Some(page) = self.pages[p].take() {
            self.floors[p] = page.iter().map(|s| s.version).max().unwrap_or(0);
        }
        self.free[p] = Vec::new();
    }

    pub fn iter(&self) -> impl Iterator<Item = (K, &T)> {
        self.pages
            .iter()
            .enumerate()
            .filter_map(|(p, page)| Some((p, page.as_ref()?.iter().enumerate())))
            .flat_map(|(p, slots)| {
                slots.filter_map(move |(at, s)| {
                    let index = ((p as u64) << Self::PAGE_BITS) | at as u64;
                    let key = KeyData::from_ffi((u64::from(s.version) << 32) | index).into();
                    Some((key, s.value.as_ref()?))
                })
            })
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (K, &mut T)> {
        self.pages
            .iter_mut()
            .enumerate()
            .filter_map(|(p, page)| Some((p, page.as_mut()?.iter_mut().enumerate())))
            .flat_map(|(p, slots)| {
                slots.filter_map(move |(at, s)| {
                    let index = ((p as u64) << Self::PAGE_BITS) | at as u64;
                    let key = KeyData::from_ffi((u64::from(s.version) << 32) | index).into();
                    Some((key, s.value.as_mut()?))
                })
            })
    }

    pub fn keys(&self) -> impl Iterator<Item = K> + '_ {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.iter().map(|(_, v)| v)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.iter_mut().map(|(_, v)| v)
    }

    /// About the bytes it holds: its pages and their lists.
    pub fn bytes(&self) -> usize {
        let made: usize = self.pages.iter().flatten().map(Vec::capacity).sum();
        let free: usize = self.free.iter().map(Vec::capacity).sum();
        made * core::mem::size_of::<Slot<T>>()
            + free * core::mem::size_of::<u16>()
            + self.pages.capacity() * core::mem::size_of::<Option<Page<T>>>()
            + self.free.capacity() * core::mem::size_of::<Vec<u16>>()
            + self.floors.capacity() * core::mem::size_of::<u32>()
            + self.open.capacity() * core::mem::size_of::<u64>()
    }
}

impl<K: Key, T, const BYTES: usize> Default for Slots<K, T, BYTES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Key, T: core::fmt::Debug, const BYTES: usize> core::fmt::Debug for Slots<K, T, BYTES> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<K: Key, T, const BYTES: usize> core::ops::Index<K> for Slots<K, T, BYTES> {
    type Output = T;

    #[inline]
    fn index(&self, key: K) -> &T {
        self.get(key).expect("a live key")
    }
}

impl<K: Key, T, const BYTES: usize> core::ops::IndexMut<K> for Slots<K, T, BYTES> {
    #[inline]
    fn index_mut(&mut self, key: K) -> &mut T {
        self.get_mut(key).expect("a live key")
    }
}

/// Makes the next slot of a page that has none empty, at the page's
/// floor, and says where it is. The room doubles, never past `most` slots.
#[cold]
fn make_slot<T>(page: &mut Page<T>, floor: u32, most: usize) -> usize {
    if page.len() == page.capacity() {
        let more = page.len().max(4).min(most - page.len());
        page.reserve_exact(more);
    }
    page.push(Slot {
        version: floor,
        value: None,
    });
    page.len() - 1
}

/// The page, the slot in it and the version a key names, `bits` of its
/// index being the slot's.
#[inline]
fn parts<K: Key>(key: K, bits: u32) -> (usize, usize, u32) {
    let ffi = key.data().as_ffi();
    let index = ffi as u32;
    (
        (index >> bits) as usize,
        (index as usize) & ((1 << bits) - 1),
        (ffi >> 32) as u32,
    )
}

/// Values beside another table's keys, at most one a key, in pages of its
/// own size: a page is made when a key first reaches it, its room
/// grows to the furthest slot a key names, doubling up to the page's size,
/// and it goes back to the allocator when its last value goes. A page takes
/// at most `BYTES` bytes ([`PAGE_BYTES`]).
pub struct SecondarySlots<K, V, const BYTES: usize = PAGE_BYTES> {
    /// `None` for a page no key holds a value in.
    pages: Vec<Option<SecondaryPage<V>>>,
    /// Per page, how many values it holds.
    held: Vec<u16>,
    len: usize,
    _key: PhantomData<fn(K) -> K>,
}

impl<K, V, const BYTES: usize> SecondarySlots<K, V, BYTES> {
    const PAGE_BITS: u32 = page_bits(BYTES, core::mem::size_of::<Option<(u32, V)>>());
}

impl<K: Key, V, const BYTES: usize> SecondarySlots<K, V, BYTES> {
    pub fn new() -> Self {
        SecondarySlots {
            pages: Vec::new(),
            held: Vec::new(),
            len: 0,
            _key: PhantomData,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Puts `value` beside `key`, and gives back the one it replaced. A
    /// key that names no value (null, or of a slot emptied since) takes
    /// none, and neither does one older than the key whose value is there.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        // The null key's slot is past every page: making room up to it
        // would take the heap.
        if key.is_null() || version & 1 == 0 {
            return None;
        }
        if p >= self.pages.len() {
            self.pages.resize_with(p + 1, || None);
            self.held.resize(p + 1, 0);
        }
        let page = self.pages[p].get_or_insert_with(Vec::new);
        if at >= page.len() {
            reach(page, at, 1 << Self::PAGE_BITS);
        }
        match &mut page[at] {
            Some((v, old)) if *v == version => Some(core::mem::replace(old, value)),
            Some((v, _)) if (v.wrapping_sub(version) as i32) > 0 => None,
            slot => {
                if slot.is_none() {
                    self.held[p] += 1;
                    self.len += 1;
                }
                *slot = Some((version, value));
                None
            }
        }
    }

    #[inline]
    pub fn get(&self, key: K) -> Option<&V> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        match self.pages.get(p)?.as_ref()?.get(at)? {
            Some((v, value)) if *v == version => Some(value),
            _ => None,
        }
    }

    #[inline]
    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        match self.pages.get_mut(p)?.as_mut()?.get_mut(at)? {
            Some((v, value)) if *v == version => Some(value),
            _ => None,
        }
    }

    #[inline]
    pub fn contains_key(&self, key: K) -> bool {
        self.get(key).is_some()
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        let (p, at, version) = parts(key, Self::PAGE_BITS);
        let page = self.pages.get_mut(p)?.as_mut()?;
        let slot = page.get_mut(at)?;
        if !matches!(*slot, Some((v, _)) if v == version) {
            return None;
        }
        let (_, value) = slot.take()?;
        self.len -= 1;
        self.held[p] -= 1;
        if self.held[p] == 0 {
            self.pages[p] = None;
        }
        Some(value)
    }

    /// About the bytes it holds: its pages and their counts.
    pub fn bytes(&self) -> usize {
        let made: usize = self.pages.iter().flatten().map(Vec::capacity).sum();
        made * core::mem::size_of::<Option<(u32, V)>>()
            + self.pages.capacity() * core::mem::size_of::<Option<SecondaryPage<V>>>()
            + self.held.capacity() * core::mem::size_of::<u16>()
    }
}

impl<K: Key, V, const BYTES: usize> Default for SecondarySlots<K, V, BYTES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Key, V: core::fmt::Debug, const BYTES: usize> core::fmt::Debug
    for SecondarySlots<K, V, BYTES>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SecondarySlots")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

/// A page of values, each beside the version of the key it was put under.
type SecondaryPage<V> = Vec<Option<(u32, V)>>;

/// Makes a page's slots up to `at`, the room doubling, never past `most`.
#[cold]
fn reach<V>(page: &mut SecondaryPage<V>, at: usize, most: usize) {
    let want = at + 1;
    if want > page.capacity() {
        let room = want.next_power_of_two().clamp(4, most);
        page.reserve_exact(room - page.len());
    }
    page.resize_with(want, || None);
}

#[cfg(test)]
mod tests {
    use super::*;

    slotmap::new_key_type! { struct Id; }

    /// The slots of a page with no bound on its bytes, as with std.
    const PAGE: usize = 1024;

    #[test]
    fn a_page_whose_values_all_went_is_given_back() {
        let mut s: Slots<Id, [u64; 8]> = Slots::new();
        let keys: Vec<Id> = (0..PAGE as u64 * 4).map(|i| s.insert([i; 8])).collect();
        let full = s.bytes();
        for k in &keys[PAGE..] {
            assert!(s.remove(*k).is_some());
        }
        // One page holds what is left and the last to empty is kept; the
        // other two went.
        assert!(s.bytes() < full * 2 / 3, "{} of {full}", s.bytes());
        assert_eq!(s.len(), PAGE);
        assert_eq!(s[keys[3]], [3; 8]);
    }

    #[test]
    fn a_key_into_a_page_that_went_stays_dead_when_it_comes_back() {
        let mut s: Slots<Id, u32> = Slots::new();
        let keys: Vec<Id> = (0..PAGE as u32 * 3).map(|i| s.insert(i)).collect();
        for k in &keys {
            s.remove(*k);
        }
        assert_eq!(s.len(), 0);
        let again: Vec<Id> = (0..PAGE as u32 * 3).map(|i| s.insert(i + 1)).collect();
        for (old, new) in keys.iter().zip(&again) {
            assert!(s.get(*old).is_none());
            assert_ne!(old, new);
        }
        assert_eq!(s.values().count(), PAGE * 3);
        assert!(s.iter().all(|(k, v)| s.get(k) == Some(v)));
    }

    #[test]
    fn new_values_fill_the_lowest_page_first() {
        let mut s: Slots<Id, u32> = Slots::new();
        let keys: Vec<Id> = (0..PAGE as u32 * 3).map(|i| s.insert(i)).collect();
        s.remove(keys[5]);
        s.remove(keys[PAGE * 2 + 5]);
        let k = s.insert(7);
        assert_eq!(parts(k, PAGE.ilog2()).0, 0);
        assert_eq!(s.remove(keys[5]), None);
        assert!(s.get(Id::null()).is_none());
    }

    #[test]
    fn a_few_values_hold_room_for_a_few() {
        let mut s: Slots<Id, [u64; 8]> = Slots::growing();
        let keys: Vec<Id> = (0..3u64).map(|i| s.insert([i; 8])).collect();
        let few = s.bytes();
        assert!(few < 16 * core::mem::size_of::<Slot<[u64; 8]>>(), "{few}");
        for _ in 0..PAGE - 3 {
            s.insert([9; 8]);
        }
        assert_eq!(s.len(), PAGE);
        assert_eq!(parts(s.insert([7; 8]), PAGE.ilog2()).0, 1);
        assert_eq!(s[keys[2]], [2; 8]);
    }

    // A page given back before it grew full made only some of its slots,
    // and only those ever handed out keys: the floor it comes back at must
    // out-rank every one of them, though most of the page was never made.
    #[test]
    fn a_key_into_a_page_that_went_half_made_stays_dead_when_it_comes_back() {
        let mut s: Slots<Id, u32> = Slots::growing();
        let first: Vec<Id> = (0..PAGE as u32).map(|i| s.insert(i)).collect();
        let few: Vec<Id> = (0..5).map(|i| s.insert(i)).collect();
        assert!(few.iter().all(|k| parts(*k, PAGE.ilog2()).0 == 1));
        // Churn one slot so the half-made page's versions differ.
        for i in 0..3 {
            let k = s.insert(i);
            s.remove(k);
        }
        for k in &few {
            s.remove(*k);
        }
        let made = s.pages[1].as_ref().map_or(0, Vec::len);
        assert!(made < PAGE, "page 1 made {made} slots");
        // Page 1 is kept while empty; emptying page 0 gives it back.
        for k in &first {
            s.remove(*k);
        }
        assert!(s.pages[1].is_none(), "the half-made page went");
        let again: Vec<Id> = (0..PAGE as u32 + 8).map(|i| s.insert(i)).collect();
        for old in &few {
            assert!(s.get(*old).is_none());
            assert!(!again.contains(old));
        }
        assert_eq!(s.len(), PAGE + 8);
        assert!(s.iter().all(|(k, v)| s.get(k) == Some(v)));
    }

    #[test]
    fn one_value_made_and_dropped_over_and_over_keeps_its_page() {
        let mut s: Slots<Id, u32> = Slots::new();
        let first = s.insert(1);
        s.remove(first);
        let bytes = s.bytes();
        for i in 0..10 {
            let k = s.insert(i);
            assert_eq!(s.remove(k), Some(i));
        }
        assert_eq!(s.bytes(), bytes);
        assert!(s.get(first).is_none());
    }

    #[test]
    fn values_can_be_changed_in_place_and_are_met_in_key_order() {
        let mut s: Slots<Id, u32> = Slots::growing();
        let keys: Vec<Id> = (0..PAGE as u32 + 3).map(|i| s.insert(i)).collect();
        s.remove(keys[1]);
        for (_, v) in s.iter_mut() {
            *v += 1;
        }
        for v in s.values_mut() {
            *v *= 2;
        }
        let seen: Vec<Id> = s.keys().collect();
        let want: Vec<Id> = keys.iter().copied().filter(|k| *k != keys[1]).collect();
        assert_eq!(seen, want);
        assert_eq!(s[keys[PAGE + 2]], (PAGE as u32 + 3) * 2);
        assert_eq!(s.capacity(), PAGE + 4);
    }

    #[test]
    fn a_value_beside_a_key_is_read_by_that_key_only() {
        let mut s: Slots<Id, ()> = Slots::growing();
        let mut beside: SecondarySlots<Id, u32> = SecondarySlots::new();
        let a = s.insert(());
        assert_eq!(beside.insert(a, 1), None);
        assert_eq!(beside.insert(a, 2), Some(1));
        s.remove(a);
        let b = s.insert(());
        assert_eq!(
            parts(a, PAGE.ilog2()).1,
            parts(b, PAGE.ilog2()).1,
            "the slot is used again"
        );
        assert_eq!(beside.get(b), None);
        assert_eq!(beside.insert(b, 3), None);
        assert_eq!(beside.get(a), None, "the newer key's value replaced it");
        assert_eq!(beside.insert(a, 4), None, "an older key takes no value");
        assert_eq!(beside.get(b), Some(&3));
        assert_eq!(beside.insert(Id::null(), 5), None);
        assert_eq!(beside.len(), 1);
    }

    #[test]
    fn values_beside_a_few_keys_hold_room_for_a_few_and_an_emptied_page_goes() {
        let mut s: Slots<Id, ()> = Slots::growing();
        let keys: Vec<Id> = (0..PAGE + 3).map(|_| s.insert(())).collect();
        let mut beside: SecondarySlots<Id, [u64; 4]> = SecondarySlots::new();
        for k in &keys[..3] {
            beside.insert(*k, [1; 4]);
        }
        let few = beside.bytes();
        assert!(
            few < 16 * core::mem::size_of::<Option<(u32, [u64; 4])>>(),
            "{few}"
        );
        for k in &keys[PAGE..] {
            beside.insert(*k, [2; 4]);
        }
        let two = beside.bytes();
        for k in &keys[PAGE..] {
            assert_eq!(beside.remove(*k), Some([2; 4]));
        }
        assert!(beside.bytes() < two, "page 1 went");
        assert_eq!(beside.get_mut(keys[0]), Some(&mut [1; 4]));
        assert_eq!(beside.len(), 3);
        assert!(beside.contains_key(keys[2]));
        assert!(!beside.contains_key(keys[PAGE]));
    }

    /// A device's pages (these tests run with std, whose pages have no
    /// bound).
    const DEVICE: usize = 16 * 1024;

    // One page of 1024 render nodes was 475,136 bytes on a watch, however
    // few of them a face drew (#1585).
    #[test]
    fn a_page_is_bounded_in_bytes_whatever_a_slot_takes() {
        fn spare<T: Clone>(value: &T) -> usize {
            let mut s: Slots<Id, T, DEVICE> = Slots::growing();
            let mut most = 0;
            for made in 1..=3000 {
                s.insert(value.clone());
                most = most.max((s.capacity() - made) * core::mem::size_of::<Slot<T>>());
            }
            assert!(s.iter().all(|(k, _)| s.contains_key(k)));
            most
        }
        assert!(spare(&0u32) <= DEVICE / 2);
        assert!(spare(&[0u8; 200]) <= DEVICE / 2);
        assert!(spare(&[0u64; 58]) <= DEVICE / 2);
        // Eight slots at least, whatever they take.
        assert!(spare(&[0u64; 512]) <= 4 * 4112);
    }

    #[test]
    fn a_page_whose_slots_are_few_is_given_back_and_its_keys_stay_dead() {
        let mut s: Slots<Id, [u64; 58], DEVICE> = Slots::growing();
        let page = Slots::<Id, [u64; 58], DEVICE>::PAGE;
        assert_eq!(page, 32);
        let keys: Vec<Id> = (0..page as u64 * 3).map(|i| s.insert([i; 58])).collect();
        let full = s.capacity();
        for k in &keys[page..] {
            assert!(s.delete(*k));
        }
        assert_eq!(s.capacity(), full - page, "one of the two emptied is kept");
        assert_eq!(s[keys[page - 1]], [page as u64 - 1; 58]);
        let again: Vec<Id> = (0..page as u64 * 2).map(|i| s.insert([i; 58])).collect();
        assert!(keys[page..].iter().all(|k| s.get(*k).is_none()));
        assert!(again.iter().all(|k| s.contains_key(*k)));
        assert_eq!(s.len(), page * 3);
    }

    // A key is one number whatever table reads it: the pages of a table
    // beside another are of its own values' size.
    #[test]
    fn a_table_beside_another_has_pages_of_its_own_size() {
        let mut s: Slots<Id, [u64; 58], DEVICE> = Slots::growing();
        let mut beside: SecondarySlots<Id, u32, DEVICE> = SecondarySlots::new();
        let keys: Vec<Id> = (0..3000).map(|_| s.insert([0; 58])).collect();
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(beside.insert(*k, i as u32), None);
        }
        assert_eq!(beside.len(), 3000);
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(beside.get(*k), Some(&(i as u32)));
        }
        for k in &keys[1024..] {
            assert!(beside.remove(*k).is_some());
        }
        assert_eq!(beside.pages.iter().flatten().count(), 1);
        assert_eq!(beside.get(keys[1023]), Some(&1023));
    }
}
