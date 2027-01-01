use sf_maps::{Curve, Node, Part, PhysicsSettings, Tree};
use sf_physics::BodyId;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::direction;
use sf_physics::unity::{from_euler_degrees, stored_rotation};
use sf_stage::{Happening, Level, Luck, Stage};

use crate::answers::{Answers, compare, list, yes};
use crate::body_part::BodyPart;
use crate::dice::Dice;
use crate::fighter::{Brawl, Event};
use crate::fighters_hurt_each_other::{LIMBS, Round, begin, bits, tell_what_happened, words};
use crate::fighting::Fighting;
use crate::loose::{Loose, Toss};
use crate::puppet::{GUN, SWORD, ground, heavy_piece, puppet};
use crate::weapon_pick_up::WeaponPickUp;
use crate::{AI, Hit, Limb, MAP, MovementAbility, Outcome, Struck, ThrownWeapon};

const HOLLOW: u8 = 20;

pub(crate) fn rush(dice: &mut Dice) -> f32 {
    (dice.roll(90) as f32 - 45.0) / 3.0
}

pub(crate) fn bring_the_fighters(dice: &mut Dice) -> (Stage, Brawl, Round) {
    let (mut stage, mut brawl, round) = begin(dice);
    for own in &mut brawl.fighters {
        let part = &mut own.body_parts[Limb::Torso as usize];
        part.multiplier = (1 + dice.roll(8)) as f32 / 3.0;
        part.start(&own.health_handler);
        part.on_enable();
        for body in LIMBS.map(|limb| own.body(limb)) {
            let body = &mut stage.scene.bodies[body];
            (body.mass, body.inverse_mass) = (1.0, 1.0);
        }
    }
    (stage, brawl, round)
}

fn change_the_drop(brawl: &mut Brawl, weapon: usize, change: impl Fn(&mut Part)) {
    let mut armory = brawl.anatomy.armory.to_vec();
    let tree: &mut Tree = armory[weapon].drop.as_mut().expect("a weapon to lay down");
    tree.nodes.iter_mut().flat_map(|node| &mut node.parts).for_each(|part| {
        if let Part::Collider(collider) = part {
            collider.enabled = false;
        }
        change(part);
    });
    brawl.anatomy.armory = armory.into();
}

fn lay(brawl: &mut Brawl, stage: &mut Stage, weapon: usize, at: Vec3) -> BodyId {
    let body = brawl.lay(stage, weapon, at, Quat::IDENTITY, Toss::Falls).expect("a weapon");
    stage.stop_constant_forces(body);
    let own = &mut stage.scene.bodies[body];
    (own.mass, own.inverse_mass, own.push, own.kick) = (1.0, 1.0, Vec3::ZERO, Vec3::ZERO);
    body
}

pub(crate) fn thrust(stage: &Stage, body: BodyId) -> String {
    let body = &stage.scene.bodies[body];
    [body.push, body.kick].map(|push| words(push * body.mass + Vec3::ZERO)).join(" ")
}

pub(crate) fn tell_of_the_blow(brawl: &Brawl, stage: &Stage, index: usize, told: &mut Answers) {
    let own = &brawl.fighters[index];
    let damager = own.controller.damager.map_or(-1, |damager| damager as i32);
    let gun_hp = bits(own.body_parts[LIMBS[1] as usize].current_gun_hp);
    let health = bits(own.health_handler.health);
    told.say(format_args!("{health} {} {damager} {gun_hp}", yes(own.info.is_dead)));
    told.say(LIMBS.map(|limb| thrust(stage, own.body(limb))).join(" "));
}

struct Lying {
    stage: Stage,
    brawl: Brawl,
    round: Round,
    body: BodyId,
    seconds: f32,
}

