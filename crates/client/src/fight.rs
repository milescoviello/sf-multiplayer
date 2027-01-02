use std::collections::{HashMap, HashSet};

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::saw::{Saw as SawData, object_for};
use sf_characters::{Anatomy, Brawl, Event, Fighter, Limb, Mind, SetMovementAbility, Source};
use sf_game::{Controller, Game};
use sf_maps::{Node, Part};
use sf_physics::BodyId;
use sf_physics::math::{self, Transform, vec3};
use sf_physics::unity::{Local, Object};
use sf_stage::{Level, Look, Stage};

use crate::devices::{LevelNow, Lit, Made, Saw};
use crate::follow_rotation;
use crate::gestures::Gesture;
use crate::place::turned_along;
use crate::view::EYE_AT_REST;
use crate::weapons::{Model, Thing};

const ONE: math::Vec3 = vec3(1.0, 1.0, 1.0);

pub type Limbs = [Object; Limb::ALL.len()];

pub const OF_A_LEVEL: u64 = 1 << 61;

#[derive(Clone, Copy, Debug)]
pub struct Lying {
    pub model: Model,
    pub place: Affine3A,
    pub place_of_lines: Affine3A,
}

#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub slot: u8,
    pub fighter: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct SawHit {
    pub slot: u8,
    pub at: Vec3,
    pub turn: Quat,
}

pub struct Fight<'a> {
    pub stage: &'a Stage,
    pub brawl: &'a Brawl,
    pub seats: Vec<Seat>,
}

fn flat(place: math::Vec3) -> Vec2 {
    Vec2::new(place.y, place.z)
}

pub fn drawn(place: math::Vec3) -> Vec3 {
    Vec3::from_array(place.to_array())
}

fn kept(place: Vec3) -> math::Vec3 {
    math::Vec3::from_array(place.to_array())
}

pub fn placed(Transform { position, rotation: q }: Transform) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_xyzw(q.x, q.y, q.z, q.w), drawn(position))
}

fn scaled(Local { position, rotation, scale }: Local) -> Affine3A {
    placed(Transform { position, rotation }) * Affine3A::from_scale(drawn(scale))
}

pub fn local(node: &Node) -> Local {
    let [x, y, z, w] = node.rotation;
    let at = |[x, y, z]: [f32; 3]| vec3(x, y, z);
    Local { position: at(node.position), rotation: math::Quat { x, y, z, w }, scale: at(node.scale) }
}

pub fn with_all_above(nodes: &[Node], node: usize) -> impl Iterator<Item = Local> + '_ {
    all_above(nodes, node).map(|node| local(&nodes[node]))
}

fn all_above(nodes: &[Node], node: usize) -> impl Iterator<Item = usize> + '_ {
    std::iter::successors(Some(node), |node| nodes[*node].parent.map(|parent| parent as usize))
}

fn hung(above: &Object, from_the_part_up: impl Iterator<Item = Local>) -> Object {
    let steps: Vec<Local> = from_the_part_up.collect();
    steps.iter().rev().fold(above.clone(), |above, own| above.holding(*own))
}

fn saw_nodes(anatomy: &Anatomy, saw: &SawData) -> Vec<usize> {
    (saw.root..anatomy.tree.nodes.len())
        .filter(|node| {
            std::iter::successors(Some(*node), |node| anatomy.tree.nodes[*node].parent.map(|parent| parent as usize))
                .any(|above| above == saw.root)
        })
        .collect()
}

impl<'a> Fight<'a> {
    pub fn of(game: &'a Game) -> Self {
        let is_shown = |player: &&Controller| game.brawl.fighters[player.fighter].is_active;
        let players = game.controller_handler.players.iter().filter(is_shown);
        let seats = players.map(|player| Seat { slot: player.player_id as u8, fighter: player.fighter });
        Self { stage: &game.stage, brawl: &game.brawl, seats: seats.collect() }
    }

    pub fn place_of(&self, body: BodyId) -> Affine3A {
        placed(self.stage.scene.place_of_the_object(body))
    }

    fn speed_of(&self, body: BodyId) -> Option<Vec3> {
        let body = self.stage.scene.is_here(body).then(|| &self.stage.scene.bodies[body])?;
        (!body.is_kinematic).then(|| drawn(body.velocity))
    }

    pub fn fighter(&self, slot: u8) -> Option<&Fighter> {
        self.seat(slot).map(|seat| &self.brawl.fighters[seat.fighter])
    }

    fn seat(&self, slot: u8) -> Option<&Seat> {
        self.seats.iter().find(|seat| seat.slot == slot)
    }

