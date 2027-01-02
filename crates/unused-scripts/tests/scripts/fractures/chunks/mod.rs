mod breaking;
mod hulls;
mod making;
mod samples;

use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{Local, Object};
use sf_unused_scripts::ultimate_fracturing::chunks::chunk::{
    Collider, CollisionInfo, FracturedChunk, Look, Renderer, Rigidbody, Shape,
};
use sf_unused_scripts::ultimate_fracturing::chunks::fractured_object::{
    AudioClip, Call, FractureEvents, FracturedObject, Happening, PrefabInfo, SingleMesh, Surroundings,
};
use sf_unused_scripts::ultimate_fracturing::fracture_settings::FractureSettings;
use sf_unused_scripts::ultimate_fracturing::vertex_data::Mesh;

use super::split::grid;
use super::{listed, spot};
use crate::answers::{Answers, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const CLIPS: [&str; 6] = ["detaches", "free 0", "free 1", "explodes", "impact", "shot"];
const PREFABS: [&str; 4] = ["detaches", "free", "explodes", "impact"];
const LISTENERS: [&str; 3] = ["hears of hits", "hears of the free", "hears of any"];
const MADE_LATER: usize = 10;

pub struct Around<'a> {
    pub dice: &'a mut Dice,
    pub random: UnityRandom,
    told: &'a mut Answers,
    made: Vec<String>,
    sample: samples::Sample,
}

impl<'a> Around<'a> {
    pub fn begin(dice: &'a mut Dice, told: &'a mut Answers) -> Self {
        let random = UnityRandom::new(dice.roll(1_000_000) as i32);
        Self { dice, random, told, made: vec![], sample: samples::Sample::default() }
    }

    pub fn say(&mut self, words: impl std::fmt::Display) {
        self.told.say(words);
    }
}

impl Surroundings for Around<'_> {
    fn random(&mut self) -> &mut UnityRandom {
        &mut self.random
    }

    fn happens(&mut self, what: Happening) {
        match what {
            Happening::Sound { clip, at } => self.say(format_args!("sound {} {}", CLIPS[clip], words(at))),
            Happening::Prefab { game_object, at, seconds_to_die } => {
                let name = format!("{}{}(Clone)", PREFABS[game_object / MADE_LATER], game_object % MADE_LATER);
                let stays = seconds_to_die.map_or_else(|| "stays".to_owned(), word);
                self.made.push(format!("made {name} {} {stays}", words(at)));
            }
            Happening::ExplosionForce { chunk, force, at, radius, upwards_modifier } => {
                let (radius, upwards) = (word(radius), word(upwards_modifier));
                self.say(format_args!("force chunk{chunk} {} {} {radius} {upwards}", word(force), words(at)));
            }
        }
    }

    fn log(&mut self, message: &str) {
        self.say(format_args!("log {message}"));
    }

    fn send_message(&mut self, call: &Call, collision: Option<&mut CollisionInfo>) {
        let message = format!("message {} {}", LISTENERS[call.game_object], call.method);
        let Some(info) = collision else { return self.say(message) };
        let flags = [info.is_main, info.cancel_collision_event].map(yes).join(" ");
        self.say(format_args!("{message} chunk{} {flags} {}", info.chunk, words(info.collision_point)));
        info.cancel_collision_event = self.dice.one_in(4);
    }
}

fn some_prefabs(dice: &mut Dice, kind: usize) -> Vec<PrefabInfo> {
    dice.some(0, 2, |dice, number| {
        let drawn = share(dice, 4.0);
        let min_life_time = dice.of(&[0.0, drawn]);
        let max_life_time = dice.of(&[0.0, 3.0]);
        PrefabInfo { min_life_time, max_life_time, game_object: kind * MADE_LATER + number as usize }
    })
}

fn clip(dice: &mut Dice, clip: usize) -> AudioClip {
    AudioClip { clip, seconds: 0.25 + share(dice, 16.0) }
}

fn maybe_a_clip(dice: &mut Dice, number: usize) -> Option<usize> {
    dice.chance().then(|| clip(dice, number).clip)
}

fn maybe_a_listener(dice: &mut Dice, game_object: usize, method: &str) -> Option<Call> {
    dice.one_in(3).then(|| Call { game_object, method: method.into() })
}

fn some_events(dice: &mut Dice) -> FractureEvents {
    let detach_min_mass = share(dice, 16.0);
    let detach_min_velocity = share(dice, 8.0);
    let detach_exit_force = share(dice, 3.0);
    let detach_upwards_modifier = share(dice, 4.0);
    let detach_sound = maybe_a_clip(dice, 0);
    let detach_prefabs = some_prefabs(dice, 0);
    let detach_collision_call = maybe_a_listener(dice, 0, "OnHit");
    let least = share(dice, 8.0);
    let detached_life_time = [least, 1.0 + share(dice, 8.0)];
    let detached_offscreen_life_time = dice.of(&[f32::INFINITY, 0.5]);
    let detached_min_mass = share(dice, 16.0);
    let detached_min_velocity = share(dice, 8.0);
    let detached_max_sounds = dice.roll(3) as usize;
    let detached_sounds = dice.some(0, 2, |dice, number| clip(dice, 1 + number as usize));
    let detached_max_prefabs = dice.roll(3) as usize;
    let detached_prefabs = some_prefabs(dice, 1);
    let detached_collision_call = maybe_a_listener(dice, 1, "OnFree");
    let explosion_sound = maybe_a_clip(dice, 3);
    let explosion_prefabs_instance_count = dice.roll(4) as usize;
    let explosion_prefabs = some_prefabs(dice, 2);
    let impact_sound = maybe_a_clip(dice, 4);
    let impact_prefabs = some_prefabs(dice, 3);
    let detached_any_call = maybe_a_listener(dice, 2, "OnAny");
    FractureEvents {
        detach_min_mass,
        detach_min_velocity,
        detach_exit_force,
        detach_upwards_modifier,
        detach_sound,
        detach_prefabs,
        detach_collision_call,
        detached_life_time,
        detached_offscreen_life_time,
        detached_min_mass,
        detached_min_velocity,
        detached_max_sounds,
        detached_sounds,
        detached_max_prefabs,
        detached_prefabs,
        detached_collision_call,
        explosion_sound,
        explosion_prefabs_instance_count,
        explosion_prefabs,
        impact_sound,
        impact_prefabs,
        detached_any_call,
    }
}

