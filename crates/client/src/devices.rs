use std::collections::{BTreeMap, HashMap};

use fastrand::Rng;
use glam::{Affine3A, Vec2, Vec3};
use sf_characters::Source;
use sf_maps::draw::{LineLook, Node, Pictures, Scene, Shot, Spray};
use sf_maps::evaluate;

use crate::figure::Outline;
use crate::particles::Emitter;
use crate::place::facing;
use crate::sight::{Seen, Sight};
use crate::weapons::Model;

#[derive(Clone, Debug)]
pub struct Made {
    pub id: u64,
    pub source: Source,
    pub root: Affine3A,
    pub bodies: Vec<Option<Affine3A>>,
    pub is_hurting: bool,
    pub size: f32,
    pub hole: Option<f32>,
    pub beams: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub device: u64,
    pub beam: usize,
    pub at: Vec3,
    pub toward: Vec2,
}

struct Kind {
    sight: Sight,
    bodies: Vec<usize>,
    drawn: Vec<usize>,
    lines: Vec<(usize, LineLook)>,
    follows: Vec<(usize, usize)>,
    sprays: Vec<Vec<Spray>>,
    active: Vec<bool>,
    enabled_after: Vec<(usize, f32)>,
    beams: Vec<usize>,
    beam_ends: Vec<(usize, usize)>,
    hole: Option<usize>,
}

struct Shown {
    source: Source,
    world: Vec<Affine3A>,
    seen: Seen,
    is_hurting: bool,
    age: f32,
}

pub struct Devices {
    kinds: HashMap<Source, Kind>,
    gravity: f32,
    shown: BTreeMap<u64, Shown>,
    random: Rng,
}

pub fn sources<'a>(shots: &'a [Option<Shot>], pictures: &'a Pictures) -> impl Iterator<Item = (Source, &'a Scene)> {
    let shots = shots.iter().enumerate().filter_map(|(weapon, shot)| Some((weapon, shot.as_ref()?)));
    let shots = shots.filter(|(_, shot)| shot.flights.is_empty());
    let shots = shots.map(|(weapon, shot)| (Source::Shot(weapon), &shot.scene));
    let effects = pictures.effects.iter().enumerate().filter(|(_, effect)| effect.flights.is_empty());
    let effects = effects.map(|(effect, shot)| (Source::Effect(effect), &shot.scene));
    let spawned = pictures.spawnables.iter().enumerate().map(|(object, scene)| (Source::Spawned(object), scene));
    shots.chain(effects).chain(spawned)
}

fn is_drawn(scene: &Scene, node: usize) -> bool {
    scene.drawables.iter().any(|drawable| drawable.node == node && drawable.enabled)
}

pub fn models(source: Source, scene: &Scene) -> impl Iterator<Item = (Model, Scene)> {
    let drawn = (0..scene.nodes.len()).filter(|node| is_drawn(scene, *node));
    drawn.map(move |node| {
        let mut own = scene.copy_of(node);
        own.drawables.retain(|drawable| drawable.node == 0);
        own.nodes.truncate(1);
        own.nodes[0] = Node { scale: [1.0; 3], ..own.nodes[0].clone() };
        (Model::Made { source, node: node as u16 }, own)
    })
}

impl Kind {
    fn new(scene: &Scene, first_spark: usize) -> Self {
        let sight = Sight::new(scene, first_spark);
        let nodes = || 0..scene.nodes.len();
        let runs = |node: &usize, script: &str| scene.nodes[*node].scripts.iter().any(|name| &**name == script);
        Self {
            bodies: nodes().filter(|node| scene.nodes[*node].mass.is_some()).collect(),
            drawn: nodes().filter(|node| is_drawn(scene, *node)).collect(),
            lines: scene.lines.clone(),
            active: scene.nodes.iter().map(|node| node.active).collect(),
            enabled_after: scene.enabled_after.clone(),
            beams: nodes().filter(|node| runs(node, "SetScaleByRayCast")).collect(),
            beam_ends: scene.beam_ends.clone(),
            hole: nodes().find(|node| runs(node, "BlackHole")),
            follows: scene.follows.clone(),
            sprays: scene.sprays.clone(),
            sight,
        }
    }

