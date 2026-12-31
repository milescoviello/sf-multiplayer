use std::collections::VecDeque;

use sf_characters::{Event, Limb, MAP, News, PushKind, SnakeShot};
use sf_physics::BodyId;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::look_along;
use sf_stage::{Happening, Side};

use super::body::NO_SNAKE;
use crate::callback::Thrown;
use crate::destructible_piece::send_destruct_message;
use crate::game::Game;
use crate::multiplayer_manager::Shared;
use crate::multiplayer_manager::arriving::request_weapon_pick_up;
use crate::network_player::packages::ProjectilePackage;
use crate::network_player::sending;
use crate::network_syncable_object;
use crate::network_syncable_object::things::Things;
use crate::rounded_vectors::{ByteVector2, ShortVector2};

fn index_of(weapon: usize) -> u8 {
    weapon as u8 + 1
}

impl Game {
    pub(crate) fn tell_what_happened(&mut self) {
        if !self.is_inside_lobby() {
            return;
        }
        self.number_the_new_snakes();
        for (device, player) in std::mem::take(&mut self.brawl.new_snake_targets) {
            self.tell_the_snake_whom_to_chase(Shared::Device(device), player);
        }
        for news in self.brawl.news.split_off(self.news_heard) {
            self.tell_the_news(&news);
            self.brawl.news.push(news);
        }
        self.news_heard = self.brawl.news.len();
        for burst in self.bursts_heard..self.brawl.bursts.len() {
            self.push_what_a_shot_met(burst);
        }
        self.bursts_heard = self.brawl.bursts.len();
    }

    fn number_the_new_snakes(&mut self) {
        for SnakeShot { shooter, device, sync_index } in std::mem::take(&mut self.brawl.snake_shots) {
            let snake = Shared::Device(device);
            self.meet_a_synced_object(snake);
            let index = if let Some(told) = sync_index {
                self.doomed.extend(self.multiplayer_manager.add_syncable_object(told, snake));
                told
            } else {
                self.multiplayer_manager.get_next_syncable_object_spawn_id(false)
            };
            self.syncable(snake).init_network_index(index, false, 0.0);
            if self.brawl.fighters[shooter].controller.has_control {
                self.numbers_of_new_snakes.entry(shooter).or_default().push_back(index);
            }
        }
    }

    fn tell_the_snake_whom_to_chase(&mut self, snake: Shared, player: Option<usize>) {
        const NOBODY: u8 = u8::MAX;
        let seat = |player: usize| self.network_players.get(&player).map(|own| own.network_spawn_id as u8);
        let target = player.map_or(Some(NOBODY), seat);
        if let Some(target) = target.filter(|_| self.syncables.contains_key(&snake)) {
            network_syncable_object::new_snake_target(self, snake, target, self.clock.time as f32);
        }
    }

    fn tell_the_news(&mut self, news: &News) {
        match news {
            News::AsksForASpawn { spawnable, at, degrees, is_shared } => {
                self.spawn_for_everyone(*spawnable, *at, *degrees, *is_shared);
            }
            News::Happened { level, what: Happening::Break { node, force, multiplier } } => {
                let piece = if *level == MAP { Shared::Part(*node) } else { Shared::Level(*level, *node) };
                if !self.syncables.contains_key(&piece) {
                    self.meet_a_synced_object(piece);
                }
                send_destruct_message(self, piece, *force, *multiplier);
            }
            News::Happened { level: MAP, what: Happening::Choose { node, chosen } } if self.side() == Side::Host => {
                let info = self.brawl.levels.get(&MAP).map(|map| map.map_info_of_a_choice(*node, chosen));
                if let Some(info) = info {
                    self.multiplayer_manager.send_map_info(&info);
                }
            }
            News::Spawned { .. } | News::Happened { .. } | News::BossWeaponIsGone { .. } => {}
        }
    }

    fn spawn_for_everyone(&mut self, spawnable: usize, at: Vec3, degrees: Vec3, sync_position: bool) {
        let Some(name) = self.brawl.anatomy.makes.spawnables.get(spawnable).map(|own| own.name.clone()) else { return };
        let asked = self.multiplayer_manager.spawn_object(&name, at, degrees, sync_position);
        self.note(asked.map_err(|_| Thrown::WrongArgument));
    }

