use std::collections::{BTreeMap, HashMap};

use fastrand::Rng;
use glam::{Affine3A, Quat, Vec3};
use sf_characters::Source;
use sf_maps::draw::{LineLook, Node, Pictures, Scene, Shot, Spray};
use sf_maps::{CallAction, NodeId};
use sf_physics::math;
use sf_physics::unity::{Local, Object};
use sf_stage::Happening;

use crate::enable_particle_if_active::EnableParticleIfActive;
use crate::line::Stroke;
use crate::map_sounds::OneShotOnTheMap;
use crate::mixer::Tone;
use crate::noises::Hum;
use crate::particles::{Carrier, Emitter, Obstacles};
use crate::place::matrix_of;
use crate::set_line_positions::{LineRenderer, SetLinePositions};
use crate::sight::{Seen, Sight};
use crate::weapons::{Model, Thing};

#[derive(Clone, Debug)]
pub struct Saw {
    pub locals: HashMap<usize, Local>,
    pub particle: usize,
    pub voice: usize,
    pub volume: f32,
    pub cutoff: f32,
    pub hits: Vec<(Vec3, Quat)>,
}

#[derive(Clone, Debug)]
pub struct LevelNow {
    pub places: HashMap<usize, Object>,
    pub before_they_moved: HashMap<usize, Object>,
    pub switched: HashMap<usize, bool>,
}

#[derive(Clone, Debug)]
pub struct Made {
    pub id: u64,
    pub level: Option<LevelNow>,
    pub saw: Option<Saw>,
    pub thing: Thing,
    pub root: Object,
    pub bodies: Vec<Option<Object>>,
    pub speeds: Vec<Option<Vec3>>,
    pub lines_through: Option<Vec<Option<Vec3>>>,
    pub is_hurting: bool,
    pub size: f32,
    pub hole: Option<f32>,
    pub sucks_with: Option<f32>,
    pub beams: Vec<f32>,
    pub moved_parts: Vec<Object>,
    pub switched_parts: Vec<bool>,
    pub on_the_root: Vec<(usize, Object)>,
    pub before_it_moved: Vec<(usize, Object)>,
    pub switched_on: Vec<usize>,
    pub switched_off: Vec<usize>,
    pub flashes: u32,
    pub glows: bool,
}

impl Made {
    pub fn new(id: u64, thing: Thing, root: Object) -> Self {
        Self {
            id,
            level: None,
            saw: None,
            thing,
            root,
            bodies: vec![],
            speeds: vec![],
            lines_through: None,
            is_hurting: false,
            size: 1.0,
            hole: None,
            sucks_with: None,
            beams: vec![],
            moved_parts: vec![],
            switched_parts: vec![],
            on_the_root: vec![],
            before_it_moved: vec![],
            switched_on: vec![],
            switched_off: vec![],
            flashes: 0,
            glows: false,
        }
    }

    fn body(&self, number: Option<usize>) -> Option<&Object> {
        self.bodies.get(number?)?.as_ref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub device: u64,
    pub beam: usize,
    pub at: Vec3,
    pub turn: Quat,
}

struct Kind {
    sight: Sight,
    nodes_of_the_tree: Vec<Option<usize>>,
    sources: Vec<usize>,
    bodies: Vec<usize>,
    drawn: Vec<usize>,
    lines: Vec<(usize, LineLook)>,
    follows: Vec<(usize, usize)>,
    sprays: Vec<Vec<Spray>>,
    active: Vec<bool>,
    enabled_after: Vec<(usize, f32)>,
    beams: Vec<usize>,
    moved_parts: Vec<usize>,
    switched_parts: Vec<usize>,
    beam_ends: Vec<(usize, usize)>,
    hole: Option<(usize, usize)>,
    flash: Option<usize>,
    glows: EnableParticleIfActive,
    is_fire: bool,
}

struct Shown {
    thing: Thing,
    is_on: Option<Vec<bool>>,
    saw: Option<Saw>,
    world: Vec<Affine3A>,
    beams: Vec<f32>,
    lines_through: HashMap<usize, Vec3>,
    seen: Seen,
    is_hurting: bool,
    age: f32,
    switched_on: Vec<usize>,
    switched_off: Vec<usize>,
    switched_parts: Vec<bool>,
    flashes: u32,
    sucks_with: Option<f32>,
}

pub struct Devices {
    kinds: HashMap<Thing, Kind>,
    gravity: f32,
    shown: BTreeMap<u64, Shown>,
    told: HashMap<u64, Vec<Happening>>,
    random: Rng,
    fire_began: bool,
    pub sparks: usize,
}

pub fn things<'a>(
    shots: &'a [Option<Shot>],
    pictures: &'a Pictures,
    held: &'a [Scene],
    wings: &'a [Scene],
    dropped: &'a [Option<Scene>],
) -> impl Iterator<Item = (Thing, &'a Scene)> {
    let shots = shots.iter().enumerate().filter_map(|(weapon, shot)| Some((weapon, shot.as_ref()?)));
    let shots = shots.filter(|(_, shot)| shot.flights.is_empty());
    let shots = shots.map(|(weapon, shot)| (Source::Shot(weapon), &shot.scene));
    let effects = pictures.effects.iter().enumerate().filter(|(_, effect)| effect.flights.is_empty());
    let effects = effects.map(|(effect, shot)| (Source::Effect(effect), &shot.scene));
    let spawned = pictures.spawnables.iter().enumerate().map(|(object, scene)| (Source::Spawned(object), scene));
    let made = shots.chain(effects).chain(spawned).map(|(source, scene)| (Thing::Made(source), scene));
    let held = (0..).zip(held).map(|(weapon, scene)| (Thing::InHand(weapon), scene));
    let has_a_rotor = |scene: &&Scene| (0..scene.nodes.len()).any(|node| runs(scene, node, "Spin"));
    let with_rotors = (0..)
        .zip(dropped)
        .filter_map(move |(weapon, scene)| Some((Thing::Lying(weapon), scene.as_ref().filter(has_a_rotor)?)));
    let wings = (0..).zip(wings).map(|(ability, scene)| (Thing::Wings(ability), scene));
    made.chain(held).chain(wings).chain(with_rotors)
}

