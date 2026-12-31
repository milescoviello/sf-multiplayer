use std::sync::Arc;

use glam::{Affine3A, Quat, Vec2};
use sf_characters::{Fighting, Input, MAP, News, PickedUp, Report, Stance, Toss};
use sf_game::{Controls, Device, Game, hundredths_of};
use sf_maps::{Node, Part};
use sf_physics::math::{self, Transform, vec3};
use sf_physics::{BodyId, ShapeId};
use sf_stage::Happening;
use sf_world::GameFiles;

use crate::fight::{Fight, flat};
use crate::net::{BrokenPiece, PlayerState, Push};
use crate::shots::Fired;
use crate::spawned::Numbered;

const NO_INDEX: u16 = u16::MAX;

pub struct Arena {
    pub game: Game,
    pub(crate) numbered: Numbered,
    pub(crate) numbers_taken: u16,
}

fn index_of(node: &Node) -> Option<u16> {
    let index = node.parts.iter().find_map(|part| match part {
        Part::Synced(object) => Some(object.index),
        Part::Destructible(piece) => Some(piece.index),
        _ => None,
    });
    index.filter(|index| *index != NO_INDEX)
}

impl Arena {
    pub fn new(files: Arc<GameFiles>) -> Result<Self, String> {
        let mut game = Game::new(files, fastrand::i32(..))?;
        game.on_scene_started();
        Ok(Self { game, numbered: Numbered::default(), numbers_taken: 0 })
    }

