use std::collections::HashMap;

use fastrand::Rng;
use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_maps::draw::Scene;

use crate::particles::Emitter;
use crate::place::facing;
use crate::sight::{Seen, Sight};

const EFFECTS: &str = "Effects";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Jumps { at: Vec3 },
    Lands { at: Vec3 },
    Stamps { at: Vec3 },
    Swings { at: Vec3, toward: Vec2 },
    Blocks { hip: Vec3, toward: Vec2 },
    Parries { at: Vec3 },
    Bleeds { at: Vec3, toward: Vec2, damage: f32 },
    IsPunchedFar { hip: Vec3, toward: Vec2 },
    FallsOut { at: Vec3, turn: Quat },
}

struct Shown {
    seen: Seen,
    places: HashMap<usize, Affine3A>,
}

pub struct Gestures {
    sight: Sight,
    beam_end: Option<usize>,
    melts: Vec<usize>,
    gravity: f32,
    random: Rng,
    shown: HashMap<u8, Shown>,
    pub sparks: usize,
}

fn place_of_the_effects(character: &Scene) -> Option<usize> {
    character.nodes.iter().position(|node| node.name == EFFECTS && node.parent == Some(0))
}

pub fn effects(character: &Scene) -> Option<Scene> {
    place_of_the_effects(character).map(|node| character.copy_of(node))
}

impl Gestures {
    pub fn new(character: &Scene, first_spark: usize, gravity: f32) -> Self {
        let scene = effects(character).unwrap_or_default();
        let sight = Sight::new(&scene, first_spark);
        let start = place_of_the_effects(character).unwrap_or_default();
        let ends = character.beam_ends.iter().filter_map(|(_, end)| end.checked_sub(start));
        Self {
            beam_end: ends.into_iter().find(|end| *end < scene.nodes.len()),
            melts: scene.glows,
            sparks: first_spark + sight.sparks(),
            sight,
            gravity,
            random: Rng::new(),
            shown: HashMap::new(),
        }
    }

    fn meet(&mut self, slot: u8, color: [f32; 4]) {
        let (sight, gravity, random) = (&self.sight, self.gravity, &mut self.random);
        self.shown.entry(slot).or_insert_with(|| {
            let mut seen = sight.begin(&sight.placed.world, gravity, random);
            seen.color(sight, color);
            Shown { seen, places: HashMap::new() }
        });
    }

    pub fn melt(&mut self, slot: u8, color: [f32; 4], at: Option<Vec3>) {
        let (Some(end), true) = (self.beam_end, at.is_some() || self.shown.contains_key(&slot)) else { return };
        self.meet(slot, color);
        let Some(shown) = self.shown.get_mut(&slot) else { return };
        if let Some(at) = at {
            shown.places.insert(end, Affine3A { translation: at.into(), ..self.sight.placed.world[end] });
        }
        for node in &self.melts {
            if let Some(emitter) = shown.seen.emitter(&self.sight, *node) {
                emitter.let_emit(at.is_some());
            }
        }
    }

    pub fn show(&mut self, slot: u8, color: [f32; 4], gesture: Gesture) {
        const BLOCK_AHEAD: f32 = 0.34;
        const SCATTERED: f32 = 0.3;
        self.meet(slot, color);
        let (sight, random) = (&self.sight, &mut self.random);
        let Some(shown) = self.shown.get_mut(&slot) else { return };
        let ahead = |toward: Vec2| Vec3::new(0.0, toward.x, toward.y).normalize_or_zero();
        let turned = |at: Vec3, toward: Vec2| Affine3A::from_rotation_translation(facing(toward), at);
        let upright = |node: usize, at: Vec3| Affine3A { translation: at.into(), ..sight.placed.world[node] };
        let near = |at: Vec3, random: &mut Rng| {
            at + Vec3::new(random.f32() - 0.5, random.f32() - 0.5, random.f32() - 0.5) * (2.0 * SCATTERED)
        };
        match gesture {
            Gesture::Jumps { at } => shown.play(sight, "JumpParticle", |node| upright(node, at)),
            Gesture::Lands { at } => shown.play(sight, "LandParticle", |node| upright(node, at)),
            Gesture::Stamps { at } => shown.play(sight, "FootParticle", |node| upright(node, at)),
            Gesture::Swings { at, toward } => shown.play(sight, "PunchParticle", |_| turned(at, toward)),
            Gesture::Blocks { hip, toward } => {
                shown.play(sight, "BlockParticle", |_| turned(hip + ahead(toward) * BLOCK_AHEAD, toward));
            }
            Gesture::Parries { at } => {
                let at = near(at, random);
                shown.play(sight, "ParryParticle", |node| upright(node, at));
            }
            Gesture::FallsOut { at, turn } => {
                shown.play(sight, "FallOutPart", |_| Affine3A::from_rotation_translation(turn, at));
            }
            Gesture::Bleeds { at, toward, damage } => {
                let drops = 5 + (damage * 0.5) as u32;
                shown.bleed(sight, turned(at + ahead(toward), toward), 1.0 + damage * 2.0, drops);
            }
            Gesture::IsPunchedFar { hip, toward } => {
                shown.bleed(sight, turned(hip + ahead(toward), toward), 61.0, 20);
            }
        }
    }

    pub fn step(&mut self, seconds: f32) {
        for shown in self.shown.values_mut() {
            let world = self.sight.placed.changed(|node, placed| shown.places.get(&node).copied().unwrap_or(placed));
            shown.seen.step(&self.sight, &world, seconds);
        }
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.shown.values().flat_map(|shown| self.sight.emitters(&shown.seen, |node| self.sight.placed.shown[node]))
    }
}

impl Shown {
    fn play(&mut self, sight: &Sight, script: &str, place: impl Fn(usize) -> Affine3A) {
        let Some(node) = sight.node_with(script) else { return };
        self.places.insert(node, place(node));
        let world = sight.placed.changed(|node, placed| self.places.get(&node).copied().unwrap_or(placed));
        let plays =
            |own: &usize| sight.is_under(*own, node) && sight.placed.shown[*own] && !sight.is_made_by_others(*own);
        for own in (0..world.len()).filter(plays) {
            if let Some(emitter) = self.seen.emitter(sight, own) {
                emitter.follow(world[own]);
                emitter.play();
            }
        }
    }

    fn bleed(&mut self, sight: &Sight, place: Affine3A, speed: f32, drops: u32) {
        let Some(node) = sight.node_with("DamageParticle") else { return };
        self.places.insert(node, place);
        if let Some(emitter) = self.seen.emitter(sight, node) {
            emitter.follow(place);
            emitter.set_top_speed(speed);
            emitter.spray(drops);
        }
    }
}
