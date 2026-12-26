use glam::{Quat, Vec3};
use sf_maps::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Place {
    pub const ORIGIN: Self = Self { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE };

    pub fn of(node: &Node) -> Self {
        let rotation = Quat::from_array(node.rotation).normalize();
        Self { position: node.position.into(), rotation, scale: node.scale.into() }
    }

    pub fn point(&self, local: Vec3) -> Vec3 {
        self.position + self.rotation * (self.scale * local)
    }

    #[must_use]
    pub fn child(&self, local: &Self) -> Self {
        Self {
            position: self.point(local.position),
            rotation: self.rotation * local.rotation,
            scale: self.scale * local.scale,
        }
    }
}

/// Parents come before their children in a tree.
pub fn places(tree: &Tree, root: Place) -> Vec<Place> {
    let mut placed: Vec<Place> = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        let parent = node.parent.map_or(root, |parent| placed[parent as usize]);
        placed.push(parent.child(&Place::of(node)));
    }
    placed
}
