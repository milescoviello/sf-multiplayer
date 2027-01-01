use glam::{Affine3A, Vec3A};

pub fn late_update(transform: &mut Affine3A) {
    transform.translation = Vec3A::ZERO;
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, vec3};

    use super::late_update;
    use crate::answers::compare;

    #[test]
    fn a_canvas_stays_at_the_origin_as_in_the_game() {
        compare("OrigoMeBro", |dice, answers| {
            dice.roll(1_000_000);
            let mut part = || (dice.roll(33) as f32 - 16.0) / 4.0;
            let [above, own] = [0; 2].map(|_| Affine3A::from_translation(vec3(part(), part(), part())));
            let mut placed = above * own;
            late_update(&mut placed);
            answers.say(placed.translation.to_array().map(|part| format!("{:08x}", part.to_bits())).join(" "));
        });
    }
}
