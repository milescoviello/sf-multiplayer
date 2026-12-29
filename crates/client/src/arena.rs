use std::collections::{BTreeMap, HashMap};

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::saw::{Saw as SawData, object_for, root_transform};
use sf_characters::{
    Anatomy, Brawl, Burst, Event, Fighter, Input, Limb, Mind, Moment, Piece, Report, Stance, Toss, Volley,
};
use sf_maps::{GameMap, Node, Part, PhysicsSettings};
use sf_physics::math::{self, Transform, vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, ShapeId, Surface};
use sf_stage::Stage;

use crate::devices::{Lit, Made, Saw as ClientSaw};
use crate::gestures::Gesture;
use crate::net::{PlayerState, Push};
use crate::network_player::LerpState;
use crate::place::facing;
use crate::shots::Fired;
use crate::spawned::Numbered;
use crate::walls::{Block, Walls};
use crate::weapons::Thing;

mod map;

const LIMBS: usize = Limb::ALL.len();

pub type Limbs = [Affine3A; LIMBS];

struct Seated {
    fighter: usize,
    lerp: LerpState,
    pressed: Input,
    before: Vec<Transform>,
    flies_from: Vec3,
}

impl Seated {
    fn new(fighter: usize) -> Self {
        Self { fighter, lerp: LerpState::default(), pressed: Input::default(), before: vec![], flies_from: Vec3::ZERO }
    }
}

pub struct Arena {
    settings: PhysicsSettings,
    pub(crate) stage: Stage,
    pub(crate) brawl: Brawl,
    pub(crate) numbered: Numbered,
    pub numbers_taken: u16,
    blocks: Vec<(usize, ShapeId)>,
    map: map::LiveMap,
    clock: f64,
    edges: Vec<ShapeId>,
    seats: BTreeMap<u8, Seated>,
    pub(crate) now: f64,
    ahead: f32,
    events: Vec<(u8, Event)>,
    saw_hits: Vec<(u8, Vec3, Vec3)>,
    is_slow: bool,
    way_to_go: f32,
}

fn flat(place: math::Vec3) -> Vec2 {
    Vec2::new(place.y, place.z)
}

fn turn_and_place(Transform { position: p, rotation: q }: Transform) -> (Quat, Vec3) {
    (Quat::from_xyzw(q.x, q.y, q.z, q.w), Vec3::new(p.x, p.y, p.z))
}

fn placed(place: Transform) -> Affine3A {
    let (turn, at) = turn_and_place(place);
    Affine3A::from_rotation_translation(turn, at)
}

fn scaled(Local { position, rotation, scale }: Local) -> Affine3A {
    placed(Transform { position, rotation }) * Affine3A::from_scale(Vec3::from_array(scale.to_array()))
}

fn saw_nodes(anatomy: &Anatomy, saw: &SawData) -> Vec<usize> {
    (saw.root..anatomy.tree.nodes.len())
        .filter(|node| {
            std::iter::successors(Some(*node), |node| anatomy.tree.nodes[*node].parent.map(|parent| parent as usize))
                .any(|above| above == saw.root)
        })
        .collect()
}

fn poses(fighter: &Fighter, stage: &Stage) -> Vec<Transform> {
    fighter.bodies.iter().map(|body| stage.scene.bodies[*body].pose()).collect()
}

impl Arena {
    pub fn new(anatomy: Anatomy, settings: PhysicsSettings) -> Self {
        let stage = Stage::new(&settings);
        let mut brawl = Brawl::new(anatomy);
        (brawl.hands_weapons_over, brawl.makes_shared_things, brawl.plays_as_guest) = (false, false, true);
        let (blocks, edges, seats) = (Vec::new(), Vec::new(), BTreeMap::new());
        Self {
            settings,
            stage,
            brawl,
            numbered: Numbered::default(),
            numbers_taken: 0,
            blocks,
            map: map::LiveMap::default(),
            clock: 0.0,
            edges,
            seats,
            now: 0.0,
            ahead: 0.0,
            events: vec![],
            saw_hits: vec![],
            is_slow: false,
            way_to_go: 0.0,
        }
    }

