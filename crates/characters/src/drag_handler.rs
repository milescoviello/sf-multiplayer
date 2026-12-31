use serde::{Deserialize, Serialize};
use sf_physics::{Body, script};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DragHandler {
    start_drag: f32,
    start_angular_drag: f32,
    pub extra_drag: f32,
    is_fallen: bool,
}

impl DragHandler {
    pub(crate) fn of(body: &Body) -> Self {
        Self { start_drag: body.drag, start_angular_drag: body.spin_drag, extra_drag: 0.0, is_fallen: false }
    }

    pub(crate) fn update(&mut self, body: &mut Body, seconds: f32, unscaled_seconds: f32) {
        const PER_SECOND: f32 = 5.0;
        const EXTRA_LOST_PER_SECOND: f64 = 25.0;
        let toward = |now: f32, wanted: f32| script::lerp(now, wanted, unscaled_seconds * PER_SECOND);
        let standing = [self.start_drag + self.extra_drag, self.start_angular_drag + self.extra_drag];
        let [drag, angular_drag] = if self.is_fallen { [0.0; 2] } else { standing };
        (body.drag, body.spin_drag) = (toward(body.drag, drag), toward(body.spin_drag, angular_drag));
        if self.extra_drag > 0.0 {
            self.extra_drag = (f64::from(self.extra_drag) - f64::from(seconds) * EXTRA_LOST_PER_SECOND) as f32;
        } else {
            self.extra_drag = 0.0;
        }
    }

    pub(crate) fn set_drag_now(body: &mut Body, drag: f32) {
        (body.drag, body.spin_drag) = (drag, drag);
    }

    pub fn set_drag(&mut self) {
        if self.is_fallen { self.set_fallen_drag() } else { self.set_standing_drag() }
    }

    pub fn set_fallen_drag_now(body: &mut Body) {
        (body.drag, body.spin_drag) = (0.0, 0.0);
    }

    pub(crate) fn set_fallen_drag(&mut self) {
        self.is_fallen = true;
    }

    pub(crate) fn set_standing_drag(&mut self) {
        self.is_fallen = false;
    }
}
