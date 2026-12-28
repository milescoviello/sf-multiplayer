use crate::level::Moment;

/// The game takes everything below the group out of its own parents, so a hit reaches every piece of the group.
pub fn gather(moment: &mut Moment) {
    let top = moment.node;
    for node in moment.below(top) {
        if node == top || moment.tree.nodes[node].parent == Some(top as sf_maps::NodeId) {
            continue;
        }
        let there = moment.object().taking_in(&moment.object_of(node));
        moment.give_to(node, top, there);
    }
}
