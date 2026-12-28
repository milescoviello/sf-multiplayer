use sf_maps::draw::{Node, Scene};
use sf_maps::{Collider, Shape, Surface};

pub fn floor(height: f32) -> Scene {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let surface = Surface::default();
    let collider = Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None };
    let node = Node {
        name: "Floor".into(),
        parent: None,
        active: true,
        position: [0.0, height, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [10.0, 1.0, 80.0],
        scripts: vec![],
        network_index: None,
        weapon: None,
        layer: 0,
        mass: None,
        colliders: vec![collider],
    };
    Scene { nodes: vec![node], spawn_points: vec![[0.0, 0.0, 6.0], [0.0, 0.0, -6.0]], ..Scene::default() }
}