    pub fn enter(&mut self, walls: &Walls, edges: &Walls, map: Option<&GameMap>) {
        self.now = 0.0;
        self.ahead = 0.0;
        for own in self.seats.values_mut() {
            own.lerp = LerpState::default();
        }
        for (_, shape) in self.blocks.drain(..) {
            self.stage.scene.remove_shape(shape);
        }
        for shape in std::mem::take(&mut self.edges) {
            self.stage.scene.remove_shape(shape);
        }
        self.brawl.hazards_of_the_edges.clear();
        self.brawl.leave_the_map(&mut self.stage);
        self.map = map::LiveMap::default();
        let walls_only = walls.blocks().filter(|_| map.is_none());
        self.blocks = walls_only.map(|(solid, block)| (solid, self.build(&block))).collect();
        self.edges = edges.blocks().map(|(_, block)| self.build(&block)).collect();
        if let Some(map) = map {
            self.bring_in(map);
        }
        self.brawl.facets = walls.facets();
        self.brawl.volleys.clear();
        self.numbered.clear();
        for device in self.brawl.devices.keys().copied().collect::<Vec<_>>() {
            self.brawl.unmake(&mut self.stage, device);
        }
        self.brawl.fighters.iter_mut().for_each(Fighter::thaw);
    }

    fn build(&mut self, Block { form, place, layer, hazard }: &Block) -> ShapeId {
        let shape = self.stage.scene.add_shape(sf_physics::Shape {
            body: None,
            layer: *layer,
            place: *place,
            form: form.clone(),
            surface: Surface {
                static_friction: 0.6,
                dynamic_friction: 0.6,
                bounce: 0.0,
                friction_combine: sf_physics::Combine::Average,
                bounce_combine: sf_physics::Combine::Average,
            },
        });
        self.brawl.hazards.extend(hazard.map(|hazard| (shape, hazard)));
        self.brawl.hazards_of_the_edges.extend(hazard.map(|hazard| (shape, hazard)));
        shape
    }

    pub fn begin_at(&mut self, place_of: impl Fn(u8) -> Vec2) {
        for (slot, own) in &mut self.seats {
            let (place, fighter) = (place_of(*slot), &mut self.brawl.fighters[own.fighter]);
            let hip = fighter.bodies[Limb::Hip as usize];
            let from = self.stage.scene.bodies[hip].pose().position;
            fighter.carry_to(&mut self.stage.scene, vec3(0.0, place.x, place.y));
            fighter.revive(&self.brawl.anatomy);
            fighter.stop_acting();
            fighter.let_go(&mut self.stage);
            let flown = from - self.stage.scene.bodies[hip].pose().position;
            *own = Seated { flies_from: Vec3::from_array(flown.to_array()), ..Seated::new(own.fighter) };
        }
    }

    pub fn let_them_fly(&mut self, share: f32) {
        self.way_to_go = 1.0 - share;
    }

    pub fn let_them_fight(&mut self, is_fight_on: bool) {
        self.brawl.is_fight_on = is_fight_on;
    }

    pub fn follow(&mut self, walls: &Walls) {
        for ((_, id), (_, block)) in self.blocks.iter().zip(walls.blocks()) {
            self.stage.scene.move_shape(*id, block.place);
        }
        self.brawl.facets = walls.facets();
    }

    pub fn hear(&mut self, slot: u8, state: &PlayerState, _sent: Option<u16>) {
        let place = Vec2::from(state.position);
        let is_new = !self.seats.contains_key(&slot);
        if is_new {
            let Some(fighter) = self.brawl.join(&mut self.stage, vec3(0.0, place.x, place.y)) else { return };
            self.seats.insert(slot, Seated::new(fighter));
            self.put(slot, place);
        }
        let Some(own) = self.seats.get(&slot) else { return };
        let fighter_index = own.fighter;
        let (current, average) = {
            let fighter = &self.brawl.fighters[fighter_index];
            (fighter.middle(&self.stage.scene).to_array(), fighter.rig_average(&self.stage.scene).to_array())
        };
        let Some(own) = self.seats.get_mut(&slot) else { return };
        if is_new {
            own.lerp.last_package_position = current;
        }
        own.lerp.sync_client_state(state, average, current);
        let stance = match state.fighting {
            1 => Stance::Attacks,
            2 => Stance::Blocks,
            _ => Stance::Idle,
        };
        let stick_up = f32::from(state.stick_up) / 100.0;
        self.brawl.fighters[fighter_index].hear(Report {
            aim: state.aim,
            stick_up,
            movement: state.movement,
            stance,
            weapon: state.weapon.checked_sub(1),
        });
    }

