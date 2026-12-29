use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use crate::body_part::{BodyPart, Wound};
use crate::fighter::{Brawl, Event, Piece, PushKind};
use crate::fighting::Fighting;
use crate::health_handler::DamageType;
use crate::loose::{LAYER_OF_LYING_WEAPONS, Loose, hover, push};

#[derive(Clone, Debug)]
pub struct WeaponPickUp {
    pub up_force: f32,
    pub un_ending: bool,
    pub counter: f32,
    pub cant_be_pickled_up_for: f32,
    pub(crate) since_drop_counter: f32,
    pub(crate) was_dropped: bool,
    active_colliders: bool,
    is_thrown: bool,
    can_deal_damage: bool,
    damager: Option<usize>,
    since_throw: f32,
    start_pos: Vec3,
    current_dead_time: f32,
}

impl WeaponPickUp {
    pub(crate) fn awake(up_force: f32, un_ending: bool, start_pos: Vec3) -> Self {
        Self {
            up_force,
            un_ending,
            counter: 0.0,
            cant_be_pickled_up_for: 1.0,
            since_drop_counter: 0.0,
            was_dropped: false,
            active_colliders: false,
            is_thrown: false,
            can_deal_damage: false,
            damager: None,
            since_throw: 0.0,
            start_pos,
            current_dead_time: 0.0,
        }
    }

    pub fn is_flying(&self) -> bool {
        self.is_thrown || self.can_deal_damage
    }

    pub(crate) fn throw(&mut self, damager: usize, seconds: f32) {
        (self.is_thrown, self.can_deal_damage, self.damager) = (true, true, Some(damager));
        self.since_throw += seconds;
    }

    pub(crate) fn delay_by(&mut self, now: f32, seconds: f32) {
        self.current_dead_time = now + seconds;
    }

    pub(crate) fn update(loose: &mut Loose, stage: &mut Stage, seconds: f32) {
        const PULLED_BACK_BY: f32 = 5000.0;
        const HARMLESS_BELOW: f32 = 10.0;
        const SOLID_AFTER: f32 = 0.3;
        let body = loose.body;
        let own = &mut loose.pick_up;
        if own.un_ending {
            let away = own.start_pos - stage.scene.place_of_the_object(body).position;
            push(&mut stage.scene, body, away * seconds * PULLED_BACK_BY);
        }
        if !own.was_dropped && !own.is_flying() {
            own.cant_be_pickled_up_for -= seconds;
        }
        own.since_drop_counter -= seconds;
        own.since_throw += seconds;
        if own.since_drop_counter < 0.0 && std::mem::take(&mut own.was_dropped) {
            Self::enable_colliders_for_thrower(loose, stage);
        }
        if loose.pick_up.can_deal_damage && stage.scene.bodies[body].velocity.magnitude() < HARMLESS_BELOW {
            Self::enable_colliders_for_thrower(loose, stage);
            loose.pick_up.can_deal_damage = false;
        }
        if loose.pick_up.counter > SOLID_AFTER && !loose.pick_up.active_colliders {
            loose.enable_the_colliders(stage);
            loose.pick_up.active_colliders = true;
        }
        loose.pick_up.counter += seconds;
        hover(&mut stage.scene, body, loose.pick_up.up_force, seconds);
    }

    fn enable_colliders_for_thrower(loose: &mut Loose, stage: &mut Stage) {
        loose.set_layer(stage, LAYER_OF_LYING_WEAPONS);
    }

    pub(crate) fn on_collision_enter(
        brawl: &mut Brawl,
        stage: &mut Stage,
        body: BodyId,
        other: Option<BodyId>,
        away: Vec3,
    ) {
        const LEAST_SPEED: f32 = 20.0;
        const SPARED_FOR: f32 = 0.2;
        const SHAKE: f32 = 0.1;
        const SOFTENED_BY: f32 = 20.0;
        let Some(own) = brawl.loose.get(&body).map(|loose| loose.pick_up.clone()) else { return };
        if let Some(other) = other
            && away.magnitude() > LEAST_SPEED
            && own.can_deal_damage
        {
            if let Some(damager) = own.damager.filter(|_| brawl.body_part(other).is_some()) {
                let is_the_thrower = brawl.owners.get(&other).is_some_and(|(target, _)| *target == damager);
                if is_the_thrower && own.since_throw < SPARED_FOR {
                    return;
                }
                Self::deal_damage(brawl, stage, damager, (body, other), away);
            }
            if let Some(loose) = brawl.loose.get_mut(&body) {
                loose.pick_up.can_deal_damage = false;
                Self::enable_colliders_for_thrower(loose, stage);
            }
        }
        if let Some(loose) = brawl.loose.get_mut(&body)
            && std::mem::take(&mut loose.pick_up.is_thrown)
        {
            Self::enable_colliders_for_thrower(loose, stage);
        }
        brawl.shakes.push((away * SHAKE).map(|part| part / SOFTENED_BY));
    }

