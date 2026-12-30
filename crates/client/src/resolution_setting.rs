use sf_game::{OptionsHolder, Resolution};

use crate::options_button::OptionsButton;

pub fn awake(resolution_options_button: &mut OptionsButton, resolutions: &[Resolution]) {
    let list = OptionsHolder::sorted_resolutions(resolutions);
    let values = list.iter().map(|Resolution { width, height, .. }| format!("{width}x{height}"));
    resolution_options_button.values = values.collect();
}

#[cfg(test)]
mod tests {
    use sf_game::Resolution;
    use sf_maps::draw::OptionButton;

    use super::awake;
    use crate::answers::compare;
    use crate::options_button::OptionsButton;

    #[test]
    fn the_resolutions_are_listed_as_in_the_game() {
        compare("ResolutionSetting", |dice, answers| {
            dice.roll(1_000_000);
            let resolutions = dice.some(1, 12, |dice, _| {
                let width = dice.of(&[800, 1280, 1920, 2560]);
                let height = dice.of(&[600, 720, 1080, 1200]);
                Resolution { width, height, refresh_rate: dice.of(&[60, 144]) }
            });
            let row = OptionButton { row: "Resolution".into(), parent: 0, button: 0, text: 0, values: vec![] };
            let mut button = OptionsButton::new(&row);
            awake(&mut button, &resolutions);
            answers.say(button.values.join(" "));
        });
    }
}
