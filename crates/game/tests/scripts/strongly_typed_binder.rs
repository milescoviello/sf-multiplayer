use sf_maps::editor::{StronglyTypedBinder, Type};

use crate::answers::{Answers, compare};
use crate::dice::Dice;

const NAMES: [&str; 6] = [
    "LevelEditor.CustomLevel",
    "System.Int32",
    "System.Object",
    "System.Diagnostics.Process",
    "LevelEditor.SaveableLevelObject[]",
    "",
];

fn bind(own: &Type, dice: &mut Dice, answers: &mut Answers) {
    let binder = StronglyTypedBinder::compute_allowed_types(own);
    answers.say(binder.bind_to_type(dice.of(&NAMES)));
    binder.allowed_types().for_each(|name| answers.say(name));
}

#[test]
fn a_level_file_may_hold_the_types_the_game_allows() {
    compare("StronglyTypedBinder", |dice, answers| {
        let dictionary = Type::dictionary_without_fields_of(Type::string(), Type::primitive("Int32"));
        let four_arrays_deep = (0..4).fold(dictionary, |inner, _| Type::array_of(inner));
        bind(&Type::custom_level(), dice, answers);
        bind(&four_arrays_deep, dice, answers);
    });
}