fn runs(scene: &Scene, node: usize, script: &str) -> bool {
    scene.nodes[node].scripts.iter().any(|name| &**name == script)
}

fn is_drawn(scene: &Scene, node: usize) -> bool {
    scene.drawables.iter().any(|drawable| drawable.node == node && drawable.enabled)
}

pub fn models(of: Thing, scene: &Scene) -> impl Iterator<Item = (Model, Scene)> {
    let drawn = (0..scene.nodes.len()).filter(|node| is_drawn(scene, *node));
    drawn.map(move |node| {
        let mut own = scene.copy_of(node);
        own.drawables.retain(|drawable| drawable.node == 0);
        own.nodes.truncate(1);
        own.nodes[0] = Node { scale: [1.0; 3], ..own.nodes[0].clone() };
        (Model::Part { of, node: node as u16 }, own)
    })
}

/// The engine puts what a taken weapon switches on into its list children first, and draws by it at equal depth.
fn children_first(parents: &[Option<usize>], above: Option<usize>) -> Vec<usize> {
    let children = (0..parents.len()).filter(|node| parents[*node] == above);
    children.flat_map(|node| children_first(parents, Some(node)).into_iter().chain([node])).collect()
}

impl Kind {
    fn new(thing: Thing, scene: &Scene, first_spark: usize) -> Self {
        let sight = Sight::new(scene, first_spark);
        let nodes = || 0..scene.nodes.len();
        let runs = |node: &usize, script: &str| runs(scene, *node, script);
        let mut drawn: Vec<usize> = match thing {
            Thing::InHand(_) => children_first(&sight.parents, None),
            Thing::Made(_) | Thing::Wings(_) | Thing::Lying(_) => nodes().collect(),
        };
        drawn.retain(|node| is_drawn(scene, *node));
        let flash = scene.particles.iter().map(|own| own.node).find(|node| sight.placed.shown[*node]);
        Self {
            sight,
            nodes_of_the_tree: Vec::new(),
            sources: scene.sources.clone(),
            bodies: nodes().filter(|node| scene.nodes[*node].mass.is_some()).collect(),
            drawn,
            lines: scene.lines.clone(),
            active: scene.nodes.iter().map(|node| node.active).collect(),
            enabled_after: scene.enabled_after.clone(),
            beams: nodes().filter(|node| runs(node, "SetScaleByRayCast")).collect(),
            moved_parts: nodes()
                .filter(|node| match thing {
                    Thing::Lying(_) => runs(node, "Spin"),
                    _ => runs(node, "Translate") || scene.animated.contains(node),
                })
                .collect(),
            switched_parts: scene.switched.iter().copied().collect(),
            beam_ends: scene.beam_ends.clone(),
            hole: scene.holes.first().copied(),
            flash,
            glows: EnableParticleIfActive { parts: scene.glows.clone() },
            is_fire: nodes().any(|node| runs(&node, "AddFire")),
            follows: scene.follows.clone(),
            sprays: scene.sprays.clone(),
        }
    }