fn renderer() -> Renderer {
    Renderer { is_enabled: true, is_visible: false, materials: vec![], look: Look::default() }
}

fn a_chunk(around: &mut Around, number: usize) -> FracturedChunk {
    let velocity = if around.dice.chance() { spot(around.dice) } else { Vec3::ZERO };
    let local = Local { position: grid(around.dice, 5), rotation: Quat::IDENTITY, scale: ONE };
    let mut chunk = FracturedChunk::new(format!("chunk{number}"), Mesh::default(), local, renderer());
    chunk.collider = Some(Collider::trigger(Shape::Box));
    chunk.rigidbody = Some(Rigidbody { is_kinematic: true, mass: 1.0, velocity });
    let color = [0; 3].map(|_| around.random.value());
    chunk.on_create_from_fractured_object(around.dice.roll(3) as i32 - 1, color);
    chunk.is_support_chunk = around.dice.one_in(4);
    chunk.dont_delete_after_broken = around.dice.one_in(4);
    let color = chunk.random_material_color.map(word).join(" ");
    around.say(format_args!("{} {color}", chunk.split_sub_mesh_index));
    chunk
}

pub fn broken(around: &mut Around) -> FracturedObject {
    let dice = &mut *around.dice;
    let place = Local { position: grid(dice, 5), rotation: Quat::IDENTITY, scale: ONE };
    let mut own = FracturedObject::new("broken".into(), Object::world().holding(place));
    own.start_static = dice.one_in(4);
    own.settings = FractureSettings {
        generate_chunk_connection_info: !dice.one_in(6),
        chunk_connection_min_area: dice.of(&[0.0, 0.25]),
        chunk_connection_strength: share(dice, 16.0),
        chunk_horizontal_radius_support_strength: dice.of(&[f32::INFINITY, 1.5]),
        support_chunks_are_indestructible: !dice.one_in(4),
        ..FractureSettings::default()
    };
    own.events = some_events(dice);
    let count = 2 + dice.roll(6) as usize;
    own.chunks = (0..count).map(|number| Some(a_chunk(around, number))).collect();
    for _ in 0..count * 2 {
        let one = around.dice.roll(count as u32) as usize;
        let other = around.dice.roll(count as u32) as usize;
        let area = share(around.dice, 16.0);
        if one != other {
            own.connect_to(one, other, area);
        }
    }
    for chunk in own.chunks.iter_mut().flatten() {
        chunk.awake();
    }
    own.single_mesh_object = around.dice.chance().then(|| SingleMesh {
        name: "whole".into(),
        mesh: Mesh::default(),
        local: place,
        renderer: renderer(),
    });
    own
}

pub fn tell(own: &FracturedObject, around: &mut Around) {
    for made in std::mem::take(&mut around.made) {
        around.say(made);
    }
    let is_drawn = own.single_mesh_object.as_ref().is_some_and(|whole| whole.renderer.is_enabled);
    let flags = [own.is_using_single_mesh_object_draw, own.has_detached_chunks(), is_drawn].map(yes).join(" ");
    around.say(format_args!("{flags} {}", own.chunks.len()));
    for chunk in &own.chunks {
        let Some(chunk) = chunk else {
            around.say("gone");
            continue;
        };
        let collider = chunk.collider.expect("every chunk here has a collider");
        let is_kinematic = chunk.rigidbody.is_some_and(|rigidbody| rigidbody.is_kinematic);
        let state = [chunk.is_detached_chunk, chunk.is_non_supported_chunk, chunk.visited, is_kinematic];
        let shown = [collider.is_trigger, collider.is_enabled, chunk.renderer.is_enabled];
        let (state, shown) = (state.map(yes).join(" "), shown.map(yes).join(" "));
        let beside = chunk.adjacent_chunks.iter().map(|other| format!("{}:{}", other.chunk, word(other.area)));
        let timers = chunk.die_timers.iter().map(|timer| word(timer.seconds_to_die));
        let place = format!("{} {}", yes(chunk.is_in_the_object), words(chunk.local.position));
        around.say(format_args!("{place} {state} {shown} {} {}", listed(beside), listed(timers)));
    }
}

pub fn one_of(own: &FracturedObject, dice: &mut Dice) -> Option<usize> {
    let left: Vec<usize> = (0..own.chunks.len()).filter(|chunk| own.chunks[*chunk].is_some()).collect();
    if left.is_empty() { None } else { Some(left[dice.roll(left.len() as u32) as usize]) }
}
