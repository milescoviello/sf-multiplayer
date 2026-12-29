use glam::Vec2;
use sf_maps::draw::ShakingCamera;

use crate::arena::Arena;

impl Arena {
    pub fn hang_the_camera(&mut self, camera: &ShakingCamera) {
        self.brawl.hang_the_camera(&mut self.stage, camera);
    }

    pub fn shaken_by(&self) -> Vec2 {
        self.brawl.camera.map_or(Vec2::ZERO, |camera| {
            let place = camera.place(&self.stage.scene);
            Vec2::new(place.z, place.y)
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use sf_characters::puppet::puppet;
    use sf_maps::draw::ShakingCamera;
    use sf_maps::{Body, Node, Part, PhysicsSettings, Tree};

    use crate::arena::Arena;

    #[test]
    fn a_kick_moves_the_view_along_it_and_a_ball_on_the_move_takes_less() {
        let body = Body {
            file_order: 0,
            mass: 1.0,
            drag: 0.0,
            angular_drag: 0.0,
            gravity: false,
            kinematic: false,
            is_smoothed: false,
            constraints: 0,
        };
        let node = Node {
            name: "Base".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![Part::Body(body)],
            file_orders: vec![],
        };
        let base = Tree { name: "Base".into(), nodes: vec![node] };
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        arena.hang_the_camera(&ShakingCamera { base, camera: [0.0; 3], stand: [0.0; 3], multiplier: 2.0 });
        let step = arena.stage.scene.settings.step_seconds;
        arena.step(step, 1.0);
        assert_eq!(arena.shaken_by(), Vec2::ZERO);
        let mut kick = || {
            arena.shake(Vec2::X);
            let before = arena.shaken_by();
            arena.step(step, 1.0);
            arena.shaken_by() - before
        };
        let (first, second) = (kick(), kick());
        assert!(first.x == 0.0 && first.y > 0.0, "{first}");
        assert!(second.y > first.y && second.y < first.y * 1.5, "{second} after {first}");
    }
}
