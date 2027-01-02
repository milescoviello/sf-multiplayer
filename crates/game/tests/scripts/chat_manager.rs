use sf_game::chat_manager::{self, Chat, ChatClip, ChatManager, Chatting, KeysDown};
use sf_maps::draw::{Art, DontBeRude};
use sf_physics::math::{Vec3, vec3};

use crate::answers::Answers;
use crate::dice::{Dice, fingerprint};
use crate::level_selection::start;
use crate::{compare, yes};

const HERE: usize = 0;
const NAMES: [&str; 2] = ["here", "elsewhere"];
const SAID: [&str; 8] = ["", "hi", "nice one", "Two LEMONS please", "that is Sour", "ΟΔΟΣ", "İstanbul", "ÉTÉ"];

fn filter() -> DontBeRude {
    let bad_words: [&[&str]; 5] = [&["Lemon", "lime"], &["sour"], &[], &["οδοσ", "été"], &["istanbul"]];
    let good_words = ["fruit is fine", "sweet", "never", "a road", "a town"];
    DontBeRude {
        bad_words: bad_words.map(|words| words.iter().map(|word| (*word).to_owned()).collect()).to_vec(),
        good_words: good_words.map(str::to_owned).to_vec(),
    }
}

#[test]
fn rude_words_are_replaced_as_in_the_game() {
    compare("DontBeRude", |dice, answers| {
        let between = dice.of(&["", " "]);
        let text = dice.some(0, 3, |dice, _| dice.of(&SAID)).join(between);
        answers.say(filter().censor_string(&text));
    });
}

struct Talking<'a> {
    dice: &'a mut Dice,
    answers: &'a mut Answers,
    chat: Chat,
    is_typing: bool,
    is_paused: bool,
    chat_option: u32,
}

impl Talking<'_> {
    fn say_how_it_stands(&mut self) {
        let field = &self.chat.field;
        let states = [self.is_typing, field.is_selected(), self.chat.field_is_in_state1].map(yes).join(" ");
        self.answers.say(format_args!("{states} {}", field.text));
        for own in self.chat.managers.values() {
            let seconds = own.disable_chat_in.to_bits();
            self.answers.say(format_args!("{seconds:08x} {} {}", yes(own.shows_the_bubble), own.text));
        }
    }
}

impl Chatting for Talking<'_> {
    fn chat(&mut self) -> &mut Chat {
        &mut self.chat
    }

    fn is_typing(&mut self) -> &mut bool {
        &mut self.is_typing
    }

    fn is_paused(&self) -> bool {
        self.is_paused
    }

    fn is_chat_off(&self) -> bool {
        self.chat_option == 1
    }

    fn has_local_control(&self, player: usize) -> bool {
        player == HERE
    }

    fn on_talked(&mut self, player: usize, text: &str) {
        self.answers.say(format_args!("says {} {text}", NAMES[player]));
    }

    fn play_one_shot(&mut self, player: usize, clip: ChatClip) {
        const FULL_VOLUME: f32 = 1.0;
        let clip = match clip {
            ChatClip::StartType => "start typing",
            ChatClip::EndType => "end typing",
            ChatClip::StartBubble => "start bubble",
            ChatClip::UpdateBubble => "update bubble",
        };
        self.answers.say(format_args!("plays {} {clip} {:08x}", NAMES[player], FULL_VOLUME.to_bits()));
    }

    fn play_the_bob_animation(&mut self, player: usize) {
        self.answers.say(format_args!("bobs {}'s bubble", NAMES[player]));
    }

    fn add_shake(&mut self, direction: Vec3) {
        let [x, y, z] = direction.to_array().map(f32::to_bits);
        self.answers.say(format_args!("shakes {x:08x} {y:08x} {z:08x}"));
    }

    fn inside_unit_sphere(&mut self) -> Vec3 {
        let [x, y, z] = std::array::from_fn(|_| self.dice.roll(9) as f32);
        vec3(x, y, z) * 0.125
    }
}

#[test]
fn players_type_and_talk_as_in_the_game() {
    compare("ChatManager", |dice, answers| {
        start(dice);
        let is_typing = dice.chance();
        let chat = Chat { text_filter: filter(), ..Chat::default() };
        let mut game = Talking { dice, answers, chat, is_typing, is_paused: false, chat_option: 0 };
        for (player, name) in NAMES.iter().enumerate() {
            let manager = ChatManager::awake(game.dice.chance());
            if !manager.is_enabled {
                game.answers.say(format_args!("switches {name}'s chat off"));
            }
            game.chat.managers.insert(player, manager);
        }
        (0..NAMES.len()).for_each(|player| chat_manager::start(&mut game, player));
        for _ in 0..100 {
            let seconds = game.dice.of(&[1.0, 2.0, 16.0]) / 64.0;
            let [return_key, escape, letter] = [4, 16, 4].map(|sides| game.dice.one_in(sides));
            game.chat.keys_down = KeysDown { return_key, escape, any: return_key || escape || letter };
            match game.dice.roll(24) {
                0 => game.chat_option = game.dice.roll(3),
                1 => game.is_paused = game.dice.chance(),
                2 => {
                    let player = game.dice.roll(2) as usize;
                    chat_manager::start(&mut game, player);
                }
                3..=5 => {
                    let (player, text) = (game.dice.roll(2) as usize, game.dice.of(&SAID));
                    chat_manager::talk(&mut game, player, text);
                }
                6 => game.chat.field.deselect(),
                _ => {}
            }
            if game.is_typing && game.dice.one_in(3) {
                game.chat.field.text += game.dice.of(&SAID);
            }
            (0..NAMES.len()).for_each(|player| chat_manager::update(&mut game, player, seconds));
            game.say_how_it_stands();
        }
    });
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn the_chat_knows_the_words_of_the_game() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let art = Art::open(game.as_ref()).expect("the game's files are read");
    let DontBeRude { bad_words, good_words } = art.dont_be_rude().expect("the code of the game is read");
    compare("DontBeRude.Words", |_, answers| {
        for list in bad_words.iter().chain([&good_words]) {
            answers.say(format_args!("{} {:016x}", list.len(), fingerprint(&list.join("\n"))));
        }
    });
}
