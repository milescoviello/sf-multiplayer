use glam::Vec2;
use sf_maps::PhysicsSettings;
use sf_maps::draw::ShakingCamera;
use sf_physics::BodyId;
use sf_physics::math::{Vec3, vec3};
use sf_stage::Stage;

const RIGHT: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

pub struct Shake {
    stage: Stage,
    ball: BodyId,
    camera: Vec3,
    multiplier: f32,
    ahead: f32,
}

impl Shake {
    pub fn new(from: &ShakingCamera, settings: &PhysicsSettings) -> Option<Self> {
        const TOP_SPIN: f32 = 10_000.0;
        let mut stage = Stage::new(settings);
        let ball = stage.add(&from.base, None).into_iter().flatten().next()?;
        stage.scene.bodies[ball].top_spin = TOP_SPIN;
        let camera = Vec3::from_array(from.camera);
        Some(Self { stage, ball, camera, multiplier: from.multiplier, ahead: 0.0 })
    }

    fn kick(&mut self, toward: Vec3) {
        const STRENGTH: f32 = 5.0;
        const PER_SPEED: f32 = 10.0;
        let flat = vec3(0.0, toward.y, toward.z);
        let length = flat.magnitude();
        if length == 0.0 {
            return;
        }
        let ball = &mut self.stage.scene.bodies[self.ball];
        let calmed = (ball.velocity.magnitude() * PER_SPEED).max(1.0);
        ball.kick += flat * (toward.magnitude() * STRENGTH / length / calmed);
        ball.sleep.disturb();
    }

    fn settle(&mut self, is_slow: bool) {
        const KEPT_IN_SLOW_TIME: f32 = 0.95;
        const PULLS_BACK: f32 = 100_000.0;
        let seconds = self.stage.scene.settings.step_seconds;
        let ball = &mut self.stage.scene.bodies[self.ball];
        if is_slow {
            (ball.velocity, ball.spin) = (ball.velocity * KEPT_IN_SLOW_TIME, ball.spin * KEPT_IN_SLOW_TIME);
        }
        let forward = ball.pose().rotation.rotate(FORWARD);
        let degrees = forward.dot(RIGHT).clamp(-1.0, 1.0).acos().to_degrees();
        ball.spin_push += forward.cross(RIGHT) * (degrees * PULLS_BACK * seconds);
        ball.sleep.disturb();
    }

    pub fn step(&mut self, kicks: &[Vec3], seconds: f32, is_slow: bool) -> Vec2 {
        for kick in kicks {
            self.kick(*kick);
        }
        self.ahead += seconds;
        while self.ahead >= self.stage.scene.settings.step_seconds {
            self.ahead -= self.stage.scene.settings.step_seconds;
            self.settle(is_slow);
            self.stage.step();
        }
        let camera = self.stage.scene.bodies[self.ball].pose().point(self.camera) * self.multiplier;
        Vec2::new(camera.z, camera.y)
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::ShakingCamera;
    use sf_maps::{Body, Node, Part, PhysicsSettings, Tree};
    use sf_physics::math::vec3;

    use super::Shake;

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
        let camera = ShakingCamera { base, camera: [0.0; 3], multiplier: 2.0 };
        let mut shake = Shake::new(&camera, &PhysicsSettings::default()).expect("a body to shake");
        let step = shake.stage.scene.settings.step_seconds;
        assert_eq!(shake.step(&[], step, false).length(), 0.0);
        let first = shake.step(&[vec3(9.0, 0.0, 1.0)], step, false);
        assert!(first.x > 0.0 && first.y == 0.0, "{first}");
        let more = shake.step(&[vec3(9.0, 0.0, 1.0)], step, false) - first * 2.0;
        assert!(more.x > 0.0 && more.x < first.x / 2.0, "{more} after {first}");
    }
}