    pub fn slot_of(&self, fighter: usize) -> Option<u8> {
        self.seats.iter().find(|seat| seat.fighter == fighter).map(|seat| seat.slot)
    }

    fn object(&self, body: BodyId, scale: math::Vec3) -> Object {
        let (scene, world) = (&self.stage.scene, Object::world());
        let own = Local { scale, ..scene.local_of_the_object(body) };
        scene.parents.get(&body).unwrap_or(&world).holding(own)
    }

    /// The lines of a fighter are laid in `Update`, and the hand goes to a weapon in a coroutine after that.
    pub fn limbs_when_the_lines_are_laid(&self, slot: u8) -> Option<Limbs> {
        let fighter = self.fighter(slot)?;
        let Anatomy { tree, nodes, .. } = &self.brawl.anatomy;
        Some(Limb::ALL.map(|limb| {
            let (body, scale) = (fighter.bodies[limb as usize], local(&tree.nodes[nodes[limb as usize]]).scale);
            let before = fighter.hand_before_the_grab.filter(|_| limb == Limb::RightHand);
            before.map_or_else(|| self.object(body, scale), |before| Object::alone(&before).with_scale(scale))
        }))
    }

    pub fn is_hurt(&self, slot: u8) -> bool {
        self.fighter(slot).is_some_and(|own| own.set_color_when_damaged.is_red)
    }

    pub fn torso(&self, slot: u8) -> Option<Vec3> {
        self.limb(slot, Limb::Torso)
    }

    pub fn head(&self, slot: u8) -> Option<Vec3> {
        self.limb(slot, Limb::Head)
    }

    fn limb(&self, slot: u8, limb: Limb) -> Option<Vec3> {
        let body = *self.fighter(slot)?.bodies.get(limb as usize)?;
        Some(self.place_of(body).translation.into())
    }

    pub fn hip(&self, slot: u8) -> Option<Vec3> {
        self.limb(slot, Limb::Hip)
    }

    pub fn neck(&self, slot: u8) -> Option<Vec2> {
        self.limb(slot, Limb::Neck).map(|neck| Vec2::new(neck.y, neck.z))
    }

    pub fn aim(&self, slot: u8) -> Option<Vec2> {
        self.fighter(slot).map(|own| flat(own.aim.forward))
    }

    pub fn held(&self, slot: u8) -> Option<(u8, Affine3A)> {
        let held = self.fighter(slot)?.held.as_ref()?;
        Some((held.weapon as u8, self.place_of(held.body())))
    }

    pub fn beam_end(&self, slot: u8) -> Option<Vec3> {
        let held = self.fighter(slot)?.held.as_ref().filter(|held| held.is_active)?;
        self.brawl.anatomy.armory[held.weapon].zone.as_ref()?.stops_at_layers?;
        let beam = self.place_of(held.body()) * scaled(held.reach?.now);
        Some(beam.transform_point3(Vec3::Z))
    }

    pub fn gesture(&self, slot: u8, event: &Event) -> Option<(u8, Gesture)> {
        let own = |gesture: Gesture| (slot, gesture);
        Some(match event {
            Event::Jumped { .. } => own(Gesture::Jumps { at: self.limb(slot, Limb::Torso)? }),
            Event::Landed(at) => own(Gesture::Lands { at: drawn(*at) }),
            Event::Stamped(at) => own(Gesture::Stamps { at: drawn(*at) }),
            Event::Swung { at, toward } => own(Gesture::Swings { at: drawn(*at), turn: turned_along(*toward) }),
            Event::Clashed { target, sparks } => {
                (self.slot_of(*target)?, Gesture::Parries { sparks: sparks.iter().map(|at| drawn(*at)).collect() })
            }
            Event::Bled { at, toward, speed, drops } => own(Gesture::Bleeds {
                at: drawn(*at),
                turn: turned_along(*toward),
                speed: *speed,
                drops: *drops as u32,
            }),
            Event::FellOut { normal, at } => own(Gesture::FallsOut { at: drawn(*at), turn: turned_along(*normal) }),
            _ => return None,
        })
    }