impl Lying {
    fn begin(dice: &mut Dice, told: &mut Answers) -> Self {
        let (mut stage, mut brawl, round) = bring_the_fighters(dice);
        for (along, layer) in [(0.0, 0), (40.0, HOLLOW)] {
            let mut below = ground([0.0, -0.5, along], [4.0, 1.0, 4.0]);
            below.nodes[0].layer = layer;
            stage.load(&below, None);
        }
        let at = vec3(0.0, (1 + dice.roll(7)) as f32 / 8.0, 0.0);
        let force = dice.of(&[0.0, 5.0, 33.3]);
        let is_unending = dice.one_in(3);
        let flies_up_after = dice.of(&[7.0, f32::MAX]);
        dice.roll(2);
        change_the_drop(&mut brawl, SWORD, |part| {
            if let Part::WeaponPickup { up_force, unending, fly_up_after, .. } = part {
                (*up_force, *unending, *fly_up_after) = (force, is_unending, flies_up_after);
            }
        });
        let body = lay(&mut brawl, &mut stage, SWORD, at);
        let is_ground_weapon = brawl.loose[&body].own().parts.iter().any(Part::is_ground_weapon);
        if is_ground_weapon && round.is_online {
            told.say(format_args!("lies at {} {}", bits(at.y), bits(at.z)));
        }
        told.say(yes(brawl.loose[&body].is_removed_after_a_while()));
        Self { stage, brawl, round, body, seconds: 0.0 }
    }

    fn own(&mut self) -> &mut WeaponPickUp {
        &mut self.brawl.loose.get_mut(&self.body).expect("the weapon").pick_up
    }

    fn pass_above(&mut self, dice: &mut Dice) {
        self.seconds = (1 + dice.roll(8)) as f32 / 60.0;
        self.brawl.clock = f64::from(self.brawl.clock as f32 + self.seconds);
        let is_hollow = dice.one_in(4);
        let above = if dice.one_in(4) { 10.0 } else { 0.0 };
        let y = (1 + dice.roll(7)) as f32 / 8.0 + above;
        let position = vec3(0.0, y, if is_hollow { 40.0 } else { 0.0 });
        self.stage.scene.place(self.body, &Transform { position, rotation: Quat::IDENTITY });
        self.stage.scene.bodies[self.body].velocity = vec3(0.0, rush(dice), rush(dice));
        let loose = self.brawl.loose.get_mut(&self.body).expect("the weapon");
        WeaponPickUp::update(loose, &mut self.stage, self.seconds);
    }

    fn strike(&mut self, dice: &mut Dice, told: &mut Answers) {
        let struck = dice.roll(2) as usize;
        let limb = LIMBS.get(dice.roll(4) as usize).copied();
        let away = -vec3(0.0, rush(dice), rush(dice));
        let other = limb.map(|limb| self.brawl.fighters[struck].body(limb));
        WeaponPickUp::on_collision_enter(&mut self.brawl, &mut self.stage, self.body, other, away);
        for index in [struck, 1 - struck] {
            tell_what_happened(&mut self.brawl, index, &mut self.round, told);
        }
        for toward in std::mem::take(&mut self.brawl.shakes) {
            told.say(format_args!("shakes {}", words(toward)));
        }
        for index in 0..2 {
            tell_of_the_blow(&self.brawl, &self.stage, index, told);
        }
    }

    fn tell(&mut self, told: &mut Answers) {
        let thrust = thrust(&self.stage, self.body);
        let loose = &self.brawl.loose[&self.body];
        let bar = loose.nodes().last().expect("the bar");
        let is_on = bar.parts.iter().any(|part| matches!(part, Part::Collider(own) if own.enabled));
        let own = &loose.pick_up;
        told.say(list(own.numbers().map(bits)));
        told.say(format_args!("{} {} {} {thrust}", list(own.flags().map(yes)), bar.layer, yes(is_on)));
    }
}

