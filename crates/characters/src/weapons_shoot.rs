use std::sync::Arc;

use sf_physics::math::{Quat, Vec3};
use sf_physics::unity::{Object, from_euler_degrees, stored_rotation};
use sf_stage::Stage;

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::fighters_hurt_each_other::{bits, words};
use crate::fighting::Fighting;
use crate::fights_over_the_network::{spread, way};
use crate::puppet::{GUN, SWORD};
use crate::shots::Volley;
use crate::weapon::{NetworkShot, ShotBy};
use crate::weapons_that_lie::{bring_the_fighters, thrust};
use crate::{Aim, Brawl, Event, Limb, OneShot, Tone, Weapon};

const SECONDS: f32 = 1.0 / 64.0;

fn across(dice: &mut Dice) -> Quat {
    from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0])
}

struct Rifle {
    stage: Stage,
    brawl: Brawl,
    tone: Tone,
    told: usize,
}

impl Rifle {
    fn begin(dice: &mut Dice) -> Self {
        let (mut stage, mut brawl, _) = bring_the_fighters(dice);
        brawl.fighters[1].controller.can_fly = dice.chance();
        brawl.fighters[1].info.is_dead = dice.one_in(4);
        let armory = Arc::make_mut(&mut brawl.anatomy.armory);
        armory[SWORD].settings.draw_sounds = 0;
        let own = &mut armory[GUN];
        let flight = &mut own.shot.as_mut().expect("a shot").flights[0].settings;
        flight.forward.mask = dice.of(&[u32::MAX, 255]);
        flight.forward.dont_change_mask = dice.one_in(4);
        flight.collision.damage = (1 + dice.roll(90)) as f32;
        change(&mut own.settings, dice);
        let random = stage.random.clone();
        Fighting::pick_up_weapon(&mut brawl.fighters[0], &brawl.anatomy, &mut stage, GUN, SECONDS);
        stage.random = random;
        let fighter = &mut brawl.fighters[0];
        fighter.events.clear();
        fighter.standing.gravity = dice.of(&[0.0, 2.0, 900.0]);
        let held = fighter.held.as_mut().expect("a weapon");
        (held.since_shot, held.can_shoot, held.seconds_of_use_left) = (5.0, true, 0.0);
        let own = &mut stage.scene.bodies[held.body()];
        (own.mass, own.inverse_mass, own.push, own.kick) = (1.0, 1.0, Vec3::ZERO, Vec3::ZERO);
        Self { stage, brawl, tone: Tone { pitch: 1.0, volume: 1.0 }, told: 0 }
    }

    fn aim(&mut self, dice: &mut Dice) {
        let place = spread(dice);
        let Quat { x, y, z, w } = stored_rotation(across(dice));
        let fighter = &mut self.brawl.fighters[0];
        let held = fighter.held.as_mut().expect("a weapon");
        let node = &mut held.tree.nodes[1];
        (node.position, node.rotation) = (place.to_array(), [x, y, z, w]);
        fighter.holder = Object::world();
        fighter.aim = Aim::looking_ahead(Object::world(), Vec3::ZERO, 1.0).turned(across(dice));
        fighter.fighting.counter = dice.of(&[0.07, 0.2, -0.1]);
        held.is_active = dice.one_in(6);
        Weapon::begin_a_frame(held, &self.brawl.anatomy, SECONDS);
    }

    fn is_lost(&self) -> bool {
        self.brawl.fighters[0].held.as_ref().is_none_or(|held| held.weapon != GUN)
    }

    fn shoot(&mut self, by: ShotBy) {
        Weapon::shoot(&mut self.brawl.fighters[0], &self.brawl.anatomy, &mut self.stage, by);
    }

    fn update(&mut self) {
        let Self { stage, brawl, .. } = self;
        Weapon::update(&mut brawl.fighters[0], &brawl.anatomy, stage, SECONDS);
        if !self.is_lost() {
            let Self { stage, brawl, .. } = self;
            Weapon::shoot_after_delay(&mut brawl.fighters[0], &brawl.anatomy, stage);
        }
    }

    fn tell_of_the_shots(&mut self, told: &mut Answers) {
        let own = &mut self.brawl.fighters[0];
        let (fired, shakes) = (std::mem::take(&mut own.fired), std::mem::take(&mut own.shakes));
        for event in std::mem::take(&mut self.brawl.fighters[0].events) {
            match event {
                Event::PlayedOneShot(OneShot { chosen, volume, tone: Some(tone), .. }) => {
                    self.tone = tone;
                    told.say(format_args!("plays clip{chosen} {}", bits(volume)));
                }
                Event::Shot { from, toward, .. } => {
                    told.say(format_args!("sends {} {} {}", bits(from.y), bits(from.z), words(toward)));
                }
                _ => {}
            }
        }
        let random = self.stage.random.clone();
        for own in fired {
            self.brawl.fire(&mut self.stage, 0, own.weapon, own.from, own.toward);
        }
        self.stage.random = random;
        for volley in &self.brawl.volleys[self.told..] {
            told.say(told_of(volley));
        }
        self.told = self.brawl.volleys.len();
        for toward in shakes {
            told.say(format_args!("shakes {}", words(toward)));
        }
        if self.is_lost() {
            told.say("disarms");
        }
        if let Some(held) = self.brawl.fighters[0].held.as_ref().filter(|held| held.weapon == SWORD) {
            told.say(format_args!("picks up {}", held.weapon));
        }
    }