    fn deal_damage(
        brawl: &mut Brawl,
        stage: &mut Stage,
        damager: usize,
        (thrown, struck): (BodyId, BodyId),
        away: Vec3,
    ) {
        const DAMAGE: f32 = 55.0;
        const FORCE: f32 = 50.0;
        const FORCE_ON_THE_TORSO: f32 = 80.0;
        let Some((owner, part)) = brawl.body_part(struck) else { return };
        let is_gun = part.is_gun;
        let position = stage.scene.place_of_the_object(thrown).position;
        let wound = || Wound { damage: DAMAGE, position, direction: away, damager: Some(damager) };
        BodyPart::take_damage_with_particle(brawl, stage, struck, wound(), DamageType::Other);
        let Some(torso) = brawl.torso_of(owner) else { return };
        if is_gun {
            BodyPart::take_damage_with_particle(brawl, stage, torso, wound(), DamageType::Other);
        }
        let toward = away * (1.0 / away.magnitude());
        let pushes = [(struck, toward * FORCE), (torso, toward * FORCE_ON_THE_TORSO)];
        if brawl.is_network_match {
            let Some((fighter, Piece::Limb(limb))) = brawl.owners.get(&struck).copied() else { return };
            if !brawl.fighters[damager].controller.has_control {
                return;
            }
            let kind = PushKind::VelocityChange;
            let told = pushes.map(|(_, force)| Event::Pushed { fighter, limb, force, kind });
            brawl.fighters[damager].events.extend(told);
        }
        for (body, force) in pushes {
            add_force(&mut stage.scene, body, force);
        }
    }
}

fn add_force(scene: &mut Scene, body: BodyId, force: Vec3) {
    if scene.is_here(body) {
        scene.bodies[body].shove(force, sf_physics::Push::Velocity);
    }
}

impl BodyPart {
    pub(crate) fn on_collision_enter(brawl: &mut Brawl, stage: &mut Stage, index: usize, body: BodyId) {
        const READY_AFTER: f32 = 0.3;
        const ASKS_AGAIN_AFTER: f32 = 0.5;
        const RESTS_WHEN_TAKEN: f32 = 2.0;
        let (fighter, now) = (&mut brawl.fighters[index], brawl.clock as f32);
        let is_free = fighter.held.is_none() || brawl.picks_up_with_full_hands;
        if fighter.info.is_dead || !fighter.controller.has_control || fighter.controller.can_fly || !is_free {
            return;
        }
        let Some(loose) = brawl.loose.get_mut(&body).filter(|_| !brawl.taken.contains(&body)) else { return };
        let own = &mut loose.pick_up;
        if own.counter <= READY_AFTER || own.cant_be_pickled_up_for >= 0.0 {
            return;
        }
        if brawl.is_network_match {
            if now > own.current_dead_time {
                own.delay_by(now, ASKS_AGAIN_AFTER);
                fighter.events.push(Event::Reached { loose: body, weapon: loose.weapon });
            }
            return;
        }
        own.cant_be_pickled_up_for = RESTS_WHEN_TAKEN;
        if !own.un_ending {
            brawl.taken.push(body);
        }
        Fighting::pick_up_weapon(fighter, &brawl.anatomy, stage, loose.weapon);
        Fighting::grab_weapon(fighter, &brawl.anatomy, stage, stage.scene.settings.step_seconds);
        fighter.held.iter_mut().for_each(|held| held.waits_for_the_next_frame = true);
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::BodyId;
    use sf_physics::math::{Quat, Vec3, vec3};
    use sf_stage::Stage;

    use super::WeaponPickUp;
    use crate::body_part::BodyPart;
    use crate::puppet::{GUN, SWORD, two_players};
    use crate::{Brawl, Event, Limb, Moment, Toss};

    const FAST: Vec3 = vec3(0.0, 0.0, -30.0);

    fn ready_to_take(is_network_match: bool, toss: Toss) -> (Stage, Brawl, BodyId) {
        let (mut stage, mut brawl) = two_players(is_network_match);
        let body = brawl.lay(&mut stage, GUN, vec3(0.0, 50.0, 0.0), Quat::IDENTITY, toss).expect("a gun");
        let own = &mut brawl.loose.get_mut(&body).expect("a gun").pick_up;
        (own.counter, own.cant_be_pickled_up_for) = (1.0, -1.0);
        (stage, brawl, body)
    }

    fn holds(brawl: &Brawl, player: usize) -> Option<usize> {
        brawl.fighters[player].held.as_ref().map(|held| held.weapon)
    }

    #[test]
    fn who_flies_or_has_full_hands_picks_nothing_up() {
        for (flies, holds_a_sword, with_full_hands, wanted) in [
            (false, false, false, Some(GUN)),
            (true, false, false, None),
            (false, true, false, Some(SWORD)),
            (false, true, true, Some(GUN)),
        ] {
            let (mut stage, mut brawl, body) = ready_to_take(false, Toss::Falls);
            (brawl.fighters[0].controller.can_fly, brawl.picks_up_with_full_hands) = (flies, with_full_hands);
            if holds_a_sword {
                crate::Fighting::pick_up_weapon(&mut brawl.fighters[0], &brawl.anatomy, &mut stage, SWORD);
            }
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
            assert_eq!(holds(&brawl, 0), wanted);
        }
    }

    #[test]
    fn a_weapon_that_stays_can_be_taken_again_after_two_seconds() {
        let (mut stage, mut brawl, body) = ready_to_take(false, Toss::Falls);
        brawl.loose.get_mut(&body).expect("a gun").pick_up.un_ending = true;
        BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
        let mut second_takes_it_after = |frames: usize| {
            for _ in 0..frames {
                brawl.every_frame(&mut stage, Moment { seconds: 0.25, real_seconds: 0.25 });
            }
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 1, body);
            holds(&brawl, 1)
        };
        assert_eq!([second_takes_it_after(8), second_takes_it_after(1)], [None, Some(GUN)]);
    }

