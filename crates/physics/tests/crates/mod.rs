use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::{Balance, Body, BodyId, Combine, Form, Locks, Scene, Settings, Shape, ShapeId, Sleep, Surface};

pub const SURFACE: Surface = Surface {
    static_friction: 0.6,
    dynamic_friction: 0.6,
    bounce: 0.0,
    friction_combine: Combine::Average,
    bounce_combine: Combine::Average,
};
pub const HALF: Vec3 = vec3(0.5, 0.5, 0.5);

pub fn at(x: f32, y: f32) -> Transform {
    Transform { rotation: Quat::IDENTITY, position: vec3(x, y, 0.0) }
}

pub fn crate_at(scene: &mut Scene, x: f32, y: f32) -> BodyId {
    let form = Form::Box { half: HALF };
    let mut body = Body {
        center_to_world: at(x, y),
        center_in_body: Transform::IDENTITY,
        center_before: None,
        velocity: Vec3::ZERO,
        spin: Vec3::ZERO,
        mass: 20.0,
        inverse_mass: 0.05,
        inverse_inertia: vec3(1.0, 1.0, 1.0),
        drag: 0.0,
        spin_drag: 0.05,
        top_spin: 7.0,
        locks: Locks::default(),
        gravity: true,
        is_kinematic: false,
        layer: 0,
        push: Vec3::ZERO,
        spin_push: Vec3::ZERO,
        kick: Vec3::ZERO,
        spin_kick: Vec3::ZERO,
        sleep: Sleep::default(),
    };
    body.set_balance(&Balance::of(20.0, [(&form, Transform::IDENTITY)]));
    let body = scene.add(body);
    box_of(scene, Some(body), Transform::IDENTITY, HALF);
    body
}

pub fn box_of(scene: &mut Scene, body: Option<BodyId>, place: Transform, half: Vec3) -> ShapeId {
    scene.add_shape(Shape {
        body,
        layer: 0,
        place,
        form: Form::Box { half },
        surface: SURFACE,
        is_trigger: false,
        hears_lasting_touches: true,
    })
}

pub fn floor() -> Scene {
    let mut scene = Scene::new(Settings::default());
    box_of(&mut scene, None, at(0.0, -0.5), vec3(20.0, 0.5, 20.0));
    scene
}

pub fn run(scene: &mut Scene, steps: usize) {
    (0..steps).for_each(|_| scene.step());
}

pub fn height(scene: &Scene, body: BodyId) -> f32 {
    scene.bodies[body].pose().position.y
}