#[test]
fn a_weapon_hovers_strikes_and_stays_locked_as_in_the_game() {
    compare("WeaponPickUp", |dice, told| {
        let mut own = Lying::begin(dice, told);
        for _ in 0..40 {
            let what = dice.roll(14);
            told.say(what);
            match what {
                0..=6 => own.pass_above(dice),
                7..=11 => own.strike(dice, told),
                12 => {
                    let (by, seconds) = (dice.roll(2) as usize, own.seconds);
                    own.own().throw(by, seconds);
                }
                _ if dice.chance() => (own.own().was_dropped, own.own().since_drop_counter) = (true, 0.3),
                _ => {
                    let now = own.brawl.clock as f32;
                    own.own().delay_by(now, 0.5);
                }
            }
            own.tell(told);
        }
    });
}

fn take(dice: &mut Dice, told: &mut Answers) {
    let (mut stage, mut brawl, _) = bring_the_fighters(dice);
    let index = dice.roll(2) as usize;
    let weapon = [GUN, SWORD][dice.roll(2) as usize];
    let is_unending = dice.one_in(4);
    let ability = dice.of(&[None, None, Some(0)]);
    change_the_drop(&mut brawl, weapon, |part| {
        if let Part::WeaponPickup { unending, send_the_movement_ability, .. } = part {
            (*unending, *send_the_movement_ability) = (is_unending, ability);
        }
    });
    let body = lay(&mut brawl, &mut stage, weapon, vec3(0.0, 1.0, 0.0));
    let own = &mut brawl.loose.get_mut(&body).expect("the weapon").pick_up;
    own.counter = dice.of(&[0.3, 0.4, 0.4, 0.4]);
    own.cant_be_pickled_up_for = dice.of(&[0.0, -0.1, -0.1, -0.1]);
    let number = dice.roll(9) * 100;
    if dice.chance() {
        own.delay_by(brawl.clock as f32, dice.of(&[-0.5, 0.5]));
    }
    brawl.picks_up_with_full_hands = dice.roll(2) == 1;
    let fighter = &mut brawl.fighters[index];
    fighter.info.is_dead = dice.one_in(8);
    fighter.controller.can_fly = dice.one_in(8);
    fighter.movement_ability.abilities =
        vec![MovementAbility { can_fly: false, fly_speed: 1.0, max_hp: 100.0, show_hp_bar: true }];
    if dice.chance() {
        Fighting::pick_up_weapon(fighter, &brawl.anatomy, &mut stage, SWORD, 0.02);
        fighter.events.clear();
    }
    let go_for_guns = dice.chance();
    fighter.ai = Some(AI { go_for_guns, ..AI::default() });
    BodyPart::on_collision_enter(&mut brawl, &mut stage, index, body);
    let fighter = &brawl.fighters[index];
    if fighter.events.iter().any(|event| matches!(event, Event::Reached { loose, .. } if *loose == body)) {
        told.say(format_args!("asks for {number}"));
    }
    if let Some(ability) = fighter.movement_ability.ability {
        told.say(format_args!("gets the ability {ability}"));
    }
    if fighter.stats.weapons_picked_up > 0 {
        told.say(format_args!("picks up {}", fighter.held.as_ref().expect("a weapon").weapon));
    }
    let [.., dead_time] = brawl.loose[&body].pick_up.numbers();
    let is_taken = yes(brawl.taken.contains(&body));
    told.say(format_args!("{is_taken} {} {}", bits(dead_time), fighter.stats.weapons_picked_up));
}

