use sf_maps::{Part, Tree};
use sf_physics::ShapeId;
use sf_physics::math::Transform;
use sf_stage::{Added, Stage};

use crate::shots::{Bullet, Flight};

#[derive(Clone, Debug)]
pub struct SolidShot {
    tree: Tree,
    added: Added,
    root: Transform,
}

pub(crate) fn solid_parts(shot: &Tree) -> Option<Tree> {
    let is_active = |node: usize| {
        let mut above =
            std::iter::successors(Some(node), |node| shot.nodes[*node].parent.map(|parent| parent as usize));
        above.all(|node| shot.nodes[node].active)
    };
    let is_solid = |part: &Part| matches!(part, Part::Collider(own) if own.enabled && !own.trigger);
    let mut solid = shot.clone();
    for (node, own) in solid.nodes.iter_mut().enumerate() {
        let is_here = is_active(node);
        own.parts.retain(|part| is_here && is_solid(part));
    }
    solid.nodes.iter().any(|node| !node.parts.is_empty()).then_some(solid)
}

impl SolidShot {
    pub(crate) fn load(mut tree: Tree, stage: &mut Stage, root: Transform, layer: Option<u8>) -> Self {
        for node in tree.nodes.iter_mut().filter(|node| !node.parts.is_empty()) {
            node.layer = layer.unwrap_or(node.layer);
        }
        let added = stage.load(&tree, Some(root));
        Self { tree, added, root }
    }

    pub(crate) fn follow(&mut self, stage: &mut Stage, bullet: &Bullet, flight: &Flight) {
        if flight.node == 0 {
            let place = Transform { position: bullet.at, rotation: bullet.turn };
            if std::mem::replace(&mut self.root, place) != place {
                stage.move_colliders(&self.tree, place, &self.added, 0);
            }
        } else {
            stage.put(&mut self.tree, self.root, &self.added, (flight.node, bullet.own));
        }
    }

    pub(crate) fn remove(&mut self, stage: &mut Stage, node: usize) {
        if self.tree.nodes[node].active {
            stage.set_active(&mut self.tree, Some(self.root), &mut self.added, (node, false));
        }
    }

    pub(crate) fn has_shape_below(&self, node: usize, shape: ShapeId) -> bool {
        let above = |node: &usize| self.tree.nodes[*node].parent.map(|parent| parent as usize);
        self.added.node_of(shape).is_some_and(|own| std::iter::successors(Some(own), above).any(|own| own == node))
    }
}
