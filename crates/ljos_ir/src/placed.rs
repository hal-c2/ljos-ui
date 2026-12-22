//! Text, lists and boxes that a program may have in its image.
//!
//! A decoded file is thousands of small blocks a program keeps for as long
//! as it runs. A device whose files are known when it is built has them as
//! `static`s instead ([`Text::Placed`], [`List::Placed`], [`One::Placed`]),
//! read where the flash has them, and its heap holds none of it. `ljos_aot`
//! writes those statics from a [`CompiledFile`](crate::CompiledFile).
//!
//! The same types still hold what is decoded or made while the program
//! runs (`Owned`), so a device takes an update as a desktop does. They are
//! the IR's own types with the `in-place` feature ([`crate::Text`] and
//! friends); without it the IR is made of `String`, `Vec` and `Box`, which
//! a compiler builds more easily. Both serialise to the same bytes, so a
//! file has one content key ([`crate::aot::content_key`]) wherever it is.

use alloc::{boxed::Box, string::String, vec::Vec};
use core::{
    borrow::Borrow,
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    ops::{Deref, DerefMut},
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A `String`, or text in the program's image.
#[derive(Clone)]
pub enum Text {
    Placed(&'static str),
    Owned(String),
}

/// A `Vec`, or a list in the program's image.
#[derive(Clone)]
pub enum List<T: 'static> {
    Placed(&'static [T]),
    Owned(Vec<T>),
}

/// A `Box`, or a value in the program's image.
#[derive(Clone)]
pub enum One<T: 'static> {
    Placed(&'static T),
    Owned(Box<T>),
}

impl Text {
    pub const fn new() -> Self {
        Text::Placed("")
    }

    pub fn as_str(&self) -> &str {
        match self {
            Text::Placed(s) => s,
            Text::Owned(s) => s,
        }
    }
}

impl Default for Text {
    fn default() -> Self {
        Text::new()
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self
    }
}

/// `Hash`, `Eq` and `Ord` are the text's own, as this asks.
impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        self
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<Text> for str {
    fn eq(&self, other: &Text) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Text> for &str {
    fn eq(&self, other: &Text) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Text> for String {
    fn eq(&self, other: &Text) -> bool {
        self == other.as_str()
    }
}

impl From<String> for Text {
    fn from(s: String) -> Self {
        Text::Owned(s)
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Text::Owned(s.into())
    }
}

impl From<Text> for String {
    fn from(s: Text) -> Self {
        match s {
            Text::Placed(s) => s.into(),
            Text::Owned(s) => s,
        }
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self)
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from).map(Text::Owned)
    }
}

impl<T> List<T> {
    pub const fn new() -> Self {
        List::Placed(&[])
    }

    pub fn as_slice(&self) -> &[T] {
        match self {
            List::Placed(items) => items,
            List::Owned(items) => items,
        }
    }
}

impl<T: Clone> List<T> {
    /// The list as one that can grow: a placed one is copied to the heap
    /// first.
    pub fn to_mut(&mut self) -> &mut Vec<T> {
        if let List::Placed(items) = self {
            *self = List::Owned(items.to_vec());
        }
        match self {
            List::Owned(items) => items,
            List::Placed(_) => unreachable!("it was made one of its own above"),
        }
    }

    pub fn push(&mut self, item: T) {
        self.to_mut().push(item);
    }

    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        self.to_mut().retain(keep);
    }

    pub fn retain_mut(&mut self, keep: impl FnMut(&mut T) -> bool) {
        self.to_mut().retain_mut(keep);
    }

    pub fn clear(&mut self) {
        *self = List::new();
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        List::new()
    }
}

impl<T> Deref for List<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

/// As [`List::to_mut`]: a placed list is copied before it is written.
impl<T: Clone> DerefMut for List<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.to_mut()
    }
}

impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_slice(), f)
    }
}

impl<T: PartialEq> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq> Eq for List<T> {}