    fn is_shown(&self, node: usize, shown: &Shown) -> bool {
        if let Some(is_on) = &shown.is_on {
            return is_on[node];
        }
        let is_on = |node: &usize| {
            let is_late = || self.enabled_after.iter().any(|(own, after)| own == node && shown.age >= *after);
            let switched = self.switched_parts.iter().position(|own| own == node);
            if let Some(is_on) = switched.and_then(|index| shown.switched_parts.get(index)) {
                return *is_on;
            }
            let is_the_saw = || {
                let saw = shown.saw.as_ref().map(|saw| saw.voice);
                saw.is_some() && saw.as_ref() == self.sources.get(*node)
            };
            let is_on = self.active[*node] || shown.switched_on.contains(node) || is_late() || is_the_saw();
            is_on && !shown.switched_off.contains(node)
        };
        std::iter::successors(Some(node), |node| self.sight.parents[*node]).all(|node| is_on(&node))
    }

    fn hear(&self, shown: &mut Shown, is_on: &[bool], id: u64, what: &Happening) {
        match *what {
            Happening::PlayedParticles { node } => {
                let Some(node) = self.in_the_picture(node) else { return };
                shown.seen.play(&self.sight, |own| is_on[own] && self.sight.is_under(own, node));
            }
            Happening::StoppedParticles { node } => {
                let Some(node) = self.in_the_picture(node) else { return };
                shown.seen.stop(&self.sight, |own| self.sight.is_under(own, node));
            }
            Happening::Called { node, action: CallAction::PlaySound } => {
                let Some(node) = self.in_the_picture(node) else { return };
                self.sight.play_the_sound_at(&mut shown.seen, id, node);
            }
            Happening::Called { node, action: CallAction::PlayOneShot { clip } } => {
                let Some(node) = self.in_the_picture(node) else { return };
                self.sight.play_the_sound_of_an_event(&mut shown.seen, id, node, clip);
            }
            Happening::PlayedOneShot { node, clip, volume, pitch } => {
                let Some(node) = self.in_the_picture(node) else { return };
                self.sight.play_one_shot(&mut shown.seen, id, OneShotOnTheMap { node, clip, volume, pitch });
            }
            _ => {}
        }
    }

    fn holds_the_hole(&self, node: usize) -> bool {
        self.hole.is_some_and(|(hole, _)| self.sight.is_under(hole, node))
    }

    fn stretched(&self, node: usize, made: &Made) -> math::Vec3 {
        let beam = self.beams.iter().position(|beam| *beam == node).and_then(|beam| made.beams.get(beam));
        match (beam, made.hole.filter(|_| self.hole.is_some_and(|(hole, _)| hole == node))) {
            (Some(length), _) => math::vec3(1.0, 1.0, *length),
            (None, Some(size)) => math::vec3(size, size, size),
            (None, None) if node == 0 => math::vec3(made.size, made.size, made.size),
            _ => math::vec3(1.0, 1.0, 1.0),
        }
    }

    fn in_the_picture(&self, node_of_the_tree: usize) -> Option<usize> {
        self.nodes_of_the_tree.get(node_of_the_tree).copied().flatten()
    }

    fn in_the_scene<T: Clone>(&self, of_the_tree: &HashMap<usize, T>) -> HashMap<usize, T> {
        of_the_tree.iter().filter_map(|(node, own)| Some((self.in_the_picture(*node)?, own.clone()))).collect()
    }

    fn moved_by_itself(&self, node: usize, made: &Made) -> Option<Object> {
        let source = self.sources.get(node);
        let of_the_saw = || made.saw.as_ref()?.locals.get(source?).map(|own| made.root.holding(*own));
        let moved_part = || made.moved_parts.get(self.moved_parts.iter().position(|own| *own == node)?).cloned();
        let on_the_root = || made.on_the_root.iter().find(|(own, _)| *own == node).map(|(_, object)| object.clone());
        of_the_saw().or_else(moved_part).or_else(on_the_root)
    }

    fn world_before_the_late_update(&self, made: &Made, beams: Vec<f32>) -> Option<Vec<Affine3A>> {
        if let Some(level) = made.level.as_ref().filter(|level| !level.before_they_moved.is_empty()) {
            let mut places = self.in_the_scene(&level.places);
            places.extend(self.in_the_scene(&level.before_they_moved));
            return Some(self.sight.placed.with(&places));
        }
        let has_moved = !made.before_it_moved.is_empty() || beams != made.beams;
        has_moved.then(|| {
            let before = made.before_it_moved.iter().chain(&made.on_the_root).cloned();
            self.world(&Made { beams, on_the_root: before.collect(), ..made.clone() })
        })
    }