    pub fn made(&self) -> impl Iterator<Item = Made> {
        self.brawl.devices.values().map(|device| {
            let nodes = self.brawl.device_tree(device.source).map_or(&[][..], |tree| &tree.nodes);
            let has_body = |node: &Node| node.parts.iter().any(|part| matches!(part, Part::Body(_)));
            let place = |body: &Option<BodyId>| body.map(|body| self.stage.scene.place_of_the_object(body));
            let bodies = nodes.iter().zip(device.bodies()).filter(|(node, _)| has_body(node)).map(|(_, body)| *body);
            let object = |body: BodyId| self.object(body, ONE);
            let before = device.level.scale_before_it_shrank();
            let before =
                before.map(|scale| move |body: BodyId| object(body).with_the_root_scaled(scale).place().position);
            let root = device.bodies().first().and_then(place).unwrap_or_else(|| device.root());
            Made {
                lines_through: before.map(|before| bodies.clone().map(|body| Some(drawn(before(body?)))).collect()),
                speeds: bodies.clone().map(|body| self.speed_of(body?)).collect(),
                bodies: bodies.map(|body| body.map(object)).collect(),
                is_hurting: device.snake.as_ref().is_some_and(Mind::is_hurting),
                size: device.size(),
                hole: device.size_of_the_hole(),
                sucks_with: device.size_the_hole_sucks_with(),
                beams: device.sight_lengths().collect(),
                moved_parts: device.moved_parts(),
                switched_parts: device.switched_parts(),
                ..Made::new(device.id, Thing::Made(device.source), Object::alone(&root))
            }
        })
    }

    pub fn spawned(&self) -> impl Iterator<Item = Made> {
        let spawnables = &self.brawl.anatomy.makes.spawnables;
        self.brawl.levels.iter().filter_map(|(id, level)| {
            let own = spawnables.iter().position(|own| own.name == level.tree.name)?;
            let now = LevelNow {
                places: self.places_on(*id, Some),
                before_they_moved: self.places_before_the_late_update_on(*id, Some),
                switched: self.switched_on(*id, Some),
            };
            let made = Made::new(OF_A_LEVEL | id, Thing::Made(Source::Spawned(own)), now.places.get(&0)?.clone());
            Some(Made { level: Some(now), ..made })
        })
    }

    pub fn in_hands(&self, hits: &[SawHit]) -> impl Iterator<Item = Made> {
        self.seats.iter().filter_map(|seat| self.in_the_hand_of(*seat, hits))
    }

    fn in_the_hand_of(&self, Seat { slot, fighter }: Seat, hits: &[SawHit]) -> Option<Made> {
        const NOT_A_DEVICE: u64 = 1 << 63;
        let fighter = &self.brawl.fighters[fighter];
        let held = fighter.held.as_ref()?;
        let armament = &self.brawl.anatomy.armory[held.weapon];
        let below = |part: usize| part - armament.parts[armament.node];
        let weapon = self.object(held.body(), ONE);
        let spun = armament.spin.map(|(node, _)| (below(armament.parts[node]), weapon.holding(held.place_of(node))));
        let rotation = follow_rotation::update(&weapon, fighter.aim.rotation());
        let nodes = &self.brawl.anatomy.tree.nodes;
        let own = |part: usize| {
            let stored = local(&nodes[part]);
            let scale = held.parts.iter().find(|own| own.part == part).map_or(stored.scale, |own| own.scale);
            match armament.grip_follows_the_aim {
                _ if !armament.aimers.contains(&part) => Local { scale, ..stored },
                Some(grip) if grip == part => held.grip,
                _ => Local { rotation, scale, ..stored },
            }
        };
        let weapon_part = armament.parts.get(armament.node);
        let above =
            |part: usize| nodes[part].parent.map(|parent| parent as usize).filter(|parent| Some(parent) != weapon_part);
        let moved = armament.aimers.iter().copied().chain(held.parts.iter().map(|own| own.part));
        let aimed = moved
            .map(|part| (below(part), hung(&weapon, std::iter::successors(Some(part), |part| above(*part)).map(own))));
        let shown = |is_active: bool| {
            let parts = held.parts.iter().filter(move |own| own.is_active == is_active);
            parts.map(|own| below(own.part))
        };
        let zone = armament.zone.as_ref().zip(held.reach);
        let reached = zone.as_ref().map(|(zone, reach)| (below(zone.part), weapon.holding(reach.now)));
        let before = zone.as_ref().map(|(zone, reach)| (below(zone.part), weapon.holding(reach.before)));
        let id = NOT_A_DEVICE | u64::from(slot) << 32 | held.weapon as u64;
        Some(Made {
            saw: self.saw_of(slot, fighter, hits),
            bodies: held.bodies.iter().map(|own| Some(self.object(*own, ONE))).collect(),
            speeds: held.bodies.iter().map(|own| self.speed_of(*own)).collect(),
            on_the_root: spun.into_iter().chain(reached).chain(aimed).collect(),
            before_it_moved: before.into_iter().collect(),
            switched_on: zone
                .filter(|(_, reach)| reach.is_on)
                .map(|(zone, _)| below(zone.part))
                .into_iter()
                .chain(shown(true))
                .collect(),
            switched_off: shown(false).collect(),
            flashes: held.shots_fired,
            glows: held.is_active,
            is_hurting: fighter.set_color_when_damaged.is_red,
            ..Made::new(id, Thing::InHand(held.weapon as u8), weapon)
        })
    }

