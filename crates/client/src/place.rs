use glam::{Affine3A, Quat, Vec3};
use sf_maps::draw::Scene;

const BACKGROUND_AT: Vec3 = Vec3::new(15.0, 0.0, 0.0);

pub struct Placed {
    pub world: Vec<Affine3A>,
    pub shown: Vec<bool>,
}

impl Placed {
    pub fn of(scene: &Scene) -> Self {
        let mut world: Vec<Affine3A> = Vec::with_capacity(scene.nodes.len());
        let mut shown: Vec<bool> = Vec::with_capacity(scene.nodes.len());
        for node in &scene.nodes {
            let has = |script: &str| node.scripts.iter().any(|name| &**name == script);
            let position = if has("MapInfo") { Vec3::ZERO } else { Vec3::from(node.position) };
            let local =
                Affine3A::from_scale_rotation_translation(node.scale.into(), Quat::from_array(node.rotation), position);
            let mut placed = node.parent.map_or(local, |parent| world[parent] * local);
            if has("BackGround") {
                placed.translation = BACKGROUND_AT.into();
            }
            world.push(placed);
            shown.push(node.active && node.parent.is_none_or(|parent| shown[parent]));
        }
        Self { world, shown }
    }
}