    fn put(&mut self, slot: u8, place: Vec2) {
        let Some(own) = self.seats.get(&slot) else { return };
        let fighter = &mut self.brawl.fighters[own.fighter];
        let away = place - flat(fighter.middle(&self.stage.scene));
        fighter.shift(&mut self.stage.scene, vec3(0.0, away.x, away.y));
    }

    pub fn play(&mut self, slot: u8, at: Vec2) {
        self.leave(slot);
        let Some(fighter) = self.brawl.join(&mut self.stage, vec3(0.0, at.x, at.y)) else { return };
        self.brawl.fighters[fighter].asks_before_throwing = true;
        self.seats.insert(slot, Seated::new(fighter));
    }

    pub fn press(&mut self, slot: u8, input: Input) {
        if let Some(own) = self.seats.get_mut(&slot) {
            own.pressed = input;
        }
    }

    pub fn saw_hit(&mut self, slot: u8, at: Vec3, normal: Vec3) {
        self.saw_hits.push((slot, at, normal));
    }

    pub fn tell(&mut self, slot: u8) -> Option<PlayerState> {
        let fighter = &mut self.brawl.fighters[self.seats.get(&slot)?.fighter];
        let (place, report) = fighter.tell(&self.stage.scene);
        let fighting = match report.stance {
            Stance::Idle => 0,
            Stance::Attacks => 1,
            Stance::Blocks => 2,
        };
        Some(PlayerState {
            position: flat(place).to_array(),
            aim: report.aim,
            stick_up: (report.stick_up * 100.0) as i8,
            movement: report.movement,
            fighting,
            weapon: report.weapon.map_or(0, |weapon| weapon + 1),
        })
    }

    pub fn push(&mut self, slot: u8, push: &Push) {
        let Some(own) = self.seats.get_mut(&slot) else { return };
        let force = vec3(0.0, push.force.x, push.force.y);
        self.brawl.fighters[own.fighter].push(&mut self.stage.scene, push.limb, force, push.kind);
        own.lerp.dont_sync_for_frames = 1;
    }

    pub fn fire(&mut self, slot: u8, weapon: u8, fired: Fired) {
        let Some(own) = self.seats.get(&slot) else { return };
        let (from, toward) = (vec3(0.0, fired.from.x, fired.from.y), vec3(0.0, fired.toward.x, fired.toward.y));
        self.brawl.fighters[own.fighter].recoil(&self.brawl.anatomy, &mut self.stage.scene, toward);
        let made = self.brawl.fire(&mut self.stage, own.fighter, usize::from(weapon), from, toward);
        if let Some((snake, device)) = fired.snake.zip(made) {
            self.numbered.note(snake, device);
            self.numbers_taken = self.numbers_taken.max(snake);
        }
    }

    pub fn volleys(&self) -> &[Volley] {
        &self.brawl.volleys
    }

    pub fn take_bursts(&mut self) -> Vec<Burst> {
        std::mem::take(&mut self.brawl.bursts)
    }

    pub fn in_hands(&mut self) -> Vec<Made> {
        const NOT_A_DEVICE: u64 = 1 << 63;
        let hits = std::mem::take(&mut self.saw_hits);
        let shown = self.seats.iter().filter_map(|(slot, own)| {
            let fighter = &self.brawl.fighters[own.fighter];
            let held = fighter.held.as_ref()?;
            let armament = &self.brawl.anatomy.armory[held.weapon];
            let below = |part: usize| part - armament.parts[armament.node];
            let spun = armament.spin.map(|(node, _)| (below(armament.parts[node]), scaled(held.place_of(node))));
            let zone = armament.zone.as_ref().zip(held.reach);
            let reached = zone.as_ref().map(|(zone, reach)| (below(zone.part), scaled(reach.now)));
            let body = |body: &BodyId| placed(self.stage.scene.bodies[*body].pose());
            let saw = armament.saw.as_ref().and_then(|saw| {
                let state = held.saw.as_ref()?;
                let root = root_transform(saw, self.stage.scene.bodies[fighter.bodies[saw.follow]].pose());
                let body_place = self.stage.scene.bodies[held.body()].pose();
                let root_object = Object::world().holding_at(&body_place, vec3(1.0, 1.0, 1.0));
                let mut locals = HashMap::new();
                for node in saw_nodes(&self.brawl.anatomy, saw) {
                    let world = object_for(&self.brawl.anatomy, saw, state, root, node);
                    locals.insert(node, scaled(root_object.local(&world.place(), world.scale())));
                }
                let hits =
                    hits.iter().filter(|(other, _, _)| other == slot).map(|(_, at, normal)| (*at, *normal)).collect();
                Some(ClientSaw {
                    locals,
                    particle: saw.particle,
                    voice: saw.root,
                    volume: state.volume,
                    cutoff: state.cutoff,
                    hits,
                })
            });
            Some(Made {
                id: NOT_A_DEVICE | u64::from(*slot) << 32 | held.weapon as u64,
                saw,
                thing: Thing::InHand(held.weapon as u8),
                root: body(&held.body()),
                bodies: held.bodies.iter().map(|own| Some(body(own))).collect(),
                is_hurting: false,
                size: 1.0,
                hole: None,
                beams: vec![],
                on_the_root: spun.into_iter().chain(reached).collect(),
                switched_on: zone
                    .filter(|(_, reach)| reach.is_on)
                    .map(|(zone, _)| below(zone.part))
                    .into_iter()
                    .collect(),
                flashes: held.shots_fired,
                glows: held.is_active,
            })
        });
        shown.collect()
    }

