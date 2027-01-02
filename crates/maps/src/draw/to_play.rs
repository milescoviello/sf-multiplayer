use super::Art;
use crate::assets::{AssetFiles, Placed};
use crate::extract::tree::TreeReader;
use crate::model::{Body, Collider, EffectNumbers, Joint, Node, NodeId, Part, Shape, Synced, Tree};
use crate::unity::{Result, fail};

/// The engine goes through what a file holds in the order of its numbers, and through what was made since in the order
/// of making. Two copies of a prefab have the same numbers.
fn in_the_order_of_making(made_as_number: i64, number_in_the_file: i64) -> i64 {
    const NUMBERS_IN_A_FILE: u32 = 32;
    (made_as_number << NUMBERS_IN_A_FILE) | number_in_the_file
}

pub struct MadeTree {
    pub tree: Tree,
    pub places_in_file: Vec<NodeId>,
    pub goes_at_once: Vec<NodeId>,
}

impl Art {
    pub fn tree_of(
        &self,
        files: &AssetFiles,
        numbers: &EffectNumbers,
        name: &str,
        placed: &[Placed],
    ) -> Result<MadeTree> {
        let mut reader = TreeReader::that_knows(&self.files, &files.spawnables, numbers);
        let (mut tree, places_in_file) = reader.tree_and_places(name, &files.hierarchy.arranged(placed))?;
        if let Some(effect) = reader.effects.first() {
            return fail(format!("{name} makes {}, which no map of the game does", effect.name));
        }
        let mut doomed = vec![];
        for (number, place) in places_in_file.iter().enumerate() {
            let Some(own) = placed.get(*place as usize) else { continue };
            let node = &mut tree.nodes[number];
            order(node, own.made_as_number.into());
            join_the_network(node, own);
            if own.has_lost_its_colliders {
                doomed.push(the_colliders_of(node, number as NodeId));
            } else {
                take_what_was_changed(node, own);
            }
        }
        let first_doomed = tree.nodes.len() as NodeId;
        tree.nodes.extend(doomed);
        let goes_at_once = (first_doomed..tree.nodes.len() as NodeId).collect();
        Ok(MadeTree { tree, places_in_file, goes_at_once })
    }
}

fn order(node: &mut Node, made_as_number: i64) {
    node.file_orders.iter_mut().for_each(|order| *order = in_the_order_of_making(made_as_number, *order));
    for part in &mut node.parts {
        match part {
            Part::Collider(Collider { file_order, .. })
            | Part::Body(Body { file_order, .. })
            | Part::Joint(Joint { file_order, .. }) => {
                *file_order = in_the_order_of_making(made_as_number, *file_order);
            }
            _ => {}
        }
    }
}

fn the_colliders_of(node: &mut Node, number: NodeId) -> Node {
    let mut own = Node {
        name: "editor collider".to_owned(),
        parent: Some(number),
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts: vec![],
        file_orders: vec![],
        ..*node
    };
    let parts = std::mem::take(&mut node.parts).into_iter().zip(std::mem::take(&mut node.file_orders));
    for (part, order) in parts {
        let side = if matches!(part, Part::Collider(_)) { &mut own } else { &mut *node };
        side.parts.push(part);
        side.file_orders.push(order);
    }
    own
}

fn join_the_network(node: &mut Node, placed: &Placed) {
    for part in &mut node.parts {
        if let Part::WeaponPickup { fly_up_after, .. } = part
            && placed.is_ground_weapon
        {
            *fly_up_after = f32::INFINITY;
        }
    }
    let Some(index) = placed.network_index else { return };
    let synced = node.parts.iter_mut().find_map(|part| if let Part::Synced(own) = part { Some(own) } else { None });
    if let Some(own) = synced {
        (own.index, own.sync_rotation) = (index, true);
        return;
    }
    let made_last = in_the_order_of_making(placed.made_as_number.into(), i64::from(u32::MAX));
    node.parts.push(Part::Synced(Synced { index, ..Synced::default() }));
    node.file_orders.push(made_last);
}

fn take_what_was_changed(node: &mut Node, placed: &Placed) {
    let mut joints = placed.joints.iter();
    let mut boxes = placed.box_collider.iter();
    for part in &mut node.parts {
        match part {
            Part::Joint(joint) => {
                let Some(there) = joints.next() else { continue };
                (joint.connected_anchor, joint.axis) = (there.connected_anchor, there.axis);
            }
            Part::Collider(Collider { shape: Shape::Box { center, size }, .. }) => {
                let Some(there) = boxes.next() else { continue };
                (*center, *size) = (there.center, there.size);
            }
            _ => {}
        }
    }
}