    fn world(&self, made: &Made) -> Vec<Affine3A> {
        if let Some(level) = &made.level {
            return self.sight.placed.with(&self.in_the_scene(&level.places));
        }
        let mut objects: Vec<Object> = Vec::with_capacity(self.sight.parents.len());
        for (node, parent) in self.sight.parents.iter().enumerate() {
            let own = self.sight.placed.own(node);
            let object = self.moved_by_itself(node, made).unwrap_or_else(|| {
                let hanging = parent.map_or_else(|| Object::new(own, []), |parent| objects[parent].holding(own));
                let stretched =
                    |object: &Object| object.with_scale(object.own().scale.multiply(self.stretched(node, made)));
                match made.body(self.bodies.iter().position(|body| *body == node)) {
                    _ if node == 0 => stretched(&made.root.with_scale(own.scale)),
                    Some(body) => stretched(&body.with_scale(own.scale)),
                    None => stretched(&hanging),
                }
            });
            objects.push(object);
        }
        for (node, target) in &self.follows {
            let above = self.sight.parents[*node].map_or_else(Object::world, |parent| objects[parent].clone());
            let position = above.inverse_point(objects[*target].place().position);
            objects[*node] = above.holding(Local { position, ..objects[*node].own() });
        }
        let mut world: Vec<Affine3A> = objects.iter().map(matrix_of).collect();
        let has_ends = self.beams.is_empty() || !made.beams.is_empty();
        for (beam, end) in self.beam_ends.iter().filter(|_| has_ends) {
            world[*end].translation = world[*beam].transform_point3(Vec3::Z).into();
        }
        world
    }
}