    pub fn beam_end(&self, slot: u8) -> Option<Vec3> {
        let held = self.fighter(slot)?.held.as_ref().filter(|held| held.is_active)?;
        self.brawl.anatomy.armory[held.weapon].zone.as_ref()?.stops_at_layers?;
        let beam = placed(self.stage.scene.bodies[held.body()].pose()) * scaled(held.reach?.now);
        Some(beam.transform_point3(Vec3::Z))
    }

    pub fn made(&self) -> Vec<Made> {
        let made = self.brawl.devices.values().map(|device| {
            let nodes = self.brawl.device_tree(device.source).map_or(&[][..], |tree| &tree.nodes);
            let has_body = |node: &Node| node.parts.iter().any(|part| matches!(part, Part::Body(_)));
            let bodies = nodes.iter().zip(device.bodies()).filter(|(node, _)| has_body(node));
            Made {
                id: device.id,
                saw: None,
                thing: Thing::Made(device.source),
                root: placed(device.root()),
                bodies: bodies.map(|(_, body)| Some(placed(self.stage.scene.bodies[(*body)?].pose()))).collect(),
                is_hurting: device.snake.as_ref().is_some_and(Mind::is_hurting),
                size: device.size(),
                hole: device.hole.as_ref().map(|hole| hole.size),
                beams: device.sight_lengths().collect(),
                on_the_root: vec![],
                switched_on: vec![],
                flashes: 0,
                glows: false,
            }
        });
        made.collect()
    }

    pub fn shake(&mut self, toward: Vec2) {
        self.brawl.shakes.push(vec3(0.0, toward.x, toward.y));
    }

    pub fn shake_a_little(&mut self) {
        const STRENGTH: f32 = 0.01;
        let toward = Vec2::from_angle(fastrand::f32() * std::f32::consts::TAU) * fastrand::f32().sqrt();
        self.shake(toward * STRENGTH);
    }

    pub fn torso(&self, slot: u8) -> Option<Vec3> {
        Some(self.limbs(slot)?[Limb::Torso as usize].translation.into())
    }

    pub fn head(&self, slot: u8) -> Option<Vec3> {
        Some(self.limbs(slot)?[Limb::Head as usize].translation.into())
    }

    pub fn shake_from(&mut self, slot: u8) {
        const STRENGTH: f32 = 15.0 * 0.02;
        let toward = self.fighter(slot).map(|own| own.aim.forward * STRENGTH);
        self.brawl.shakes.extend(toward);
    }

    fn limb(&self, slot: u8, limb: Limb) -> Option<Vec3> {
        let body = *self.fighter(slot)?.bodies.get(limb as usize)?;
        Some(Vec3::from_array(self.stage.scene.bodies[body].pose().position.to_array()))
    }

    pub fn hip(&self, slot: u8) -> Option<Vec3> {
        self.limb(slot, Limb::Hip)
    }

    pub fn aim(&self, slot: u8) -> Option<Vec2> {
        self.fighter(slot).map(|own| flat(own.aim.forward))
    }