    pub fn wings(&self) -> impl Iterator<Item = Made> {
        self.seats.iter().filter_map(|seat| self.wings_of(*seat))
    }

    fn wings_of(&self, Seat { slot, fighter }: Seat) -> Option<Made> {
        const WINGS: u64 = 1 << 62;
        let SetMovementAbility { ability, wings, .. } = &self.brawl.fighters[fighter].movement_ability;
        let ability = (*ability)?;
        let (torso, head) = (self.torso(slot)?, self.head(slot)?);
        let (world, scene) = (Object::world(), &self.stage.scene);
        let character = scene.parents.get(&self.fighter(slot)?.bodies[Limb::Torso as usize]).unwrap_or(&world);
        let root = |at| character.holding_at(&Transform { position: at, rotation: math::Quat::IDENTITY }, ONE);
        let nodes = &self.brawl.anatomy.tree.nodes;
        let turned = |part: usize| {
            let own = wings.wobble_rotations.iter().find(|own| own.part == part);
            let stored = local(&nodes[part]);
            own.map_or(stored, |own| Local { rotation: own.local_rotation(), ..stored })
        };
        let above = |part: usize| nodes[part].parent.map(|parent| parent as usize).filter(|part| *part != wings.root);
        let feathers = |root: &Object| {
            let hung = |part: usize| hung(root, std::iter::successors(Some(part), |part| above(*part)).map(turned));
            wings.wobble_rotations.iter().map(|own| (own.part - wings.root, hung(own.part))).collect::<Vec<_>>()
        };
        let before = root(wings.was_at.unwrap_or_else(|| kept(torso)));
        let root = root(kept(torso));
        let mask = wings.on_the_head.map(|part| {
            (part - wings.root, root.holding(Local { position: kept(head - torso), ..local(&nodes[part]) }))
        });
        let id = WINGS | u64::from(slot) << 32 | ability as u64;
        Some(Made {
            on_the_root: feathers(&root).into_iter().chain(mask).collect(),
            before_it_moved: feathers(&before).into_iter().chain([(0, before)]).collect(),
            is_hurting: self.is_hurt(slot),
            ..Made::new(id, Thing::Wings(ability as u8), root.clone())
        })
    }

    fn saw_of(&self, slot: u8, fighter: &Fighter, hits: &[SawHit]) -> Option<Saw> {
        let held = fighter.held.as_ref()?;
        let anatomy = &self.brawl.anatomy;
        let saw = anatomy.armory[held.weapon].saw.as_ref()?;
        let state = held.saw.as_ref()?;
        let pose = |body: BodyId| self.stage.scene.bodies[body].pose();
        let root_object = Object::world().holding_at(&pose(held.body()), ONE);
        let local = |node: usize| {
            let world = object_for(anatomy, saw, state, node);
            (node, root_object.local(&world.place(), world.scale()))
        };
        Some(Saw {
            locals: saw_nodes(anatomy, saw).into_iter().map(local).collect(),
            particle: saw.particle,
            voice: saw.root,
            volume: state.volume,
            cutoff: state.cutoff,
            hits: hits.iter().filter(|hit| hit.slot == slot).map(|hit| (hit.at, hit.turn)).collect(),
        })
    }

    pub fn lit(&self) -> Vec<Lit> {
        let lit = self.brawl.scorches.iter().map(|scorch| Lit {
            device: scorch.device,
            beam: scorch.beam,
            at: drawn(scorch.at),
            turn: turned_along(scorch.toward),
        });
        lit.collect()
    }

    pub fn with_rotors(&self) -> impl Iterator<Item = Made> {
        const LIES: u64 = 1 << 58;
        self.brawl.loose.values().filter(|own| own.paper.is_none()).filter_map(|own| {
            let root = self.object(own.body, own.scale());
            let moved_parts = vec![root.holding(own.rotor()?)];
            let made = Made::new(LIES | own.body as u64, Thing::Lying(own.weapon as u8), root.clone());
            Some(Made { on_the_root: vec![(0, root)], moved_parts, ..made })
        })
    }