    #[test]
    fn online_a_client_asks_for_a_weapon_every_half_second() {
        let (mut stage, mut brawl, body) = ready_to_take(true, Toss::Falls);
        for clock in [1.0, 1.4, 1.6] {
            brawl.clock = clock;
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
        }
        assert_eq!(brawl.fighters[0].events, vec![Event::Reached { loose: body, weapon: GUN }; 2]);
        assert_eq!(holds(&brawl, 0), None);
    }

    #[test]
    fn a_thrown_weapon_hurts_once_and_its_thrower_only_later() {
        let (mut stage, mut brawl, body) = ready_to_take(false, Toss::Flies { by: 0, aim: vec3(0.0, 0.0, -1.0) });
        let [own, other] = [0, 1].map(|player: usize| brawl.fighters[player].bodies[Limb::Torso as usize]);
        let mut hit = |struck: BodyId| {
            WeaponPickUp::on_collision_enter(&mut brawl, &mut stage, body, Some(struck), FAST);
            [0, 1].map(|player: usize| brawl.fighters[player].health_handler.health)
        };
        assert_eq!([hit(own), hit(other), hit(other)], [[100.0, 100.0], [100.0, 45.0], [100.0, 45.0]]);
        assert!(!brawl.loose[&body].pick_up.is_flying());
    }

    #[test]
    fn a_throw_at_a_weapon_pushes_that_weapon_and_the_torso_of_its_owner() {
        let (mut stage, mut brawl, body) = ready_to_take(false, Toss::Flies { by: 0, aim: vec3(0.0, 0.0, -1.0) });
        crate::Fighting::pick_up_weapon(&mut brawl.fighters[1], &brawl.anatomy, &mut stage, SWORD);
        if let Some(part) = brawl.fighters[1].held.as_mut().and_then(|held| held.body_part.as_mut()) {
            part.current_gun_hp = 100.0;
        }
        brawl.note_the_weapons();
        let sword = brawl.fighters[1].held.as_ref().expect("a sword").body();
        let torso = brawl.fighters[1].bodies[Limb::Torso as usize];
        WeaponPickUp::on_collision_enter(&mut brawl, &mut stage, body, Some(sword), FAST);
        assert_eq!([sword, torso].map(|body| stage.scene.bodies[body].kick.z.round()), [-50.0, -80.0]);
        assert_eq!(brawl.fighters[1].health_handler.health, 45.0);
    }
}