    pub fn fight(&self) -> Fight<'_> {
        Fight::of(&self.game)
    }

    pub fn step(&mut self, unscaled_seconds: f32, input: Option<Input>) {
        let inputs = input.map(|input| (Device::Keyboard, input)).into_iter().collect();
        self.game.frame(unscaled_seconds, &Controls { pressed: vec![], inputs });
        let seconds = self.game.passed_in(unscaled_seconds).seconds;
        self.follow_the_courses(seconds);
    }

    pub fn forget_the_numbers(&mut self) {
        self.numbered.clear();
    }

    pub fn note_the_numbers_of_the_map(&mut self) {
        let nodes = self.game.brawl.levels.get(&MAP).into_iter().flat_map(|map| &map.tree.nodes);
        self.numbers_taken = nodes.filter_map(index_of).max().unwrap_or_default();
    }

    pub fn hear(&mut self, slot: u8, state: &PlayerState) {
        let stance = match state.fighting {
            1 => Stance::Attacks,
            2 => Stance::Blocks,
            _ => Stance::Idle,
        };
        let report = Report {
            aim: state.aim,
            stick_up: f32::from(state.stick_up) / 100.0,
            movement: state.movement,
            stance,
            weapon: state.weapon.checked_sub(1),
        };
        let [up, along] = state.position;
        self.game.sync_client_state(usize::from(slot), vec3(0.0, up, along), report);
    }

    pub fn tell(&mut self, slot: u8) -> Option<PlayerState> {
        let fighter = self.fighter_of(slot)?;
        let (place, report) = self.game.brawl.fighters[fighter].tell(&self.game.stage.scene);
        let fighting = match report.stance {
            Stance::Idle => 0,
            Stance::Attacks => 1,
            Stance::Blocks => 2,
        };
        Some(PlayerState {
            position: flat(place).to_array(),
            aim: report.aim,
            stick_up: hundredths_of(report.stick_up),
            movement: report.movement,
            fighting,
            weapon: report.weapon.map_or(0, |weapon| weapon + 1),
        })
    }

    pub fn push(&mut self, slot: u8, push: &Push) {
        let force = vec3(0.0, push.force.x, push.force.y);
        self.game.sync_client_force_added(usize::from(slot), push.limb, force, push.kind);
    }

    pub fn fire(&mut self, slot: u8, weapon: u8, fired: Fired) {
        let Some(fighter) = self.fighter_of(slot) else { return };
        let (from, toward) = (vec3(0.0, fired.from.x, fired.from.y), vec3(0.0, fired.toward.x, fired.toward.y));
        let Game { brawl, stage, .. } = &mut self.game;
        brawl.fighters[fighter].recoil(&brawl.anatomy, &mut stage.scene, toward);
        let made = brawl.fire(stage, fighter, usize::from(weapon), from, toward);
        if let Some((snake, device)) = fired.snake.zip(made) {
            self.numbered.note(snake, device);
            self.numbers_taken = self.numbers_taken.max(snake);
        }
    }

    pub fn shake(&mut self, toward: Vec2) {
        self.game.brawl.shakes.push(vec3(0.0, toward.x, toward.y));
    }

    pub fn shake_a_little(&mut self) {
        const STRENGTH: f32 = 0.01;
        let toward = Vec2::from_angle(fastrand::f32() * std::f32::consts::TAU) * fastrand::f32().sqrt();
        self.shake(toward * STRENGTH);
    }

    pub fn shake_from(&mut self, slot: u8) {
        const STRENGTH: f32 = 15.0 * 0.02;
        let toward = self.fight().fighter(slot).map(|own| own.aim.forward * STRENGTH);
        self.game.brawl.shakes.extend(toward);
    }

    pub fn lay(&mut self, weapon: u8, at: Vec2, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let turn = math::Quat { x: rotation.x, y: rotation.y, z: rotation.z, w: rotation.w };
        let Game { brawl, stage, .. } = &mut self.game;
        brawl.lay(stage, usize::from(weapon), vec3(0.0, at.x, at.y), turn, toss)
    }

    pub fn let_a_weapon_fall(&mut self, weapon: u8, at: Vec2, as_present: bool) -> Option<BodyId> {
        let body = self.lay(weapon, at, Quat::IDENTITY, Toss::Falls)?;
        if as_present {
            self.game.change_to_present(body);
        }
        Some(body)
    }

    pub fn lay_empty(&mut self, weapon: u8, at: Vec2, degrees: Vec2) -> Option<BodyId> {
        let Game { brawl, stage, .. } = &mut self.game;
        brawl.lay_empty(stage, usize::from(weapon), vec3(0.0, at.x, at.y), degrees.to_array())
    }

    pub fn weapons_on_the_map(&self) -> Vec<(BodyId, Vec2)> {
        let Some(map) = self.game.brawl.levels.get(&MAP) else { return vec![] };
        let lying = self.game.multiplayer_manager.temp_pre_spawned_weapons.iter();
        let with_a_body = lying.filter_map(|(node, at)| Some((map.added.bodies[*node]?, Vec2::from(*at))));
        with_a_body.filter(|(body, _)| self.place_of(*body).is_some()).collect()
    }

    pub fn weapon_was_picked_up(&mut self, body: BodyId) -> Option<PickedUp> {
        let Game { brawl, stage, .. } = &mut self.game;
        brawl.on_weapon_was_picked_up(stage, body)
    }

    pub fn place_of(&self, body: BodyId) -> Option<Affine3A> {
        self.game.brawl.is_a_weapon_to_pick_up(body).then(|| self.fight().place_of(body))
    }

    pub fn carry(&mut self, body: BodyId, at: Vec2, turn: Quat) {
        let rotation = math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w };
        let scene = &mut self.game.stage.scene;
        scene.place(body, &Transform { position: vec3(0.0, at.x, at.y), rotation });
        (scene.bodies[body].velocity, scene.bodies[body].spin) = (math::Vec3::ZERO, math::Vec3::ZERO);
    }

    pub fn take_away(&mut self, body: BodyId) {
        self.game.brawl.remove_weapon(&mut self.game.stage, body);
    }

    pub fn arm(&mut self, slot: u8, weapon: u8) {
        if let Some(fighter) = self.fighter_of(slot) {
            self.game.brawl.fighters[fighter].take(usize::from(weapon));
        }
    }

    pub fn throw(&mut self, slot: u8) {
        if let Some(fighter) = self.fighter_of(slot) {
            Fighting::follow_through_a_throw(&mut self.game.brawl.fighters[fighter], &mut self.game.stage);
        }
    }

    pub fn fighter_of(&self, slot: u8) -> Option<usize> {
        self.game.controller_handler.player_with_id(usize::from(slot)).map(|player| player.fighter)
    }

    pub fn listens(&self, slot: u8) -> bool {
        let player = self.game.controller_handler.player_with_id(usize::from(slot));
        player.is_some_and(|player| self.game.listens(player))
    }

    pub fn is_active(&self, slot: u8) -> bool {
        let player = self.game.controller_handler.player_with_id(usize::from(slot));
        player.and_then(|player| self.game.network_players.get(&player.fighter)).is_some_and(|own| own.is_active)
    }

    pub fn damager_of(&self, slot: u8) -> Option<u8> {
        let fight = self.fight();
        fight.slot_of(fight.fighter(slot)?.controller.damager?)
    }

    pub fn break_a_piece(&mut self, BrokenPiece { index, force, multiplier }: BrokenPiece) {
        let Game { brawl, stage, .. } = &mut self.game;
        let Some(map) = brawl.levels.get_mut(&MAP) else { return };
        if let Some(node) = map.tree.nodes.iter().position(|node| index_of(node) == Some(index)) {
            map.break_at(stage, node, vec3(0.0, force.x, force.y), multiplier);
        }
    }

    pub fn broken_pieces(&self) -> Vec<BrokenPiece> {
        let Some(map) = self.game.brawl.levels.get(&MAP) else { return vec![] };
        let broken = self.game.brawl.news.iter().filter_map(|news| match news {
            News::Happened { level: MAP, what: Happening::Break { node, force, multiplier } } => {
                let index = index_of(&map.tree.nodes[*node])?;
                Some(BrokenPiece { index, force: flat(*force), multiplier: *multiplier })
            }
            _ => None,
        });
        broken.collect()
    }

    pub fn index_of_what_has(&self, shape: ShapeId) -> Option<u16> {
        let map = self.game.brawl.levels.get(&MAP)?;
        let body = self.game.stage.scene.shapes.get(shape)?.body?;
        let nodes = &map.tree.nodes;
        let mut above =
            std::iter::successors(map.node_of(body), |node| nodes[*node].parent.map(|parent| parent as usize));
        above.find_map(|node| index_of(&nodes[node]))
    }
}
