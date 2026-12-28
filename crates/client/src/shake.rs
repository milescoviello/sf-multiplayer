use glam::Vec2;
use sf_maps::draw::ShakingCamera;
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, stored_rotation};

use crate::arena::Arena;

#[derive(Clone, Copy)]
pub(crate) struct View {
    from_the_ball: Vec3,
    multiplier: f32,
}

impl Arena {
    pub fn hang_the_camera(&mut self, camera: &ShakingCamera) {
        self.brawl.hang_the_camera(&mut self.stage, &camera.base);
        self.view = Some(View { from_the_ball: Vec3::from_array(camera.camera), multiplier: camera.multiplier });
    }

    pub fn shaken_by(&self) -> Vec2 {
        let (Some(view), Some(ball)) = (self.view, self.brawl.camera) else { return Vec2::ZERO };
        let Transform { position, rotation } = self.stage.scene.bodies[ball].pose();
        let rotation = stored_rotation(rotation);
        let ball = Object::new(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) }, []);
        let camera = ball.point(view.from_the_ball) * view.multiplier;
        Vec2::new(camera.z, camera.y)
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
        };
        let base = Tree { name: "Base".into(), nodes: vec![node] };
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        arena.hang_the_camera(&ShakingCamera { base, camera: [0.0; 3], multiplier: 2.0 });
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
