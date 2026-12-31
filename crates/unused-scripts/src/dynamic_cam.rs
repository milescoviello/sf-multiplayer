use sf_maps::{Curve, evaluate};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{clamp, distance, lerp};

const DEPTH: f32 = -5.0;
const PER_SECOND: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct Hip {
    pub position: Vec3,
    pub camera_importance: f32,
}

#[derive(Clone, Debug)]
pub struct DynamicCam {
    pub camera_allowed_movement: Curve,
    pub orthographic_size: f32,
    pub position: Vec3,
}

fn times(vector: Vec3, factor: f32) -> Vec3 {
    vector.map(|part| part * factor)
}

fn lerp_all(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share))
}

impl DynamicCam {
    pub fn update(&mut self, hips: &[Hip], in_fight: bool, delta_time: f32) {
        const WIDEST: f32 = 10.0;
        if hips.len() < 2 {
            return;
        }
        let place = |hip: &Hip| times(hip.position, hip.camera_importance);
        let pairs = hips.iter().flat_map(|one| hips.iter().map(move |other| distance(place(one), place(other))));
        let farthest = pairs.fold(0.0_f32, |farthest, own| if farthest < own { own } else { farthest });
        let wanted = if in_fight { clamp((5.0 + f64::from(farthest) / 5.0) as f32, 0.0, WIDEST) } else { WIDEST };
        self.orthographic_size = lerp(self.orthographic_size, wanted, delta_time * PER_SECOND);
    }

    pub fn fixed_update(&mut self, hips: &[Hip], in_fight: bool, delta_time: f32) {
        let movement = evaluate(&self.camera_allowed_movement, self.orthographic_size);
        let (mut middle, mut importance) = (Vec3::ZERO, 0.0_f32);
        for hip in hips {
            let above = hip.position - vec3(0.0, 1.0, 0.0);
            middle += times(times(above, movement), hip.camera_importance);
            importance += hip.camera_importance;
        }
        let from = Vec3 { x: DEPTH, ..self.position };
        let to =
            if in_fight { Vec3 { x: DEPTH, ..middle.map(|part| part / importance) } } else { vec3(DEPTH, 0.0, 0.0) };
        self.position = lerp_all(from, to, delta_time * PER_SECOND);
    }
}
