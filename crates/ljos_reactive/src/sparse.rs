//! A number for a few of the nodes, beside them: the graph's tags and the
//! stamps it keeps for runs cut short.

use alloc::vec::Vec;

use crate::types::NodeId;

/// A map from node to `u64` kept as a vector sorted by node.
///
/// Few nodes ever have an entry, so a node pays nothing for the room, and
/// looking one up is a binary search. A sorted vector over a `BTreeMap`
/// (which this was) for its size in a binary: ljos-web's kernel carries the
/// graph in wasm within a budget, and the B-tree's code was about 1.4 kB of
/// it (#1500). Nothing here needs a hasher, so it builds with no standard
/// library. What it costs is moving the entries after one put in or taken
/// out, which for a few entries is less than a B-tree's node walk.
pub(crate) struct Sparse {
    entries: Vec<(NodeId, u64)>,
}

impl Sparse {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The room the entries take, for the graph's byte census.
    pub(crate) fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    fn find(&self, n: NodeId) -> Result<usize, usize> {
        self.entries.binary_search_by(|&(key, _)| key.cmp(&n))
    }

    pub(crate) fn get(&self, n: NodeId) -> Option<u64> {
        self.find(n).ok().map(|at| self.entries[at].1)
    }

    /// Sets `n`'s number to `value`.
    pub(crate) fn insert(&mut self, n: NodeId, value: u64) {
        match self.find(n) {
            Ok(at) => self.entries[at].1 = value,
            Err(at) => self.entries.insert(at, (n, value)),
        }
    }

    /// Sets `n`'s number to `value` unless it has one.
    pub(crate) fn insert_absent(&mut self, n: NodeId, value: u64) {
        if let Err(at) = self.find(n) {
            self.entries.insert(at, (n, value));
        }
    }

    pub(crate) fn remove(&mut self, n: NodeId) {
        if let Ok(at) = self.find(n) {
            self.entries.remove(at);
        }
    }

    /// Keeps the entries of the nodes `keep` says to, in one pass.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(NodeId) -> bool) {
        self.entries.retain(|&(n, _)| keep(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slotmap::SlotMap;

    #[test]
    fn keeps_a_number_for_each_node_it_was_given() {
        let mut ids: SlotMap<NodeId, ()> = SlotMap::with_key();
        let nodes: Vec<NodeId> = (0..8).map(|_| ids.insert(())).collect();
        let mut map = Sparse::new();
        assert!(map.is_empty());
        for (k, &n) in nodes.iter().enumerate().rev() {
            map.insert(n, k as u64);
        }
        for (k, &n) in nodes.iter().enumerate() {
            assert_eq!(map.get(n), Some(k as u64));
        }
        map.insert_absent(nodes[3], 99);
        assert_eq!(map.get(nodes[3]), Some(3));
        map.insert(nodes[3], 99);
        assert_eq!(map.get(nodes[3]), Some(99));
        map.remove(nodes[3]);
        map.remove(nodes[3]);
        assert_eq!(map.get(nodes[3]), None);
        map.insert_absent(nodes[3], 7);
        assert_eq!(map.get(nodes[3]), Some(7));
        map.retain(|n| n != nodes[0]);
        assert_eq!(map.get(nodes[0]), None);
        assert_eq!(map.get(nodes[1]), Some(1));
        for &n in &nodes {
            map.remove(n);
        }
        assert!(map.is_empty());
    }
}
