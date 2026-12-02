//! Handing an AccessKit adapter one pass's updates of a view with a graft
//! (ARCHITECTURE.md §14), the same on every platform.
//!
//! An adapter takes an update only while a service reads its tree, and a
//! service can begin to read between two of the host's calls: the adapter
//! then makes the next update it is given its whole tree. That must be
//! egui's, with the graft node in it; the scene's tree alone is a subtree
//! under a node the adapter does not have.

use egui::accesskit::TreeUpdate;
use ljos_egui::GraftUpdates;

/// An AccessKit adapter as a host hands it its tree.
pub(crate) trait Adapter {
    /// Gives the adapter `update`, made only if a service reads its tree.
    fn update_if_active(&mut self, update: impl FnOnce() -> TreeUpdate);
}

/// Sends `updates`. `sent_root` is the last egui tree the adapter took,
/// so an unchanged one is not sent again; `told` whether it has the
/// scene's tree, as `graft_updates` made `updates` with it. Whether
/// another pass is wanted to say where the focus is.
pub(crate) fn send(
    adapter: &mut impl Adapter,
    updates: GraftUpdates,
    sent_root: &mut Option<TreeUpdate>,
    told: &mut bool,
) -> bool {
    if updates.grafted.is_none() && sent_root.as_ref() == Some(&updates.root) {
        return false;
    }
    let mut took = false;
    adapter.update_if_active(|| {
        took = true;
        updates.root.clone()
    });
    if !took {
        // Nothing reads the tree, or a service began to after the call:
        // the next pass sends egui's tree and the scene's whole, in turn.
        // That pass waits for a cause of its own (the activation's, or a
        // change): the focus has nobody to be told to, and asking for it
        // here would ask again every pass while nothing reads.
        *sent_root = None;
        *told = false;
        return false;
    }
    *sent_root = Some(updates.root);
    if let Some(grafted) = updates.grafted {
        adapter.update_if_active(|| grafted);
    }
    updates.again
}

impl Adapter for accesskit_winit::Adapter {
    fn update_if_active(&mut self, update: impl FnOnce() -> TreeUpdate) {
        accesskit_winit::Adapter::update_if_active(self, update);
    }
}