impl Devices {
    pub fn new<'a>(things: impl Iterator<Item = (Thing, &'a Scene)>, first_spark: usize, gravity: f32) -> Self {
        let mut sparks = first_spark;
        let kinds = things.map(|(thing, scene)| {
            let kind = Kind::new(thing, scene, sparks);
            sparks += scene.particles.len();
            (thing, kind)
        });
        let kinds = kinds.collect();
        Self {
            kinds,
            gravity,
            shown: BTreeMap::new(),
            told: HashMap::new(),
            random: Rng::new(),
            fire_began: false,
            sparks,
        }
    }

    #[must_use]
    pub fn with_the_places(mut self, source: fn(usize) -> Source, places: &[Vec<NodeId>]) -> Self {
        for (number, places) in places.iter().enumerate() {
            if let Some(kind) = self.kinds.get_mut(&Thing::Made(source(number))) {
                let in_the_scene = |place: &NodeId| kind.sources.iter().position(|source| *source == *place as usize);
                kind.nodes_of_the_tree = places.iter().map(in_the_scene).collect();
            }
        }
        self
    }

    pub fn hear(&mut self, device: u64, what: Happening) {
        self.told.entry(device).or_default().push(what);
    }

    pub fn follow(&mut self, made: &[Made], lit: &[Lit], seconds: f32, obstacles: &Obstacles) {
        self.shown.retain(|id, _| made.iter().any(|made| made.id == *id));
        self.told.retain(|id, _| made.iter().any(|made| made.id == *id));
        for made in made {
            let Some(kind) = self.kinds.get(&made.thing) else { continue };
            let world = kind.world(made);
            self.fire_began |= kind.is_fire && !self.shown.contains_key(&made.id);
            let shown = self.shown.entry(made.id).or_insert_with(|| Shown {
                thing: made.thing,
                is_on: None,
                saw: None,
                seen: kind.sight.begin(&world, self.gravity, &mut self.random),
                world: vec![],
                beams: vec![],
                lines_through: HashMap::new(),
                is_hurting: false,
                age: 0.0,
                switched_on: vec![],
                switched_off: vec![],
                switched_parts: vec![],
                flashes: 0,
                sucks_with: None,
            });
            shown.age += seconds;
            shown.is_on =
                made.level.as_ref().map(|level| kind.sight.placed.shown_with(&kind.in_the_scene(&level.switched)));
            shown.saw.clone_from(&made.saw);
            shown.switched_on.clone_from(&made.switched_on);
            shown.switched_off.clone_from(&made.switched_off);
            shown.switched_parts.clone_from(&made.switched_parts);
            let is_on: Vec<bool> = (0..world.len()).map(|node| kind.is_shown(node, shown)).collect();
            shown.seen.switch(&kind.sight, &world, &is_on);
            if made.flashes > shown.flashes {
                let is_flash = |node: usize| kind.flash.is_some_and(|flash| kind.sight.is_under(node, flash));
                shown.seen.play(&kind.sight, is_flash);
            }
            for what in self.told.remove(&made.id).unwrap_or_default() {
                kind.hear(shown, &is_on, made.id, &what);
            }
            (shown.flashes, shown.sucks_with) = (made.flashes, made.sucks_with.or(shown.sucks_with));
            if let Some((size, (_, sucks))) = made.sucks_with.zip(kind.hole)
                && let Some(emitter) = shown.seen.emitter(&kind.sight, sucks)
            {
                emitter.set_emission_rate(size * 200.0);
            }
            kind.glows.update(made.glows, |node, emits| {
                if let Some(emitter) = shown.seen.emitter(&kind.sight, node) {
                    emitter.let_emit(emits);
                }
            });
            if let Some(saw) = &made.saw
                && let Some(particle) = kind.sources.iter().position(|source| *source == saw.particle)
            {
                let (scale, ..) = world[particle].to_scale_rotation_translation();
                for (at, turn) in &saw.hits {
                    let place = Affine3A::from_scale_rotation_translation(scale, *turn, *at);
                    shown.seen.spray(&kind.sight, particle, place, 1);
                }
            }
            for lit in lit.iter().filter(|lit| lit.device == made.id) {
                let place = Affine3A::from_rotation_translation(lit.turn, lit.at);
                for spray in kind.sprays.get(lit.beam).into_iter().flatten() {
                    shown.seen.spray(&kind.sight, spray.node, place, spray.particles);
                }
            }
            shown.seen.hang_on(&kind.sight, &kind.bodies, |body| {
                let speed = (*made.speeds.get(body)?)?;
                Some(Carrier { at: world[kind.bodies[body]].translation.into(), speed })
            });
            let beams = std::mem::replace(&mut shown.beams, made.beams.clone());
            match kind.world_before_the_late_update(made, beams) {
                Some(before) => {
                    shown.seen.step(&kind.sight, &before, seconds, obstacles);
                    shown.seen.follow(&kind.sight, &world);
                }
                None => shown.seen.step(&kind.sight, &world, seconds, obstacles),
            }
            (shown.world, shown.is_hurting) = (world, made.is_hurting);
            let through = made.lines_through.iter().flatten().zip(&kind.bodies);
            shown.lines_through = through.filter_map(|(place, node)| Some((*node, (*place)?))).collect();
        }
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Shown)> {
        self.shown.values().filter_map(|shown| Some((self.kinds.get(&shown.thing)?, shown)))
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(kind, shown)| {
            let drawn = kind.drawn.iter().filter(|node| kind.is_shown(**node, shown));
            drawn.map(|node| (Model::Part { of: shown.thing, node: *node as u16 }, shown.world[*node]))
        })
    }

    pub fn models_and_roots(&self) -> impl Iterator<Item = (Model, Affine3A, Vec3)> {
        let loose = self.each().filter(|(_, shown)| matches!(shown.thing, Thing::Made(_)));
        loose.flat_map(|(kind, shown)| {
            let drawn = kind.drawn.iter().filter(|node| kind.is_shown(**node, shown));
            let root = shown.world[0].translation.into();
            drawn.map(move |node| (Model::Part { of: shown.thing, node: *node as u16 }, shown.world[*node], root))
        })
    }

    pub fn take_new_fire(&mut self) -> bool {
        std::mem::take(&mut self.fire_began)
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        self.shown.iter().flat_map(|(id, shown)| {
            let kind = self.kinds.get(&shown.thing);
            kind.into_iter().flat_map(move |kind| {
                let saw = shown.saw.as_ref().and_then(|saw| {
                    kind.sources.iter().position(|source| *source == saw.voice).map(|voice| (voice, saw))
                });
                let hums = kind.sight.hums(&shown.seen, *id, |node| kind.is_shown(node, shown));
                hums.map(move |(node, mut hum)| {
                    hum = match shown.sucks_with.filter(|_| kind.holds_the_hole(node)) {
                        Some(size) => Hum { tone: Tone { volume: size / 2.0, ..hum.tone }, ..hum },
                        None => hum,
                    };
                    if let Some((_, saw)) = saw.filter(|(voice, _)| *voice == node) {
                        hum.tone.volume = saw.volume;
                        hum.tone.cutoff = saw.cutoff;
                    }
                    hum
                })
            })
        })
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.each().flat_map(|(kind, shown)| kind.sight.emitters(&shown.seen, |node| kind.is_shown(node, shown)))
    }

    pub fn ribbons(&self) -> impl Iterator<Item = Stroke<'_>> {
        self.each().flat_map(|(kind, shown)| {
            let lines = kind.lines.iter().filter(|(node, _)| kind.is_shown(*node, shown));
            let lines = lines.map(|(_, look)| {
                let now = |node: usize| shown.world[node].translation.into();
                let at = |node: usize| shown.lines_through.get(&node).copied().unwrap_or_else(|| now(node));
                let LineRenderer { positions: points, shared_material: material } =
                    SetLinePositions::from(look).update(look.material, shown.is_hurting, at);
                let LineLook { corner_vertices, cap_vertices, width, .. } = *look;
                Stroke { material, points, corner_vertices, cap_vertices, width, width_along: &look.width_along }
            });
            kind.sight.ribbons(&shown.seen, |_| true).chain(lines)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_characters::Source;
    use sf_maps::draw::{Amount, LineLook, Node, OneShots, ParticleSystem, Particles, Scene, Voice};
    use sf_maps::sound::{Bus, SoundId};
    use sf_maps::{CallAction, Curve};
    use sf_physics::math::{Transform, Vec3, vec3};
    use sf_physics::unity::Object;
    use sf_stage::Happening;

    use super::{Devices, LevelNow, Made, Saw, Thing, children_first, matrix_of};
    use crate::particles::Obstacles;
    use crate::particles::tests::{billboard, rain};

    fn at(position: Vec3) -> Object {
        Object::alone(&Transform { position, ..Transform::IDENTITY })
    }

    fn node(parent: Option<usize>, active: bool) -> Node {
        Node {
            name: String::new(),
            parent,
            active,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            layer: 0,
            mass: None,
        }
    }

    #[test]
    fn what_an_animator_moves_and_switches_on_is_drawn_there_and_from_then_on() {
        let nodes = vec![node(None, true), node(Some(0), true), node(Some(1), false)];
        let scene = Scene { nodes, animated: [1].into(), switched: [2].into(), ..Scene::default() };
        let thing = Thing::Made(Source::Effect(0));
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
        let mut seen_after = |away: f32, is_on: bool| {
            let made = Made {
                moved_parts: vec![at(vec3(0.0, 1.0, away))],
                switched_parts: vec![is_on],
                ..Made::new(1, thing, at(vec3(0.0, 1.0, 0.0)))
            };
            devices.follow(&[made], &[], 0.1, &Obstacles::default());
            let (kind, shown) = (&devices.kinds[&thing], &devices.shown[&1]);
            ([1, 2].map(|part| shown.world[part].translation.z), kind.is_shown(2, shown))
        };
        assert_eq!(seen_after(-25.0, false), ([-25.0; 2], false));
        assert_eq!(seen_after(-3.0, true), ([-3.0; 2], true));
        assert_eq!(seen_after(0.0, false), ([0.0; 2], false));
    }

    #[test]
    fn what_events_play_in_an_effect_is_heard_from_then_on_through_its_own_sources() {
        let voice = |node: usize, sound: Option<i64>| Voice {
            node,
            sound: sound.map(|path| SoundId::new("sound", path)),
            plays_at_once: false,
            loops: false,
            volume: 0.5,
            cutoff: f32::INFINITY,
            pitch: 1.5,
            pitch_varies: [1.0; 2],
            pan: 0.0,
            bus: Bus::Effects,
            grows_with_speed: None,
            pans_with_its_place: false,
            laser: None,
        };
        let clips = vec![SoundId::new("sound", 8), SoundId::new("sound", 9)];
        let scene = Scene {
            nodes: vec![node(None, true), node(Some(0), true), node(Some(0), true)],
            sources: vec![0, 4, 6],
            voices: vec![voice(1, Some(7)), voice(2, None)],
            one_shots: vec![OneShots { node: 2, source: 2, at_the_start: false, clips }],
            ..Scene::default()
        };
        let thing = Thing::Made(Source::Effect(0));
        let places = [vec![0, 4, 5, 6]];
        let mut devices =
            Devices::new(std::iter::once((thing, &scene)), 0, -20.0).with_the_places(Source::Effect, &places);
        let mut heard_after = |told: Vec<Happening>| {
            for what in told {
                devices.hear(1, what);
            }
            devices.follow(&[Made::new(1, thing, at(vec3(0.0, 0.0, 0.0)))], &[], 0.1, &Obstacles::default());
            let heard =
                devices.hums().map(|hum| (hum.sound.map(|sound| sound.path()), hum.tone.volume, hum.tone.pitch));
            heard.collect::<Vec<_>>()
        };
        assert_eq!(heard_after(vec![]), []);
        let called = |node, action| Happening::Called { node, action };
        let sword = (Some(7), 0.5, 1.5);
        assert_eq!(heard_after(vec![called(1, CallAction::PlaySound)]), [sword]);
        let scaled = Happening::PlayedOneShot { node: 3, clip: 1, volume: 0.5, pitch: Some(2.0) };
        let told = vec![called(2, CallAction::PlaySound), called(3, CallAction::PlayOneShot { clip: 8 }), scaled];
        assert_eq!(heard_after(told), [sword, (Some(8), 0.5, 1.5), (Some(9), 0.25, 2.0)]);
        devices.follow(&[], &[], 0.1, &Obstacles::default());
        assert_eq!(devices.hums().count(), 0, "an effect that is gone is silent");
    }

    #[test]
    fn a_saw_brings_its_ring_into_the_hand_and_takes_it_along() {
        const RING: usize = 70;
        let nodes = vec![node(None, true), node(Some(0), false), node(Some(1), true)];
        let scene = Scene { nodes, sources: vec![40, RING, RING + 1], ..Scene::default() };
        let thing = Thing::InHand(43);
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
        let saw = Saw {
            locals: [(RING, at(vec3(0.0, 1.0, 0.0)).own()), (RING + 1, at(vec3(0.0, 0.0, 1.0)).own())].into(),
            particle: RING + 1,
            voice: RING,
            volume: 0.0,
            cutoff: 0.0,
            hits: vec![],
        };
        for (saw, is_drawn) in [(Some(saw), true), (None, false)] {
            devices.follow(
                &[Made { saw, ..Made::new(1, thing, at(vec3(0.0, 0.0, 0.0))) }],
                &[],
                0.1,
                &Obstacles::default(),
            );
            let (kind, shown) = (&devices.kinds[&thing], &devices.shown[&1]);
            assert_eq!([0, 1, 2].map(|part| kind.is_shown(part, shown)), [true, is_drawn, is_drawn]);
        }
    }

    #[test]
    fn a_saw_throws_a_spark_from_every_cut() {
        const SPARKS: usize = 41;
        let system = ParticleSystem { per_second: Amount::Constant(0.0), in_world: true, ..rain() };
        let scene = Scene {
            nodes: vec![node(None, true), node(Some(0), true)],
            particles: vec![Particles { node: 1, system, look: billboard() }],
            sources: vec![40, SPARKS],
            ..Scene::default()
        };
        let thing = Thing::InHand(43);
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, 0.0);
        let cuts = [glam::vec3(0.0, 1.0, 2.0), glam::vec3(0.0, -3.0, 4.0)];
        let saw = Saw {
            locals: HashMap::new(),
            particle: SPARKS,
            voice: 0,
            volume: 0.0,
            cutoff: 0.0,
            hits: cuts.map(|at| (at, glam::Quat::IDENTITY)).into(),
        };
        let made = Made { saw: Some(saw), ..Made::new(1, thing, at(vec3(0.0, 0.0, 0.0))) };
        devices.follow(&[made], &[], 1e-4, &Obstacles::default());
        let emitter = devices.shown.get_mut(&1).and_then(|own| own.seen.emitter(&devices.kinds[&thing].sight, 1));
        let sparks: Vec<_> = emitter.expect("the sparks").particles.iter().map(|spark| spark.position).collect();
        assert_eq!(sparks.len(), cuts.len());
        assert!(sparks.iter().zip(cuts).all(|(spark, cut)| spark.distance(cut) < 0.01), "{sparks:?}");
    }

    #[test]
    fn a_black_hole_sucks_in_more_the_larger_it_is() {
        let system = ParticleSystem { per_second: Amount::Constant(500.0), ..rain() };
        let nodes = vec![node(None, true), node(Some(0), true), node(Some(1), true)];
        let particles = vec![Particles { node: 2, system, look: billboard() }];
        let scene = Scene { nodes, particles, holes: vec![(1, 2)], ..Scene::default() };
        let thing = Thing::Made(Source::Effect(14));
        let born_in_a_second = |size: f32| {
            let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
            let hole = Made { sucks_with: Some(size), ..Made::new(1, thing, at(vec3(0.0, 0.0, 0.0))) };
            (0..=60).for_each(|_| devices.follow(std::slice::from_ref(&hole), &[], 1.0 / 60.0, &Obstacles::default()));
            let particles = devices.shown.get_mut(&1).and_then(|own| own.seen.emitter(&devices.kinds[&thing].sight, 2));
            particles.expect("the splinters").particles.len()
        };
        assert_eq!([0.1, 0.5].map(born_in_a_second), [20, 101]);
    }

    #[test]
    fn the_parts_of_a_weapon_are_rounded_by_the_root_far_above_it() {
        let nodes = vec![node(None, true), Node { position: [0.0, -0.52, 0.0], ..node(Some(0), true) }];
        let scene = Scene { nodes, ..Scene::default() };
        let thing = Thing::InHand(0);
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
        let root = at(vec3(0.0, 8.0, 0.0)).holding(at(vec3(0.0, -10.123_456, 0.0)).own());
        devices.follow(&[Made::new(1, thing, root)], &[], 0.1, &Obstacles::default());
        let height = devices.shown[&1].world[1].translation.y;
        assert_eq!((height, (height * 1_048_576.0).fract()), ((-10.123_456 - 0.52) + 8.0, 0.0));
    }

    #[test]
    fn a_part_with_a_body_still_hangs_from_where_its_object_appeared() {
        let heavy = Node { mass: Some(1.0), ..node(Some(0), true) };
        let skin = Node { position: [0.0, -0.103, -1.175], ..node(Some(1), true) };
        let begins = Node { scale: [0.5; 3], ..node(None, true) };
        let nodes = vec![begins, heavy, skin, node(Some(0), true)];
        let scene = Scene { nodes, follows: vec![(3, 1)], ..Scene::default() };
        let thing = Thing::Made(Source::Effect(0));
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
        let root = at(vec3(0.4, 6.373_64, -12.279_23)).with_scale(vec3(0.5, 0.5, 0.5));
        let body = root.holding(at(vec3(0.0, -14.990_14, -6.232_59)).own());
        let made = Made { bodies: vec![Some(body.clone())], ..Made::new(1, thing, root.clone()) };
        devices.follow(&[made], &[], 0.1, &Obstacles::default());
        let skin = body.holding(at(vec3(0.0, -0.103, -1.175)).own());
        let follower = root.holding(at(root.inverse_point(body.place().position)).own());
        assert_eq!(devices.shown[&1].world[1..], [body, skin, follower].map(|object| matrix_of(&object)));
    }

    #[test]
    fn the_line_of_a_snake_lags_behind_its_pieces_while_it_shrinks() {
        let heavy = Node { mass: Some(1.0), ..node(Some(0), true) };
        let skin = LineLook {
            material: None,
            hurt_material: None,
            points: vec![],
            through: vec![1],
            width: 0.3,
            width_along: Curve::default(),
            corner_vertices: 0,
            cap_vertices: 0,
            layer: 0,
            order: 0,
        };
        let scene = Scene { nodes: vec![node(None, true), heavy], lines: vec![(0, skin)], ..Scene::default() };
        let thing = Thing::Made(Source::Effect(0));
        let mut devices = Devices::new(std::iter::once((thing, &scene)), 0, -20.0);
        let root = at(vec3(0.0, 0.0, 0.0));
        let made = Made { bodies: vec![Some(at(vec3(0.0, 0.0, -9.0)))], ..Made::new(1, thing, root) };
        for (lines_through, expected) in [(None, -9.0), (Some(vec![Some(glam::vec3(0.0, 0.0, -10.0))]), -10.0)] {
            devices.follow(&[Made { lines_through, ..made.clone() }], &[], 0.1, &Obstacles::default());
            assert_eq!(devices.ribbons().next().expect("a line").points, [glam::vec3(0.0, 0.0, expected)]);
            assert_eq!(devices.shown[&1].world[1].translation.z, -9.0);
        }
    }

    #[test]
    fn a_taken_weapon_is_drawn_children_first() {
        let parents = [None, Some(0), Some(1), Some(1), Some(3), Some(0)];
        assert_eq!(children_first(&parents, None), [2, 4, 3, 1, 5, 0]);
    }

    #[test]
    fn what_a_map_spawns_is_drawn_where_its_own_level_has_it() {
        let nodes = vec![node(None, true), node(Some(0), true), node(Some(1), true)];
        let scene = Scene { nodes, sources: vec![0, 1, 2], ..Scene::default() };
        let thing = Thing::Made(Source::Spawned(0));
        let mut devices =
            Devices::new(std::iter::once((thing, &scene)), 0, -20.0).with_the_places(Source::Spawned, &[vec![0, 2]]);
        let hung = |away: f32| at(vec3(0.0, 0.0, away));
        let level = LevelNow {
            places: [(0, hung(-8.0)), (1, hung(-3.0))].into(),
            before_they_moved: HashMap::new(),
            switched: [(1, false)].into(),
        };
        devices.follow(
            &[Made { level: Some(level), ..Made::new(1, thing, hung(-8.0)) }],
            &[],
            0.1,
            &Obstacles::default(),
        );
        let (kind, shown) = (&devices.kinds[&thing], &devices.shown[&1]);
        assert_eq!([0, 1, 2].map(|part| shown.world[part].translation.z), [-8.0, -8.0, -3.0]);
        assert_eq!([0, 1, 2].map(|part| kind.is_shown(part, shown)), [true, true, false]);
    }
}