    pub fn gesture(&self, slot: u8, event: &Event) -> Option<(u8, Gesture)> {
        let place = |at: &math::Vec3| Vec3::from_array(at.to_array());
        let own = |gesture: Gesture| (slot, gesture);
        Some(match event {
            Event::Jumped { .. } => own(Gesture::Jumps { at: self.limb(slot, Limb::Torso)? }),
            Event::Landed(at) => own(Gesture::Lands { at: place(at) }),
            Event::Stamped(at) => own(Gesture::Stamps { at: place(at) }),
            Event::Swung(piece) => {
                let at = match piece {
                    Piece::Limb(Limb::Torso) => return None,
                    Piece::Limb(limb) => self.limb(slot, *limb)?,
                    Piece::Weapon => self.held(slot)?.1.translation.into(),
                };
                own(Gesture::Swings { at, toward: self.aim(slot)? })
            }
            Event::Clashed { target, at, .. } => (self.slot_of(*target)?, Gesture::Parries { at: place(at) }),
            Event::Hit { target, damage, spatter: Some((at, toward)), .. } => {
                (self.slot_of(*target)?, Gesture::Bleeds { at: place(at), toward: flat(*toward), damage: *damage })
            }
            Event::FellOut { normal, at } => own(Gesture::FallsOut { at: place(at), turn: facing(flat(*normal)) }),
            _ => return None,
        })
    }

    pub fn take_lit(&mut self) -> Vec<Lit> {
        let scorches = std::mem::take(&mut self.brawl.scorches).into_iter();
        let lit = scorches.map(|scorch| Lit {
            device: scorch.device,
            beam: scorch.beam,
            at: Vec3::from_array(scorch.at.to_array()),
            toward: flat(scorch.toward),
        });
        lit.collect()
    }

    pub fn lay(&mut self, weapon: u8, at: Vec2, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let turn = math::Quat { x: rotation.x, y: rotation.y, z: rotation.z, w: rotation.w };
        self.brawl.lay(&mut self.stage, usize::from(weapon), vec3(0.0, at.x, at.y), turn, toss)
    }

    pub fn lay_empty(&mut self, weapon: u8, at: Vec2, degrees: Vec2) -> Option<BodyId> {
        self.brawl.lay_empty(&mut self.stage, usize::from(weapon), vec3(0.0, at.x, at.y), degrees.to_array())
    }

    pub fn place_of(&self, body: BodyId) -> Option<Affine3A> {
        let lies = self.brawl.loose.contains_key(&body) || self.brawl.empties.contains_key(&body);
        let (turn, place) = turn_and_place(lies.then(|| self.stage.scene.bodies[body].pose())?);
        Some(Affine3A::from_rotation_translation(turn, place))
    }