#[cfg(all(feature = "android", target_os = "android"))]
impl Adapter for accesskit_android::InjectingAdapter {
    fn update_if_active(&mut self, update: impl FnOnce() -> TreeUpdate) {
        accesskit_android::InjectingAdapter::update_if_active(self, update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::{Node, NodeId, Role, TreeId, TreeInfo, Uuid};

    /// AccessKit's adapter, as far as what it takes: nothing while no
    /// service reads its tree, then every update, the first of them made
    /// its whole tree.
    #[derive(Default)]
    struct Fake {
        /// A service begins to read before this call.
        activates: Option<usize>,
        calls: usize,
        active: bool,
        updates: Vec<TreeUpdate>,
    }

    impl Adapter for Fake {
        fn update_if_active(&mut self, update: impl FnOnce() -> TreeUpdate) {
            if self.activates == Some(self.calls) {
                self.active = true;
            }
            self.calls += 1;
            if self.active {
                self.updates.push(update());
            }
        }
    }

    fn root() -> TreeUpdate {
        TreeUpdate {
            nodes: vec![
                (NodeId(1), {
                    let mut node = Node::new(Role::Window);
                    node.set_children([NodeId(2)]);
                    node
                }),
                (NodeId(2), Node::new(Role::GenericContainer)),
            ],
            tree: Some(TreeInfo::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        }
    }

    fn grafted() -> TreeUpdate {
        let id = TreeId(Uuid::from_u128(7));
        TreeUpdate {
            nodes: vec![(NodeId(1), Node::new(Role::Button))],
            tree: Some(TreeInfo::new(NodeId(1))),
            tree_id: id,
            focus: NodeId(1),
        }
    }

    /// What `graft_updates` makes of an unchanged scene whose focus egui
    /// put on the graft node: the scene's whole tree, and one more pass
    /// for the focus, to an adapter not told it.
    fn unchanged_pass(told: &mut bool) -> GraftUpdates {
        let first = !std::mem::replace(told, true);
        GraftUpdates {
            root: root(),
            grafted: first.then(grafted),
            again: first,
        }
    }

    fn pass() -> GraftUpdates {
        GraftUpdates {
            root: root(),
            grafted: Some(grafted()),
            again: false,
        }
    }

    #[test]
    fn a_service_that_begins_to_read_between_the_two_updates_gets_eguis_tree_first() {
        let mut adapter = Fake {
            activates: Some(1),
            ..Fake::default()
        };
        // As `graft_updates` leaves it, having handed over the scene's tree.
        let (mut sent_root, mut told) = (None, true);
        send(&mut adapter, pass(), &mut sent_root, &mut told);
        let ids: Vec<_> = adapter.updates.iter().map(|u| u.tree_id).collect();
        assert!(
            ids.is_empty(),
            "the scene's tree was made the whole tree of an adapter with no egui tree: {ids:?}"
        );
        // Nothing was taken, so the next pass sends both again, the scene's
        // tree whole.
        assert_eq!(sent_root, None);
        assert!(!told);
        send(&mut adapter, pass(), &mut sent_root, &mut told);
        let ids: Vec<_> = adapter.updates.iter().map(|u| u.tree_id).collect();
        assert_eq!(ids, [TreeId::ROOT, grafted().tree_id]);
        assert_eq!(sent_root, Some(root()));
    }

    #[test]
    fn an_adapter_nobody_reads_is_sent_its_tree_once_someone_does() {
        let mut adapter = Fake::default();
        // As `graft_updates` leaves it, having handed over the scene's tree.
        let (mut sent_root, mut told) = (None, true);
        send(&mut adapter, pass(), &mut sent_root, &mut told);
        assert!(adapter.updates.is_empty());
        adapter.active = true;
        send(
            &mut adapter,
            GraftUpdates {
                root: root(),
                grafted: None,
                again: false,
            },
            &mut sent_root,
            &mut told,
        );
        assert_eq!(
            adapter.updates.len(),
            1,
            "egui's unchanged tree was not sent"
        );
    }

    #[test]
    fn an_adapter_nobody_reads_asks_for_no_pass_while_nothing_changes() {
        let mut adapter = Fake::default();
        let (mut sent_root, mut told) = (None, false);
        for pass in 0..4 {
            let updates = unchanged_pass(&mut told);
            let again = send(&mut adapter, updates, &mut sent_root, &mut told);
            assert!(!again, "pass {pass} asked for another with nothing read");
        }
        assert!(adapter.updates.is_empty());
        // Once a service reads, the next pass tells it both trees and asks
        // the one pass that says where the focus is.
        adapter.active = true;
        let updates = unchanged_pass(&mut told);
        assert!(send(&mut adapter, updates, &mut sent_root, &mut told));
        let ids: Vec<_> = adapter.updates.iter().map(|u| u.tree_id).collect();
        assert_eq!(ids, [TreeId::ROOT, grafted().tree_id]);
        let updates = unchanged_pass(&mut told);
        assert!(!send(&mut adapter, updates, &mut sent_root, &mut told));
    }

    #[test]
    fn an_unchanged_tree_is_not_sent_again() {
        let mut adapter = Fake {
            active: true,
            ..Fake::default()
        };
        // As `graft_updates` leaves it, having handed over the scene's tree.
        let (mut sent_root, mut told) = (None, true);
        send(&mut adapter, pass(), &mut sent_root, &mut told);
        let unchanged = GraftUpdates {
            root: root(),
            grafted: None,
            again: false,
        };
        send(&mut adapter, unchanged, &mut sent_root, &mut told);
        assert_eq!(adapter.updates.len(), 2);
    }
}