    fn is_shown(&self, node: usize, age: f32) -> bool {
        let is_on = |node: &usize| {
            self.active[*node] || self.enabled_after.iter().any(|(own, after)| own == node && age >= *after)
        };
        std::iter::successors(Some(node), |node| self.sight.parents[*node]).all(|node| is_on(&node))
    }

    fn stretched(&self, node: usize, made: &Made) -> Vec3 {
        let beam = self.beams.iter().position(|beam| *beam == node).and_then(|beam| made.beams.get(beam));
        match (beam, made.hole.filter(|_| self.hole == Some(node))) {
            (Some(length), _) => Vec3::new(1.0, 1.0, *length),
            (None, Some(size)) => Vec3::splat(size),
            (None, None) if node == 0 => Vec3::splat(made.size),
            _ => Vec3::ONE,
        }
    }

    fn world(&self, made: &Made) -> Vec<Affine3A> {
        let mut world = self.sight.placed.changed(|node, placed| {
            let body = self.bodies.iter().position(|body| *body == node);
            let moved = body.and_then(|body| made.bodies.get(body).copied().flatten());
            let placed = match moved.or((node == 0).then_some(made.root)) {
                Some(place) => place * Affine3A::from_scale(placed.to_scale_rotation_translation().0),
                None => placed,
            };
            placed * Affine3A::from_scale(self.stretched(node, made))
        });
        for (node, target) in &self.follows {
            world[*node].translation = world[*target].translation;
        }
        for (beam, end) in &self.beam_ends {
            world[*end].translation = world[*beam].transform_point3(Vec3::Z).into();
        }
        world
    }
}

impl Devices {
    pub fn new(shots: &[Option<Shot>], pictures: &Pictures, first_spark: usize, gravity: f32) -> Self {
        let mut sparks = first_spark;
        let kinds = sources(shots, pictures).map(|(source, scene)| {
            let kind = Kind::new(scene, sparks);
            sparks += scene.particles.len();
            (source, kind)
        });
        Self { kinds: kinds.collect(), gravity, shown: BTreeMap::new(), random: Rng::new() }
    }

    pub fn follow(&mut self, made: &[Made], lit: &[Lit], seconds: f32) {
        self.shown.retain(|id, _| made.iter().any(|made| made.id == *id));
        for made in made {
            let Some(kind) = self.kinds.get(&made.source) else { continue };
            let world = kind.world(made);
            let shown = self.shown.entry(made.id).or_insert_with(|| Shown {
                source: made.source,
                seen: kind.sight.begin(&world, self.gravity, &mut self.random),
                world: vec![],
                is_hurting: false,
                age: 0.0,
            });
            shown.age += seconds;
            shown.seen.step(&kind.sight, &world, seconds);
            (shown.world, shown.is_hurting) = (world, made.is_hurting);
            for lit in lit.iter().filter(|lit| lit.device == made.id) {
                let place = Affine3A::from_rotation_translation(facing(lit.toward), lit.at);
                for spray in kind.sprays.get(lit.beam).into_iter().flatten() {
                    shown.seen.spray(&kind.sight, spray.node, place, spray.particles);
                }
            }
        }
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Shown)> {
        self.shown.values().filter_map(|shown| Some((self.kinds.get(&shown.source)?, shown)))
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(kind, shown)| {
            let drawn = kind.drawn.iter().filter(|node| kind.is_shown(**node, shown.age));
            drawn.map(|node| (Model::Made { source: shown.source, node: *node as u16 }, shown.world[*node]))
        })
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.each().flat_map(|(kind, shown)| kind.sight.emitters(&shown.seen, |node| kind.is_shown(node, shown.age)))
    }

    pub fn ribbons(&self) -> impl Iterator<Item = (usize, Outline)> {
        self.each().flat_map(|(kind, shown)| {
            let lines = kind.lines.iter().filter(|(node, _)| kind.is_shown(*node, shown.age));
            let lines = lines.filter_map(|(_, look)| {
                let hurt = look.hurt_material.filter(|_| shown.is_hurting);
                let at = |node: &usize| shown.world[*node].translation;
                let points: Vec<Vec2> = look.through.iter().map(|node| Vec2::new(at(node).z, at(node).y)).collect();
                let mut outline = Outline::default();
                outline.line(&points, true, |way| look.width * evaluate(&look.width_along, way) / 2.0);
                Some((hurt.or(look.material)?, outline))
            });
            kind.sight.ribbons(&shown.seen, |_| true).chain(lines)
        })
    }
}
