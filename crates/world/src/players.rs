use glam::Vec2;
use rapier2d::prelude::RigidBodyHandle;

use crate::world::World;

const TELEPORTS_BEYOND: f32 = 5.0;
const CATCH_UP_PER_SECOND: f32 = 30.0;
const TOP_SPEED: f32 = 40.0;

pub struct PlayerBody {
    body: RigidBodyHandle,
    target: Vec2,
}

impl World {
    pub fn move_player(&mut self, slot: u8, [y, z]: [f32; 2]) {
        let target = Vec2::new(z, y);
        let Some(player) = self.players.get_mut(slot as usize) else { return };
        let mass = self.pack.physics.player_mass;
        let player =
            player.get_or_insert_with(|| PlayerBody { body: self.scene.add_player(slot, target, mass), target });
        player.target = target;
        let Some(body) = self.scene.physics.bodies.get_mut(player.body) else { return };
        if body.translation().distance(target) > TELEPORTS_BEYOND {
            body.set_translation(target, true);
            body.set_linvel(Vec2::ZERO, true);
        }
    }

    pub fn remove_player(&mut self, slot: u8) {
        if let Some(player) = self.players.get_mut(slot as usize).and_then(Option::take) {
            self.scene.physics.remove_body_with_colliders(player.body, true);
        }
    }

    /// The body is pulled along the reported path instead of being set onto it, so it pushes crates with a player's
    /// weight and not with an unstoppable one.
    pub(crate) fn drive_players(&mut self) {
        for player in self.players.iter().flatten() {
            if let Some(body) = self.scene.physics.bodies.get_mut(player.body) {
                let speed = (player.target - body.translation()) * CATCH_UP_PER_SECOND;
                body.set_linvel(speed.clamp_length_max(TOP_SPEED), true);
            }
        }
    }

    pub(crate) fn nearest_player(&self, from: Vec2, sight: f32) -> Option<(u8, Vec2)> {
        let players = self.players.iter().enumerate().filter_map(|(slot, player)| Some((slot as u8, player.as_ref()?)));
        let distance = |(_, player): &(u8, &PlayerBody)| player.target.distance(from);
        let nearest = players.min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        (distance(&nearest) < sight).then_some((nearest.0, nearest.1.target))
    }

    pub(crate) fn player_place(&self, slot: u8) -> Option<Vec2> {
        self.players.get(slot as usize)?.as_ref().map(|player| player.target)
    }
}