    pub fn lying(&self) -> impl Iterator<Item = (BodyId, Lying)> {
        let loose = self.brawl.loose.values().filter(|own| own.rotor().is_none() || own.paper.is_some());
        let loose =
            loose.map(|own| (Model::Dropped(own.weapon as u8), own.body, own.scale(), own.scale_before_it_shrank()));
        let empties = self
            .brawl
            .empties
            .iter()
            .map(|(body, own)| (Model::Held(own.weapon as u8), *body, own.scale(), own.scale_before_it_shrank()));
        loose.chain(empties).map(|(model, body, scale, before)| {
            let place = |scale| self.place_of(body) * Affine3A::from_scale(drawn(scale));
            (body, Lying { model, place: place(scale), place_of_lines: place(before.unwrap_or(scale)) })
        })
    }

    pub fn places_on(&self, level: u64, place_in_file: impl Fn(usize) -> Option<usize>) -> HashMap<usize, Object> {
        let Some(level) = self.brawl.levels.get(&level) else { return HashMap::new() };
        let object =
            |node: usize, nodes: &[Node]| Object::new(local(&nodes[node]), with_all_above(nodes, node).skip(1));
        let shown = level.nodes_that_show_each().into_iter().enumerate();
        shown.filter_map(|(node, nodes)| Some((place_in_file(node)?, object(node, nodes)))).collect()
    }

    pub fn places_before_the_late_update_on(
        &self,
        level: u64,
        place_in_file: impl Fn(usize) -> Option<usize>,
    ) -> HashMap<usize, Object> {
        let Some(level) = self.brawl.levels.get(&level) else { return HashMap::new() };
        let has_late_scripts = !level.places_before_the_late_update().is_empty();
        let object = |node: usize| {
            let shows = level.who_shows(node);
            let (nodes, moved) = (&shows.tree.nodes, shows.places_before_the_late_update());
            let before = |node: usize| moved.iter().find(|(own, _)| *own == node).map(|(_, before)| *before);
            all_above(nodes, node).any(|above| before(above).is_some()).then_some(())?;
            let mut all = all_above(nodes, node).map(|node| before(node).unwrap_or_else(|| local(&nodes[node])));
            all.next().map(|own| Object::new(own, all))
        };
        let all = 0..if has_late_scripts { level.tree.nodes.len() } else { 0 };
        all.filter_map(|node| Some((place_in_file(node)?, object(node)?))).collect()
    }

    pub fn speeds_on(
        &self,
        level: u64,
        place_in_file: impl Fn(usize) -> Option<usize>,
    ) -> HashMap<usize, Option<Vec3>> {
        let bodies = self.brawl.levels.get(&level).into_iter().flat_map(|level| level.added.bodies.iter().enumerate());
        bodies.filter_map(|(node, body)| Some((place_in_file(node)?, self.speed_of((*body)?)))).collect()
    }

    pub fn animated_on(&self, level: u64, place_in_file: impl Fn(usize) -> Option<usize>) -> HashMap<usize, Local> {
        let nodes = self.brawl.levels.get(&level).into_iter().flat_map(|level| level.tree.nodes.iter().enumerate());
        let is_animated = |node: &Node| node.parts.iter().any(|part| matches!(part, Part::CodeAnimation(_)));
        let animated = nodes.filter(|(_, own)| is_animated(own));
        animated.filter_map(|(node, own)| Some((place_in_file(node)?, local(own)))).collect()
    }

    pub fn switched_on(&self, level: u64, place_in_file: impl Fn(usize) -> Option<usize>) -> HashMap<usize, bool> {
        let shown = self.brawl.levels.get(&level).map_or_else(Vec::new, Level::nodes_that_show_each);
        let shown = shown.into_iter().enumerate();
        shown.filter_map(|(node, nodes)| Some((place_in_file(node)?, nodes[node].active))).collect()
    }

    pub fn stand_ins_on(&self, level: u64, place_in_file: impl Fn(usize) -> Option<usize>) -> HashSet<usize> {
        let Some(level) = self.brawl.levels.get(&level) else { return HashSet::new() };
        let own = level.tree.nodes.as_slice();
        let shown = level.nodes_that_show_each().into_iter().enumerate();
        shown.filter(|(_, nodes)| !std::ptr::eq(*nodes, own)).filter_map(|(node, _)| place_in_file(node)).collect()
    }

    pub fn looks_on(&self, level: u64, place_in_file: impl Fn(usize) -> Option<usize>) -> HashMap<usize, Look> {
        let looks = self.brawl.levels.get(&level).into_iter().flat_map(|level| &level.looks);
        looks.filter_map(|(node, look)| Some((place_in_file(*node)?, *look))).collect()
    }

    pub fn eye(&self, shake: f32) -> Vec3 {
        let shaken = self.brawl.camera.map_or(EYE_AT_REST, |camera| drawn(camera.place(&self.stage.scene)));
        EYE_AT_REST * (1.0 - shake) + shaken * shake
    }
}