    pub fn carry(&mut self, body: BodyId, at: Vec2, turn: Quat) {
        if self.brawl.loose.contains_key(&body) {
            let rotation = math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w };
            self.stage.scene.place(body, &Transform { position: vec3(0.0, at.x, at.y), rotation });
            let body = &mut self.stage.scene.bodies[body];
            (body.velocity, body.spin) = (math::Vec3::ZERO, math::Vec3::ZERO);
        }
    }

    pub fn take_away(&mut self, body: BodyId) {
        self.brawl.take_away(&mut self.stage, body);
    }

    pub fn arm(&mut self, slot: u8, weapon: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].take(usize::from(weapon));
        }
    }

    pub fn throw(&mut self, slot: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].throw_as_told(&mut self.stage);
        }
    }

    pub fn fighter_of(&self, slot: u8) -> Option<usize> {
        self.seats.get(&slot).map(|own| own.fighter)
    }

    pub fn held(&self, slot: u8) -> Option<(u8, Affine3A)> {
        let held = self.fighter(slot)?.held.as_ref()?;
        let (turn, place) = turn_and_place(self.stage.scene.bodies[held.body()].pose());
        Some((held.weapon as u8, Affine3A::from_rotation_translation(turn, place)))
    }

    pub fn hurt(&mut self, slot: u8, damage: f32) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].hurt_from_afar(damage);
        }
    }

    pub fn start_dead(&mut self, slot: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].start_dead();
        }
    }

    pub fn fighter(&self, slot: u8) -> Option<&Fighter> {
        self.seats.get(&slot).map(|own| &self.brawl.fighters[own.fighter])
    }

    pub fn slot_of(&self, fighter: usize) -> Option<u8> {
        self.seats.iter().find(|(_, own)| own.fighter == fighter).map(|(slot, _)| *slot)
    }

    pub fn take_events(&mut self) -> Vec<(u8, Event)> {
        std::mem::take(&mut self.events)
    }

    pub fn kill(&mut self, slot: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].kill();
        }
    }

    pub fn leave(&mut self, slot: u8) {
        if let Some(own) = self.seats.remove(&slot) {
            self.brawl.leave(&mut self.stage, own.fighter);
        }
    }

    pub fn step(&mut self, real_seconds: f32, pace: f32) {
        let (seconds, step) = (real_seconds * pace, self.settings.step_seconds);
        self.ahead += seconds;
        self.clock += f64::from(seconds);
        self.brawl.time_scale = pace;
        while self.ahead >= step {
            self.ahead -= step;
            self.now += f64::from(step);
            self.correct();
            for own in self.seats.values_mut() {
                own.before = poses(&self.brawl.fighters[own.fighter], &self.stage);
            }
            self.brawl.step(&mut self.stage);
        }
        for own in self.seats.values() {
            self.brawl.fighters[own.fighter].input = own.pressed;
        }
        self.guide_the_map(seconds);
        self.brawl.every_frame(&mut self.stage, Moment { seconds, real_seconds });
        self.follow_the_courses(seconds);
        for (slot, own) in &self.seats {
            self.events.extend(self.brawl.fighters[own.fighter].events.drain(..).map(|event| (*slot, event)));
        }
        self.is_slow = pace < 1.0;
    }

    fn correct(&mut self) {
        let now = self.now as f32;
        let step = self.settings.step_seconds;
        for own in self.seats.values_mut() {
            if !own.lerp.is_lerping {
                continue;
            }
            let fighter = &mut self.brawl.fighters[own.fighter];
            let current = fighter.middle(&self.stage.scene);
            let next = own.lerp.lerp_local_dummy(current.to_array(), now, step);
            let by = math::Vec3::from_array(next) - current;
            if by != math::Vec3::ZERO {
                fighter.shift(&mut self.stage.scene, by);
            }
        }
    }

    pub fn limbs(&self, slot: u8) -> Option<Limbs> {
        let own = self.seats.get(&slot)?;
        let now = poses(&self.brawl.fighters[own.fighter], &self.stage);
        let away = own.flies_from * self.way_to_go;
        let share = if self.is_slow { self.ahead / self.settings.step_seconds } else { 1.0 };
        Some(Limb::ALL.map(|limb| {
            let (turn, place) = turn_and_place(now[limb as usize]);
            let (from_turn, from) = own.before.get(limb as usize).copied().map_or((turn, place), turn_and_place);
            Affine3A::from_rotation_translation(from_turn.slerp(turn, share), from.lerp(place, share) + away)
        }))
    }

    pub fn neck(&self, slot: u8) -> Option<Vec2> {
        let neck = self.fighter(slot)?.bodies[Limb::Neck as usize];
        Some(flat(self.stage.scene.bodies[neck].pose().position))
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use sf_characters::puppet::puppet;
    use sf_maps::PhysicsSettings;

    #[test]
    fn entering_a_map_resets_remote_clocks() {
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        arena.now = 10.0;
        arena.ahead = 0.5;
        arena.seats.insert(0, Seated::new(0));
        let state = PlayerState::default();
        arena.seats.get_mut(&0).expect("seat").lerp.sync_client_state(&state, [0.0; 3], [0.0; 3]);
        assert!(arena.seats[&0].lerp.is_lerping);
        arena.enter(&Walls::default(), &Walls::default(), None);
        assert_eq!(arena.now, 0.0);
        assert_eq!(arena.ahead, 0.0);
        assert_eq!(arena.seats[&0].lerp, LerpState::default());
    }

    #[test]
    fn remote_lerp_moves_the_fighter_in_fixed_steps() {
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        let fighter = arena.brawl.join(&mut arena.stage, vec3(0.0, 0.0, 0.0)).expect("a fighter");
        arena.seats.insert(0, Seated::new(fighter));
        let current = arena.brawl.fighters[fighter].middle(&arena.stage.scene).to_array();
        {
            let own = arena.seats.get_mut(&0).expect("seat");
            own.lerp.is_lerping = true;
            own.lerp.end_pos = [current[0] + 1.0, current[1], current[2]];
            own.lerp.time_taken_during_lerp = 1.0;
        }
        let before = arena.brawl.fighters[fighter].middle(&arena.stage.scene);
        arena.correct();
        let after = arena.brawl.fighters[fighter].middle(&arena.stage.scene);
        assert!(after.x > before.x);
    }
}