#[test]
fn a_rotor_goes_on_turning_while_its_weapon_lies() {
    const LONGEST_FRAME: f32 = 0.02;
    let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(puppet()));
    let spin =
        Part::Spin { degrees_per_second: [0.0, 0.0, 100.0], start_seconds: 0.0, delay: 0.0, curve: Curve::default() };
    let mut armory = brawl.anatomy.armory.to_vec();
    let nodes = &mut armory[GUN].drop.as_mut().expect("a weapon to lay down").nodes;
    nodes.push(Node { parent: Some(0), rotation: [0.0, 0.0, 0.0, 1.0], parts: vec![spin], ..nodes[0].clone() });
    brawl.anatomy.armory = armory.into();
    let bodies = [GUN, SWORD].map(|weapon| lay(&mut brawl, &mut stage, weapon, Vec3::ZERO));
    let [lying, without_a_rotor] = bodies.map(|body| brawl.loose[&body].clone());
    assert!(without_a_rotor.rotor().is_none());
    let mut lying = lying;
    let degrees = |own: &Loose| 2.0 * own.rotor().expect("a rotor").rotation.z.asin().to_degrees();
    assert_eq!(degrees(&lying).to_bits(), 0);
    lying.update(&mut stage, 0.01);
    assert!((degrees(&lying) - 1.0).abs() < 1e-4, "{}", degrees(&lying));
    lying.update(&mut stage, 0.5);
    assert!((degrees(&lying) - 1.0 - 100.0 * LONGEST_FRAME).abs() < 1e-4, "{}", degrees(&lying));
}

#[test]
fn a_fighter_takes_the_weapons_of_the_game() {
    compare("BodyPart.OnCollisionEnter", take);
}

const WALL: u64 = 7;

fn spot(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(33) as f32 - 16.0) / 2.0;
    vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
}

fn at(position: Vec3) -> Transform {
    Transform { position, rotation: Quat::IDENTITY }
}

struct Throw {
    stage: Stage,
    brawl: Brawl,
    round: Round,
    own: ThrownWeapon,
    body: BodyId,
    piece: BodyId,
}

impl Throw {
    fn begin(dice: &mut Dice) -> Self {
        let (mut stage, mut brawl, round) = bring_the_fighters(dice);
        for own in &mut brawl.fighters {
            for body in LIMBS.map(|limb| own.body(limb)) {
                stage.scene.place(body, &at(spot(dice)));
            }
            own.block_handler.is_blocking = dice.chance();
            own.block_handler.block_force = dice.roll(9) as f32 / 2.0;
            own.block_handler.block_angle = vec3(0.0, rush(dice), rush(dice));
        }
        let mut piece = heavy_piece([0.0; 3]);
        for part in &mut piece.nodes[0].parts {
            match part {
                Part::Destructible(own) => own.simple = true,
                Part::Body(own) => own.mass = 1.0,
                _ => {}
            }
        }
        let place = spot(dice);
        let level = Level::new(&mut stage, &piece, Luck::of(|_, [least, _]| least));
        let piece = level.bodies().next().expect("a piece");
        brawl.levels.insert(MAP, level);
        let wall = ground(place.to_array(), [1.0; 3]);
        let wall = Level::new(&mut stage, &wall, Luck::of(|_, [least, _]| least));
        brawl.levels.insert(WALL, wall);
        change_the_drop(&mut brawl, SWORD, |_| {});
        let body = lay(&mut brawl, &mut stage, SWORD, Vec3::ZERO);
        let blinks = dice.one_in(4);
        let sticks = !dice.one_in(4);
        let weapon_id = dice.roll(2) as usize;
        let thrower = dice.roll(2) as usize;
        let damager = (blinks || dice.chance()).then_some(thrower);
        let mut own = ThrownWeapon::start(body, weapon_id, damager, &stage);
        (own.pierce, own.blinks) = (sticks, blinks);
        Self { stage, brawl, round, own, body, piece }
    }

    fn move_the_others(&mut self, dice: &mut Dice) {
        let wall = self.brawl.levels.get_mut(&WALL).expect("the wall");
        if dice.one_in(3) {
            wall.write(&mut self.stage, 0, at(spot(dice)));
        }
        wall.tree.nodes[0].active ^= dice.one_in(6);
        for limb in LIMBS {
            if dice.one_in(3) {
                self.stage.scene.place(self.brawl.fighters[0].body(limb), &at(spot(dice)));
            }
        }
    }

