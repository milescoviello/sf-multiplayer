use std::collections::BTreeMap;

use sf_maps::draw::DontBeRude;
use sf_physics::math::Vec3;

use crate::tmp_input_field::TmpInputField;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatClip {
    StartType,
    EndType,
    StartBubble,
    UpdateBubble,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KeysDown {
    pub return_key: bool,
    pub escape: bool,
    pub any: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatManager {
    pub(crate) has_started: bool,
    pub is_enabled: bool,
    pub disable_chat_in: f32,
    pub shows_the_bubble: bool,
    pub text: String,
}

impl ChatManager {
    pub fn awake(is_network_match: bool) -> Self {
        Self { is_enabled: is_network_match, ..Self::default() }
    }
}

#[derive(Clone, Debug)]
pub struct Chat {
    pub managers: BTreeMap<usize, ChatManager>,
    pub field: TmpInputField,
    pub field_is_in_state1: bool,
    pub keys_down: KeysDown,
    pub text_filter: DontBeRude,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            managers: BTreeMap::new(),
            field: TmpInputField::default(),
            field_is_in_state1: true,
            keys_down: KeysDown::default(),
            text_filter: DontBeRude::default(),
        }
    }
}

pub trait Chatting {
    fn chat(&mut self) -> &mut Chat;
    fn is_typing(&mut self) -> &mut bool;
    fn is_paused(&self) -> bool;
    fn is_chat_off(&self) -> bool;
    fn has_local_control(&self, player: usize) -> bool;
    fn on_talked(&mut self, player: usize, text: &str);
    fn play_one_shot(&mut self, player: usize, clip: ChatClip);
    fn play_the_bob_animation(&mut self, player: usize);
    fn add_shake(&mut self, direction: Vec3);
    fn inside_unit_sphere(&mut self) -> Vec3;
}

fn manager(game: &mut impl Chatting, player: usize) -> &mut ChatManager {
    game.chat().managers.entry(player).or_default()
}

pub fn start(game: &mut impl Chatting, player: usize) {
    manager(game, player).has_started = true;
    *game.is_typing() = false;
}

pub fn update(game: &mut impl Chatting, player: usize, delta_time: f32) {
    if game.has_local_control(player) && !listen_to_the_keys(game, player) {
        return;
    }
    let own = manager(game, player);
    own.disable_chat_in -= delta_time;
    if own.disable_chat_in < 0.0 && own.shows_the_bubble {
        own.shows_the_bubble = false;
    }
}

/// Return with the chat switched off ends the whole update of the game, and with it the time of the bubble.
fn listen_to_the_keys(game: &mut impl Chatting, player: usize) -> bool {
    const SHAKE: f32 = 0.01;
    let keys_down = game.chat().keys_down;
    if *game.is_typing() {
        game.chat().field.select();
        if keys_down.escape {
            stop_typing(game, player);
        }
    }
    if keys_down.any && *game.is_typing() {
        let shake = game.inside_unit_sphere() * SHAKE;
        game.add_shake(shake);
    }
    if !keys_down.return_key {
        return true;
    }
    if *game.is_typing() {
        stop_typing(game, player);
    } else if !game.is_chat_off() && !game.is_paused() {
        start_typing(game, player);
    }
    !game.is_chat_off()
}

fn start_typing(game: &mut impl Chatting, player: usize) {
    game.play_one_shot(player, ChatClip::StartType);
    game.chat().field.select();
    game.chat().field_is_in_state1 = false;
    *game.is_typing() = true;
}

fn stop_typing(game: &mut impl Chatting, player: usize) {
    game.chat().field.deselect();
    game.chat().field_is_in_state1 = true;
    *game.is_typing() = false;
    let text = game.chat().field.text.clone();
    if text.is_empty() {
        game.play_one_shot(player, ChatClip::EndType);
    } else {
        let message = replace_unacceptable_words(game, &text);
        send_chat_message(game, player, &message);
    }
    game.chat().field.set_text("");
}

fn send_chat_message(game: &mut impl Chatting, player: usize, message: &str) {
    if game.has_local_control(player) {
        game.on_talked(player, message);
    }
}

fn replace_unacceptable_words(game: &mut impl Chatting, message: &str) -> String {
    game.chat().text_filter.censor_string(message).to_owned()
}

pub fn talk(game: &mut impl Chatting, player: usize, text: &str) {
    const SHOWN_AT_LEAST: f64 = 1.5;
    const SHOWN_PER_LETTER: f64 = 0.075_f32 as f64;
    const SHAKE: Vec3 = Vec3 { x: 0.0, y: 0.3, z: 0.0 };
    if manager(game, player).disable_chat_in > 0.0 {
        game.play_the_bob_animation(player);
        game.play_one_shot(player, ChatClip::UpdateBubble);
    } else {
        game.play_one_shot(player, ChatClip::StartBubble);
    }
    let own = manager(game, player);
    let letters = text.encode_utf16().count() as f64;
    own.disable_chat_in = (SHOWN_AT_LEAST + letters * SHOWN_PER_LETTER) as f32;
    own.shows_the_bubble = true;
    text.clone_into(&mut own.text);
    game.add_shake(SHAKE);
}