    fn push_what_a_shot_met(&mut self, burst: usize) {
        let burst = &self.brawl.bursts[burst];
        let body = burst.struck.and_then(|shape| self.stage.scene.shapes.get(shape)?.body);
        let (Some(force), Some(body)) = (burst.force_added, body) else { return };
        let Some(index) = self.rigid_body_indexes.get(&body).copied() else { return };
        if let Some(object) = self.synced_object_with(body) {
            network_syncable_object::force_added(self, object, index, force, PushKind::Impulse);
        }
    }

    pub(crate) fn tell_the_others(&mut self, player: usize, event: &Event) {
        if !self.is_inside_lobby() || !self.network_players.contains_key(&player) {
            return;
        }
        if *event == Event::WonWithRicochet {
            sending::won_with_ricochet(self, player);
        } else if let Event::UnitWasDamaged { damage, killing_blow, dmg_type, particles_toward } = event {
            let told = sending::unit_was_damaged(self, player, *damage, *killing_blow, *dmg_type, *particles_toward);
            self.note(told);
        } else if let Event::Pushed { fighter, limb, force, kind, delays_syncing } = event {
            self.tell_of_a_push(*fighter, (*limb, *force, *kind), *delays_syncing);
        } else if self.brawl.fighters[player].controller.has_control {
            self.tell_what_ours_did(player, event);
        }
    }

    fn tell_of_a_push(&mut self, pushed: usize, (limb, force, kind): (Limb, Vec3, PushKind), delays_syncing: bool) {
        if !self.network_players.contains_key(&pushed) {
            return;
        }
        sending::send_added_force(self, pushed, limb as u8, force, kind);
        if delays_syncing && let Some(own) = self.network_players.get_mut(&pushed) {
            own.delay_syncing_by(1);
        }
    }

    fn tell_what_ours_did(&mut self, player: usize, event: &Event) {
        const AHEAD: Vec3 = vec3(0.0, 0.0, 1.0);
        match event {
            Event::Burned { force } => {
                sending::send_added_force(self, player, Limb::Hip as u8, *force, PushKind::VelocityChange);
            }
            Event::FellOut { normal, at } => {
                let Quat { x, y, z, w } = look_along(*normal);
                let told = sending::fall_out(self, player, [x, y, z, w], *at);
                self.note(told);
            }
            Event::Blocked { target, force } => {
                let Some(blocker) = self.network_players.get(target).map(|own| own.network_spawn_id as u8) else {
                    return;
                };
                let who = (Limb::Torso as u8, blocker);
                sending::send_added_force_and_play_block(self, player, who, *force, PushKind::Impulse);
            }
            Event::Shot { from, toward, .. } => {
                let snakes = self.numbers_of_new_snakes.get_mut(&player);
                let sync_index = snakes.and_then(VecDeque::pop_front).unwrap_or(NO_SNAKE);
                let (shoot_position, shoot_vector) = (ShortVector2::of(*from), ByteVector2::of(*toward));
                let package = ProjectilePackage { shoot_position, shoot_vector, sync_index };
                self.projectile_packages.entry(player).or_default().push(package);
            }
            Event::Dropped { weapon, at } => sending::drop_weapon(self, index_of(*weapon), *at, AHEAD),
            Event::Threw { weapon, at, toward, aim } => {
                sending::throw_weapon(self, player, (false, index_of(*weapon)), [*at, *toward, *aim]);
            }
            Event::ThrewAway { weapon, at, degrees: [y, z] } => {
                let way = [*at, vec3(0.0, *y, *z), Vec3::ZERO];
                sending::throw_weapon(self, player, (true, index_of(*weapon)), way);
            }
            Event::Reached { loose, .. } => {
                let number = |weapon: Shared| self.weapon_spawn_ids.get(&weapon).copied().unwrap_or_default();
                let weapon = self.weapon_with(*loose).map(number);
                let seat = self.network_players.get(&player).map(|own| own.network_spawn_id as u8);
                if let (Some(weapon), Some(seat)) = (weapon, seat) {
                    request_weapon_pick_up(self, weapon, seat);
                }
            }
            Event::Opened { spawnable, at, degrees } => self.spawn_for_everyone(*spawnable, *at, *degrees, false),
            _ => {}
        }
    }

    fn weapon_with(&self, body: BodyId) -> Option<Shared> {
        if self.brawl.loose.contains_key(&body) {
            return Some(Shared::Loose(body));
        }
        self.brawl.levels.get(&MAP)?.node_of(body).map(Shared::Part)
    }
}
