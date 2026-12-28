use crate::constraint::Mover;
use crate::limits;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::rows::{Row, Rows};
use crate::sse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freedom {
    Locked,
    Limited,
    Free,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub spring: f32,
    pub damper: f32,
    pub most_force: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Give {
    pub spring: f32,
    pub damper: f32,
}

impl Give {
    #[must_use]
    pub fn is_soft(self) -> bool {
        self.spring > 0.0 || self.damper > 0.0
    }
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub bodies: [Option<usize>; 2],
    pub bodies_collide: bool,
    pub frames_in_body: [Transform; 2],
    pub linear: [Freedom; 3],
    pub twist: Freedom,
    pub swing: [Freedom; 2],
    pub linear_limit: f32,
    pub twist_limits: [f32; 2],
    pub swing_limits: [f32; 2],
    pub linear_give: Give,
    pub twist_give: Give,
    pub swing_give: Give,
    pub twist_drive: Drive,
    pub swing_drive: Drive,
    pub target: Quat,
    pub projection_distance: Option<f32>,
}

pub struct Frames {
    pub a: Transform,
    pub b: Transform,
    pub b_in_a: Transform,
    pub axes_a: [Vec3; 3],
    pub axes_b: [Vec3; 3],
}

impl Frames {
    fn of([a, b]: [&Mover; 2], in_centers: &[Transform; 2]) -> Self {
        let frame_a = a.center.child(&in_centers[0]);
        let mut frame_b = b.center.child(&in_centers[1]);
        if dot4(frame_a.rotation, frame_b.rotation) < 0.0 {
            frame_b.rotation = frame_b.rotation * -1.0;
        }
        let b_in_a = Transform {
            position: frame_a.rotation.rotate_inverse(frame_b.position - frame_a.position),
            rotation: frame_a.rotation.conjugate() * frame_b.rotation,
        };
        let axes = |rotation| Mat33::from_quat(rotation).columns;
        Frames { axes_a: axes(frame_a.rotation), axes_b: axes(frame_b.rotation), a: frame_a, b: frame_b, b_in_a }
    }
}

impl Joint {
    pub fn rows(
        &self,
        bodies: [Option<usize>; 2],
        [a, b]: [&Mover; 2],
        frames_in_centers: &[Transform; 2],
        seconds: f32,
    ) -> Rows {
        let frames = Frames::of([a, b], frames_in_centers);
        let arms = [frames.b.position - a.center.position, frames.b.position - b.center.position];
        let mut drives = Vec::new();
        self.drives(&frames, &mut drives);
        let mut limits = Vec::new();
        limits::turning(self, &frames, &mut limits);
        limits::moving(self, &frames, arms, &mut limits);
        let (soft, limits): (Vec<Row>, Vec<Row>) = limits.into_iter().partition(Row::is_soft);
        drives.extend(soft);
        let mut locks = Vec::new();
        self.locks(&frames, arms, &mut locks);
        Rows::new(bodies, [a, b], &drives, locks, limits, seconds)
    }

    fn drives(&self, frames: &Frames, rows: &mut Vec<Row>) {
        let is_on = |drive: Drive| drive.spring != 0.0 || drive.damper != 0.0;
        let target = if dot4(frames.b_in_a.rotation, self.target) > 0.0 { self.target } else { self.target * -1.0 };
        let off = target.conjugate() * frames.b_in_a.rotation;
        if is_on(self.twist_drive) && self.twist != Freedom::Locked {
            rows.push(Row::turning(frames.axes_b[0], -2.0 * off.x).driven(self.twist_drive));
        }
        if is_on(self.swing_drive) {
            let error = off.rotate(vec3(1.0, 0.0, 0.0));
            if self.swing[0] != Freedom::Locked {
                rows.push(Row::turning(frames.axes_b[1], error.z).driven(self.swing_drive));
            }
            if self.swing[1] != Freedom::Locked {
                rows.push(Row::turning(frames.axes_b[2], -error.y).driven(self.swing_drive));
            }
        }
    }

    fn locks(&self, frames: &Frames, arms: [Vec3; 2], rows: &mut Vec<Row>) {
        let turning = [self.twist, self.swing[0], self.swing[1]];
        if turning.contains(&Freedom::Locked) {
            let axes = turning_axes(frames.a.rotation, frames.b.rotation);
            let off = frames.a.rotation.conjugate() * frames.b.rotation;
            for ((axis, error), freedom) in axes.into_iter().zip([off.x, off.y, off.z]).zip(turning) {
                if freedom == Freedom::Locked {
                    rows.push(Row::turning(axis, -error));
                }
            }
        }
        let offset = frames.b_in_a.position;
        for ((axis, error), freedom) in frames.axes_a.into_iter().zip([offset.x, offset.y, offset.z]).zip(self.linear) {
            if freedom == Freedom::Locked {
                rows.push(Row::moving(axis, arms, -error));
            }
        }
    }
}

fn dot4(a: Quat, b: Quat) -> f32 {
    sse::dot4(a, b)
}

fn turning_axes(a: Quat, b: Quat) -> [Vec3; 3] {
    let (va, vb) = (vec3(a.x, a.y, a.z), vec3(b.x, b.y, b.z));
    let c = vb * a.w + va * b.w;
    let d = a.w * b.w - va.dot(vb);
    [
        (va * vb.x + vb * va.x + vec3(d, c.z, -c.y)) * 0.5,
        (va * vb.y + vb * va.y + vec3(-c.z, d, c.x)) * 0.5,
        (va * vb.z + vb * va.z + vec3(c.y, -c.x, d)) * 0.5,
    ]
}
