use sf_maps::draw::Frame;
use sf_physics::math::{Vec3, vec3};

use crate::board::branch::Branch;
use crate::board::rect_transform::RectTransform;

pub fn late_update(transform: &mut Branch) {
    transform.put_at(Vec3::ZERO);
}

pub struct CanvasAtTheOrigin {
    rect: RectTransform,
    local_position: Option<Vec3>,
}

impl CanvasAtTheOrigin {
    pub fn of(frame: Frame) -> Self {
        Self { rect: RectTransform::without_a_parent(frame), local_position: None }
    }

    pub fn late_update(&mut self, transform: &mut Branch) {
        let from = self.local_position.unwrap_or(transform.local_position());
        late_update(transform);
        let to = transform.local_position();
        if from != to {
            let [x, y] = self.rect.set_local_position([to.x, to.y]);
            transform.set_local_position(vec3(x, y, to.z));
        }
        self.local_position = Some(transform.local_position());
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Quat, vec3};
    use sf_physics::unity::Local;

    use super::{Branch, CanvasAtTheOrigin, late_update};
    use crate::answers::compare;
    use sf_maps::draw::Frame;

    #[test]
    fn a_canvas_stays_at_the_origin_as_in_the_game() {
        compare("OrigoMeBro", |dice, answers| {
            dice.roll(1_000_000);
            let mut part = || (dice.roll(33) as f32 - 16.0) / 4.0;
            let [above, own] = [0; 2].map(|_| {
                let position = vec3(part(), part(), part());
                Local { position, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) }
            });
            let mut placed = Branch::default().holding(above).holding(own);
            late_update(&mut placed);
            answers.say(
                placed
                    .world_from_local()
                    .translation
                    .to_array()
                    .map(|part| format!("{:08x}", part.to_bits()))
                    .join(" "),
            );
        });
    }

    #[test]
    fn a_canvas_that_stands_lower_ends_a_little_beside_the_origin() {
        const LOWER: u32 = 0xb790_0000;
        const HIGHER: u32 = 0x3838_0000;
        let local = |y| Local { position: vec3(0.0, y, 0.0), rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        let mut canvas = CanvasAtTheOrigin::of(Frame {
            anchors: [[0.0; 2]; 2],
            position: [0.0, 2.67],
            size: [1_919.107_8, 1_079.498_2],
            pivot: [0.5; 2],
        });
        let heights = [(); 8].map(|()| {
            let mut transform = Branch::default().holding(local(-2.67)).holding(local(2.669_983));
            canvas.late_update(&mut transform);
            transform.world_from_local().translation.y.to_bits()
        });
        assert_eq!(heights, [HIGHER, LOWER, LOWER, LOWER, HIGHER, LOWER, LOWER, HIGHER]);
    }
}
