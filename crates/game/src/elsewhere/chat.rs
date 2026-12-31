use sf_characters::inside_unit_sphere;
use sf_physics::math::Vec3;

use super::OnScreen;
use crate::chat_manager::{self, Chat, ChatClip, Chatting};
use crate::game::Game;
use crate::network_player::sending::on_talked;

impl Game {
    pub(super) fn start_the_chat_managers(&mut self) {
        let waiting = self.chat.managers.iter().filter(|(_, own)| own.is_enabled && !own.has_started);
        for player in waiting.map(|(player, _)| *player).collect::<Vec<_>>() {
            chat_manager::start(self, player);
        }
    }

    pub(crate) fn update_a_chat_manager(&mut self, player: usize, delta_time: f32) {
        if self.chat.managers.get(&player).is_some_and(|own| own.is_enabled && own.has_started) {
            chat_manager::update(self, player, delta_time);
        }
    }
}

impl Chatting for Game {
    fn chat(&mut self) -> &mut Chat {
        &mut self.chat
    }

    fn is_typing(&mut self) -> &mut bool {
        &mut self.brawl.is_typing
    }

    fn is_paused(&self) -> bool {
        self.is_paused
    }

    fn is_chat_off(&self) -> bool {
        const OFF: i32 = 1;
        self.options.chat == OFF
    }

    fn has_local_control(&self, player: usize) -> bool {
        self.network_players.get(&player).is_some_and(|own| own.has_local_control)
    }

    fn on_talked(&mut self, player: usize, text: &str) {
        let told = on_talked(self, player, text);
        self.note(told);
    }

    fn play_one_shot(&mut self, player: usize, clip: ChatClip) {
        self.show(OnScreen::PlaysInTheChat { player, clip });
    }

    fn play_the_bob_animation(&mut self, player: usize) {
        self.show(OnScreen::BubbleBobs { player });
    }

    fn add_shake(&mut self, direction: Vec3) {
        self.brawl.shakes.push(direction);
    }

    fn inside_unit_sphere(&mut self) -> Vec3 {
        inside_unit_sphere(&mut self.stage.random)
    }
}