    fn fly(&mut self, dice: &mut Dice, told: &mut Answers) -> Outcome {
        let there = spot(dice);
        let x = dice.roll(3) as f32 / 2.0;
        let y = dice.of(&[0.0, 5.0]);
        let there = there + vec3(x, y, dice.of(&[0.0, 20.0]));
        let rotation = stored_rotation(from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0]));
        self.stage.scene.place(self.body, &Transform { position: there, rotation });
        self.stage.scene.bodies[self.body].velocity = vec3(0.0, rush(dice), rush(dice));
        let struck = dice.roll(12) as usize;
        let on = match struck {
            0..=4 => None,
            5..=7 => Some(Struck::Part { level: WALL, node: 0 }),
            8 => Some(Struck::Body(self.piece)),
            _ => Some(Struck::Body(self.brawl.fighters[dice.roll(2) as usize].body(LIMBS[struck - 9]))),
        };
        let point = spot(dice);
        self.move_the_others(dice);
        self.own.late_update(&mut self.brawl, &mut self.stage, |from, toward| {
            told.say(format_args!("looks {} {}", words(from), words(direction(toward) + Vec3::ZERO)));
            on.map(|on| Hit { point, on })
        })
    }

    fn tell_of_the_dents(&mut self, told: &mut Answers) {
        for level in self.brawl.levels.values_mut() {
            for happened in std::mem::take(&mut level.happened) {
                if let Happening::Break { force, multiplier, .. } = happened {
                    let damager = self.own.damager.map_or(-1, |damager| damager as i32);
                    told.say(format_args!("dents {} {} {damager}", words(force), bits(multiplier)));
                }
            }
        }
    }

    fn tell(&mut self, outcome: Outcome, held_before: [bool; 2], told: &mut Answers) {
        let thrower = self.own.damager.unwrap_or(0);
        for index in [thrower, 1 - thrower] {
            let own = &mut self.brawl.fighters[index];
            let taken = own.held.as_ref().filter(|_| !held_before[index]).map(|held| held.weapon);
            own.events.retain(|event| taken.is_none() || !matches!(event, Event::PlayedOneShot(_)));
            tell_what_happened(&mut self.brawl, index, &mut self.round, told);
            if let Some(weapon) = taken {
                told.say(format_args!("picks up {weapon}"));
            }
        }
        self.tell_of_the_dents(told);
        for toward in std::mem::take(&mut self.brawl.shakes) {
            told.say(format_args!("shakes {}", words(toward)));
            told.say("stands still yes");
        }
        let loose = &self.brawl.loose[&self.body];
        let bar = loose.nodes().last().expect("the bar");
        let is_on = bar.parts.iter().any(|part| matches!(part, Part::Collider(own) if own.enabled));
        let place = self.stage.scene.place_of_the_object(self.body);
        let Quat { x, y, z, w } = place.rotation;
        let turn = [x, y, z, w].map(bits).join(",");
        let flags = [outcome.is_destroyed, self.own.is_removed_on_level_change].map(yes).join(" ");
        told.say(format_args!("{flags} {} {} {} {turn}", bar.layer, yes(is_on), words(place.position)));
        for index in 0..2 {
            tell_of_the_blow(&self.brawl, &self.stage, index, told);
            let own = &self.brawl.fighters[index];
            let places = LIMBS.map(|limb| words(self.stage.scene.bodies[own.body(limb)].pose().position));
            told.say(format_args!("{} {}", own.stats.weapons_thrown, list(places)));
        }
        let parts = list(outcome.leaves_a_gun_part_at.map(words));
        told.say(format_args!("{} {parts}", thrust(&self.stage, self.piece)));
    }
}

#[test]
fn a_thrown_weapon_sticks_as_in_the_game() {
    compare("ThrownWeapon", |dice, told| {
        let mut own = Throw::begin(dice);
        for _ in 0..12 {
            let held = [0, 1].map(|index| own.brawl.fighters[index].held.is_some());
            let outcome = own.fly(dice, told);
            own.tell(outcome, held, told);
            if outcome.is_destroyed {
                break;
            }
        }
    });
}
