use sf_maps::draw::Picture;

pub fn awake(image: &mut Picture, color_of_the_line: [f32; 4]) {
    image.color = color_of_the_line;
}

#[cfg(test)]
mod tests {
    use super::awake;
    use crate::answers::compare;
    use crate::invented_screen::picture;

    #[test]
    fn a_picture_takes_the_color_of_the_line_as_in_the_game() {
        compare("SetImageColor", |dice, answers| {
            dice.roll(1_000_000);
            let mut image = picture();
            awake(&mut image, [0; 4].map(|_| dice.roll(5) as f32 / 4.0));
            answers.say(image.color.map(|part| format!("{:08x}", part.to_bits())).join(" "));
        });
    }
}