    fn tell(&self, told: &mut Answers) {
        let fighter = &self.brawl.fighters[0];
        let held = fighter.held.as_ref().expect("a weapon");
        let numbers = [fighter.fighting.counter, held.since_shot].map(bits).join(" ");
        let flags = [held.is_spamming, held.can_shoot].map(yes).join(" ");
        let left = [held.lose_weapon_current_time, held.seconds_of_use_left, fighter.standing.gravity];
        told.say(format_args!("{numbers} {} {flags} {}", held.current_shots, left.map(bits).join(" ")));
        let thrusts = [held.body(), fighter.body(Limb::Torso)].map(|body| thrust(&self.stage, body)).join(" ");
        told.say(format_args!("{thrusts} {} {}", bits(self.tone.pitch), bits(self.tone.volume)));
    }
}

fn change(own: &mut Weapon, dice: &mut Dice) {
    own.cooldown = dice.of(&[0.05, 0.1]);
    own.spread = dice.of(&[0.0, 0.1, 0.35]);
    own.shake = dice.of(&[0.2, 0.0, 1.7]);
    own.recoil = dice.of(&[0.0, 5.0, 33.3]);
    own.torso_recoil = dice.of(&[0.0, 5.0, 700.0]);
    own.shots_before_reload = dice.of(&[0, 0, 2, 3]);
    own.reload_time = dice.of(&[0.3, 1.7]);
    own.shoots_all_bullets = dice.one_in(3);
    own.shoot_delay = dice.of(&[0.0, 0.0, 0.05]);
    own.shoots_where_aimed = dice.one_in(4);
    let is_charged = dice.one_in(3);
    let max_charge_time = f64::from(dice.of(&[1.0_f32, 0.7]));
    let current_charge = f64::from(dice.of(&[0.3_f32, 1.0]));
    own.charge = if is_charged { current_charge / max_charge_time } else { 1.0 };
    own.is_boss_only = dice.one_in(3);
    own.can_no_change_pitch = dice.one_in(3);
    own.pitch_fix = dice.of(&[1.0, 0.8]);
    own.volume_fix = dice.of(&[1.0, 0.6]);
    own.clips = dice.roll(4) as i32;
    own.lasts_seconds = dice.of(&[0.0, 0.0, 0.0, 0.4]);
    own.is_lost_on_reload = dice.one_in(3);
    own.rests_seconds_once_lost = dice.of(&[0.0, 2.0]);
    own.turns_into = dice.of(&[None, Some(SWORD)]);
    (own.start_bullets, own.draw_sounds) = (i64::MAX, 0);
}

fn told_of(volley: &Volley) -> String {
    let Quat { x, y, z, w } = volley.root.rotation;
    let turn = list([x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor()));
    let [bullet] = &volley.bullets[..] else { panic!("one bullet") };
    let (mask, speed) = (bullet.forward.mask.cast_signed(), bits(bullet.forward.speed));
    let (damage, force) = (bits(bullet.collision.own.damage), bits(bullet.collision.own.force));
    let shooter = volley.shooter.expect("someone who shot");
    let place = words(volley.root.position);
    let is_for_bosses = yes(volley.only_bosses);
    format!("flies {place} {turn} {mask} {speed} {is_for_bosses} {damage} {force} {shooter} {shooter}")
}

#[test]
fn a_weapon_shoots_reloads_and_is_lost_as_in_the_game() {
    compare("Weapon.Shoot", |dice, told| {
        let mut own = Rifle::begin(dice);
        for _ in 0..25 {
            own.aim(dice);
            let what = dice.roll(4);
            told.say(what);
            match what {
                0 => own.shoot(ShotBy::Attack),
                1 => {
                    let toward = way(dice);
                    own.shoot(ShotBy::Message(NetworkShot { from: spread(dice), toward, sync_index: None }));
                }
                _ => {}
            }
            own.tell_of_the_shots(told);
            if own.is_lost() {
                break;
            }
            own.update();
            own.tell_of_the_shots(told);
            if own.is_lost() {
                break;
            }
            own.tell(told);
        }
    });
}