impl<T: Hash> Hash for List<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(items: Vec<T>) -> Self {
        List::Owned(items)
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        List::Owned(items.into_iter().collect())
    }
}

impl<T: Clone> Extend<T> for List<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        self.to_mut().extend(items);
    }
}

impl<'a, T> IntoIterator for &'a List<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: Clone> IntoIterator for &'a mut List<T> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T: Clone> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = alloc::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            List::Placed(items) => Vec::from(items).into_iter(),
            List::Owned(items) => items.into_iter(),
        }
    }
}

impl<T: Serialize> Serialize for List<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(to)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Vec::deserialize(from).map(List::Owned)
    }
}

impl<T> Deref for One<T> {
    type Target = T;

    fn deref(&self) -> &T {
        match self {
            One::Placed(value) => value,
            One::Owned(value) => value,
        }
    }
}

impl<T> AsRef<T> for One<T> {
    fn as_ref(&self) -> &T {
        self
    }
}

impl<T: fmt::Debug> fmt::Debug for One<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<T: PartialEq> PartialEq for One<T> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<T: Eq> Eq for One<T> {}

impl<T> From<Box<T>> for One<T> {
    fn from(value: Box<T>) -> Self {
        One::Owned(value)
    }
}

impl<T: Serialize> Serialize for One<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(to)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for One<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Box::deserialize(from).map(One::Owned)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{borrow::ToOwned, string::ToString, vec};

    use super::*;

    /// A record of the IR is no larger for being able to lie in the image:
    /// which of the two it is, is told by a capacity no `Vec` has.
    #[test]
    fn a_holder_is_as_large_as_what_it_stands_for() {
        assert_eq!(size_of::<Text>(), size_of::<String>());
        assert_eq!(size_of::<Option<Text>>(), size_of::<Option<String>>());
        assert_eq!(size_of::<List<u64>>(), size_of::<Vec<u64>>());
    }

    /// The content key is a hash of the serialised file, and code compiled
    /// ahead of time is found by it: the bytes are the owned types' own.
    #[test]
    fn placed_and_owned_serialise_as_the_plain_types_do() {
        static LINES: [Text; 2] = [Text::Placed("a"), Text::Placed("β")];
        static SEVEN: u32 = 7;
        let plain = postcard::to_allocvec(&(
            vec!["a".to_owned(), "β".to_owned()],
            Some(Box::new(7u32)),
            String::new(),
        ))
        .unwrap();
        let placed: (List<Text>, Option<One<u32>>, Text) =
            (List::Placed(&LINES), Some(One::Placed(&SEVEN)), Text::new());
        assert_eq!(postcard::to_allocvec(&placed).unwrap(), plain);

        let read: (List<Text>, Option<One<u32>>, Text) = postcard::from_bytes(&plain).unwrap();
        assert!(matches!(read.0, List::Owned(_)));
        assert_eq!(read, placed);
        assert_eq!(postcard::to_allocvec(&read).unwrap(), plain);
    }

    #[test]
    fn a_placed_list_is_copied_before_it_is_written() {
        static LINES: [Text; 1] = [Text::Placed("a")];
        let mut list = List::Placed(&LINES);
        let kept = list.clone();
        assert!(
            matches!(kept, List::Placed(_)),
            "a clone reads the image too"
        );
        list.push("b".into());
        list[0] = "c".into();
        assert_eq!(
            list.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["c", "b"]
        );
        assert_eq!(kept.as_slice(), &LINES);
    }

    /// A map keyed by `Text` is looked up by `&str`, whichever the key is.
    #[test]
    fn text_is_found_by_its_letters() {
        use alloc::collections::BTreeSet;
        let names: BTreeSet<Text> = [Text::Placed("a"), Text::Owned("b".to_owned())].into();
        assert!(names.contains("a") && names.contains("b") && !names.contains("c"));
    }
}
