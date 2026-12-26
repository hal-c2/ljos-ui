//! What made what change in the last rounds before the re-run cap, to find
//! the binding a loop goes through that no mark can follow.
//!
//! A loop that goes through an effect (a view's layout pass that writes the
//! content's height a binding of the view reads) has no cycle in the graph:
//! what an effect writes is no edge. Such a loop is a run of the effect
//! after another, up to [`Options::max_reruns_per_flush`]. Who writes what
//! is kept for the last of those rounds only, so a flush whose effects run a
//! few times pays nothing for it.
//!
//! [`Options::max_reruns_per_flush`]: crate::Options::max_reruns_per_flush

use alloc::vec;
use alloc::vec::Vec;

use crate::types::NodeId;

/// A binding held for the rest of a flush because a loop goes through it.
pub(crate) struct Held {
    /// How deep the flush at whose end it is let go is nested.
    pub(crate) depth: u32,
    pub(crate) node: NodeId,
    /// The way round, from `node`: each follows the next.
    pub(crate) cycle: Vec<NodeId>,
}

/// Kept while a flush is near the re-run cap, or past it.
#[derive(Default)]
pub(crate) struct Trace {
    /// Each property that changed, with the node whose run wrote it, or the
    /// property itself: a binding's own result, or a write from outside.
    /// Sorted, each pair once.
    wrote: Vec<(NodeId, NodeId)>,
    /// How many runs past the cap the nodes have, for the rest of a loop to
    /// settle in once the binding it went through is held.
    pub(crate) more: u32,
    /// Runs a loop was given for its first binding to come to the value it
    /// is to keep.
    waits: u32,
    /// The nodes at the cap that only hear a loop, and how often each was
    /// given more runs for the loop to end in.
    hearers: Vec<(NodeId, u32)>,
    pub(crate) held: Vec<Held>,
}

impl Trace {
    /// How many of the last runs before a cap of `cap` are traced.
    pub(crate) fn rounds(cap: u32) -> u32 {
        (cap / 20).max(2).min(cap)
    }

    pub(crate) fn changed(&mut self, n: NodeId, by: NodeId) {
        if let Err(at) = self.wrote.binary_search(&(n, by)) {
            self.wrote.insert(at, (n, by));
        }
    }

    /// Whether a loop that is to end goes on for a run more. A round takes a
    /// run of each effect it goes through, two for a control that shows its
    /// text; one that is never where it is waited for ends all the same.
    pub(crate) fn wait(&mut self) -> bool {
        self.waits += 1;
        self.waits <= 8
    }

    /// Whether `n`, which goes round no loop itself, goes on for some runs
    /// more: what it hears ends when the loop does, whose own effects are
    /// at the cap by then too. A second cap's worth at most, for changes
    /// that come from outside the graph.
    pub(crate) fn hears_on(&mut self, n: NodeId, cap: u32) -> bool {
        let at = match self.hearers.iter().position(|h| h.0 == n) {
            Some(at) => at,
            None => {
                self.hearers.push((n, 0));
                self.hearers.len() - 1
            }
        };
        let times = &mut self.hearers[at].1;
        *times += 1;
        // A cap of none traces no round and gives no more runs either.
        cap.checked_div(Self::rounds(cap))
            .is_some_and(|most| *times <= most)
    }

    /// Forgets the rounds so far: a loop they show is ended.
    pub(crate) fn forget(&mut self) {
        self.wrote.clear();
        self.waits = 0;
    }

    /// The binding held last of those that are to be let go at the end of a
    /// flush nested `depth` deep.
    pub(crate) fn let_go(&mut self, depth: u32) -> Option<Held> {
        let at = self.held.iter().rposition(|h| h.depth >= depth)?;
        Some(self.held.remove(at))
    }

    fn writers(&self, n: NodeId) -> impl Iterator<Item = NodeId> {
        let from = self.wrote.partition_point(|w| w.0 < n);
        self.wrote[from..]
            .iter()
            .take_while(move |w| w.0 == n)
            .map(|w| w.1)
    }

    pub(crate) fn has_changed(&self, n: NodeId) -> bool {
        self.writers(n).next().is_some()
    }

    /// The way round from the nearest node behind `n` that `ends` a loop
    /// and that `n`'s own runs change again: that node, then what it
    /// follows, each following the next, through `n` and back. `sources`
    /// are what a node read in its last run.
    pub(crate) fn round(
        &self,
        n: NodeId,
        sources: impl Fn(NodeId) -> Vec<NodeId>,
        ends: impl Fn(NodeId) -> bool,
    ) -> Option<Vec<NodeId>> {
        // What had a part in `n`'s runs, nearest first, each with the place
        // of the one it was found from.
        let mut behind: Vec<(NodeId, usize)> = vec![(n, 0)];
        // Where each is in `behind`, by node.
        let mut places: Vec<(NodeId, usize)> = vec![(n, 0)];
        // (cause, what it had a part in), as places.
        let mut links: Vec<(usize, usize)> = Vec::new();
        let mut at = 0;
        while let Some(&(m, _)) = behind.get(at) {
            let mut causes: Vec<NodeId> = self.writers(m).filter(|w| *w != m).collect();
            // What it read had a part in what it gave, unless it is a plain
            // value, which has no sources.
            causes.extend(sources(m).into_iter().filter(|s| self.has_changed(*s)));
            for c in causes {
                let place = match places.binary_search_by(|p| p.0.cmp(&c)) {
                    Ok(k) => places[k].1,
                    Err(k) => {
                        places.insert(k, (c, behind.len()));
                        behind.push((c, at));
                        behind.len() - 1
                    }
                };
                links.push((place, at));
            }
            at += 1;
        }
        // From each that `n` had a part in, the next on the way to `n`.
        links.sort_unstable();
        let mut next: Vec<Option<usize>> = vec![None; behind.len()];
        let mut reached = vec![0];
        let mut at = 0;
        while let Some(&cause) = reached.get(at) {
            let from = links.partition_point(|l| l.0 < cause);
            for &(_, m) in links[from..].iter().take_while(|l| l.0 == cause) {
                if next[m].is_none() {
                    next[m] = Some(cause);
                    if m != 0 {
                        reached.push(m);
                    }
                }
            }
            at += 1;
        }
        let first = (0..behind.len()).find(|&k| next[k].is_some() && ends(behind[k].0))?;
        let mut way = vec![first];
        let mut k = next[first]?;
        while k != 0 {
            way.push(k);
            k = next[k]?;
        }
        if first != 0 {
            way.push(0);
            let mut out = Vec::new();
            let mut k = behind[first].1;
            while k != 0 {
                out.push(k);
                k = behind[k].1;
            }
            for k in out.into_iter().rev() {
                // Met on the way there already: the loop is shorter.
                match way.iter().position(|&w| w == k) {
                    Some(met) => way.truncate(met + 1),
                    None => way.push(k),
                }
            }
        }
        Some(way.into_iter().map(|k| behind[k].0).collect())
    }
}
