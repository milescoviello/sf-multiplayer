use sf_maps::Part;
use sf_physics::math::Vec3;
use sf_physics::script::{direction, length};
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use crate::body_part::{BodyPart, Wound};
use crate::fighter::{Brawl, Event, Piece, PushKind};
use crate::fighting::Fighting;
use crate::health_handler::DamageType;
use crate::levels::News;
use crate::loose::{LAYER_OF_LYING_WEAPONS, Loose, hover, push};
use crate::set_movement_ability::SetMovementAbility;

#[derive(Clone, Debug)]
pub struct WeaponPickUp {
    pub id: usize,
    pub up_force: f32,
    pub un_ending: bool,
    pub send_the_movement_ability: Option<usize>,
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
    pub(crate) fn awake(part: &Part, start_pos: Vec3) -> Option<Self> {
        let Part::WeaponPickup { id, up_force, unending, send_the_movement_ability, .. } = *part else { return None };
        Some(Self {
            id: usize::try_from(id).ok()?,
            up_force,
            un_ending: unending,
            send_the_movement_ability,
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
        })
    }

    #[cfg(test)]
    pub(crate) fn numbers(&self) -> [f32; 5] {
        let Self { counter, cant_be_pickled_up_for, since_drop_counter, since_throw, current_dead_time, .. } = *self;
        [counter, cant_be_pickled_up_for, since_drop_counter, since_throw, current_dead_time]
    }

    #[cfg(test)]
    pub(crate) fn flags(&self) -> [bool; 4] {
        [self.was_dropped, self.is_thrown, self.can_deal_damage, self.active_colliders]
    }

    #[cfg(test)]
    pub(crate) fn damager(&self) -> Option<usize> {
        self.damager
    }

    pub fn is_flying(&self) -> bool {
        self.is_thrown || self.can_deal_damage
    }

    pub(crate) fn throw(&mut self, damager: usize, seconds: f32) {
        (self.is_thrown, self.can_deal_damage, self.damager) = (true, true, Some(damager));
        self.since_throw += seconds;
    }

    pub fn delay_by(&mut self, now: f32, seconds: f32) {
        self.current_dead_time = now + seconds;
    }

    pub fn current_dead_time(&self) -> f32 {
        self.current_dead_time
    }

    /// The game never writes `m_StartPos`.
    pub fn start_pos() -> [f32; 2] {
        [0.0; 2]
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
        if loose.pick_up.can_deal_damage && length(stage.scene.bodies[body].velocity) < HARMLESS_BELOW {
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
            && length(away) > LEAST_SPEED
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
        let toward = direction(away);
        let pushes = [(struck, toward * FORCE), (torso, toward * FORCE_ON_THE_TORSO)];
        if stage.side.is_online() {
            let Some((fighter, Piece::Limb(limb))) = brawl.owners.get(&struck).copied() else { return };
            if !brawl.fighters[damager].controller.has_control {
                return;
            }
            let kind = PushKind::VelocityChange;
            let told = pushes.map(|(_, force)| Event::Pushed { fighter, limb, force, kind, delays_syncing: false });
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

#[derive(Clone, Copy)]
enum Lying {
    Loose,
    OnALevel { level: u64, node: usize },
}

struct PickUp {
    lying: Lying,
    weapon: usize,
    un_ending: bool,
    ability: Option<usize>,
    current_dead_time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickedUp {
    pub weapon: usize,
    pub ability: Option<usize>,
}

impl Brawl {
    pub fn is_a_weapon_to_pick_up(&self, body: BodyId) -> bool {
        self.loose.contains_key(&body) || self.weapon_on_a_level(body).is_some()
    }

    fn weapon_on_a_level(&self, body: BodyId) -> Option<(u64, usize, usize)> {
        self.levels.iter().find_map(|(level, own)| {
            let node = own.node_of(body)?;
            let weapon = own.tree.nodes[node].parts.iter().find_map(|part| match part {
                Part::WeaponPickup { id, .. } => usize::try_from(*id).ok(),
                _ => None,
            })?;
            Some((*level, node, weapon))
        })
    }

    fn weapon_that_can_be_taken(&mut self, body: BodyId) -> Option<PickUp> {
        const READY_AFTER: f32 = 0.3;
        let is_ready = |counter: f32, locked_for: f32| counter > READY_AFTER && locked_for < 0.0;
        if let Some(Loose { pick_up, .. }) = self.loose.get(&body) {
            let WeaponPickUp { counter, cant_be_pickled_up_for, un_ending, current_dead_time, .. } = *pick_up;
            let (lying, weapon, ability) = (Lying::Loose, pick_up.id, pick_up.send_the_movement_ability);
            let found = PickUp { lying, weapon, un_ending, ability, current_dead_time };
            return is_ready(counter, cant_be_pickled_up_for).then_some(found);
        }
        let (level, node, weapon) = self.weapon_on_a_level(body)?;
        let own = self.levels.get_mut(&level)?.weapon_lying_at(node)?;
        let (lying, un_ending) = (Lying::OnALevel { level, node }, own.un_ending());
        let ability = own.send_the_movement_ability;
        let found = PickUp { lying, weapon, un_ending, ability, current_dead_time: own.current_dead_time };
        is_ready(own.counter, own.cant_be_pickled_up_for).then_some(found)
    }

    pub fn remove_weapon(&mut self, stage: &mut Stage, body: BodyId) {
        self.take_away(stage, body);
        if let Some((level, node, _)) = self.weapon_on_a_level(body)
            && let Some(level) = self.levels.get_mut(&level)
        {
            level.destroy(node);
        }
    }

    pub fn on_weapon_was_picked_up(&mut self, stage: &mut Stage, body: BodyId) -> Option<PickedUp> {
        if let Some(Loose { pick_up, .. }) = self.loose.get(&body) {
            let picked_up = PickedUp { weapon: pick_up.id, ability: pick_up.send_the_movement_ability };
            if !pick_up.un_ending {
                self.take_away(stage, body);
            }
            return Some(picked_up);
        }
        let (level, node, weapon) = self.weapon_on_a_level(body)?;
        let level = self.levels.get_mut(&level)?;
        let own = level.weapon_lying_at(node)?;
        let (un_ending, ability) = (own.un_ending(), own.send_the_movement_ability);
        if !un_ending {
            level.destroy(node);
            self.news.extend(ability.map(|ability| News::BossWeaponIsGone { ability }));
        }
        Some(PickedUp { weapon, ability })
    }

    fn delay_by(&mut self, body: BodyId, lying: Lying, seconds: f32) {
        let now = self.clock as f32;
        match lying {
            Lying::Loose => {
                if let Some(loose) = self.loose.get_mut(&body) {
                    loose.pick_up.delay_by(now, seconds);
                }
            }
            Lying::OnALevel { level, node } => {
                if let Some(own) = self.levels.get_mut(&level).and_then(|level| level.weapon_lying_at(node)) {
                    own.current_dead_time = now + seconds;
                }
            }
        }
    }

    fn take_what_lies(&mut self, body: BodyId, lying: Lying, un_ending: bool) {
        const RESTS_WHEN_TAKEN: f32 = 2.0;
        match lying {
            Lying::Loose => {
                if let Some(loose) = self.loose.get_mut(&body) {
                    loose.pick_up.cant_be_pickled_up_for = RESTS_WHEN_TAKEN;
                }
                self.taken.extend((!un_ending).then_some(body));
            }
            Lying::OnALevel { level, node } => {
                let Some(level) = self.levels.get_mut(&level) else { return };
                if let Some(own) = level.weapon_lying_at(node) {
                    own.cant_be_pickled_up_for = RESTS_WHEN_TAKEN;
                }
                if !un_ending {
                    level.destroy(node);
                }
            }
        }
    }
}

impl BodyPart {
    pub(crate) fn on_collision_enter(brawl: &mut Brawl, stage: &mut Stage, index: usize, body: BodyId) {
        const ASKS_AGAIN_AFTER: f32 = 0.5;
        let (fighter, now) = (&brawl.fighters[index], brawl.clock as f32);
        let has_a_free_hand = fighter.held.is_none() || brawl.picks_up_with_full_hands;
        if fighter.info.is_dead || !fighter.controller.has_control || fighter.controller.can_fly {
            return;
        }
        if fighter.controller.is_ai && fighter.ai.as_ref().is_some_and(|ai| !ai.go_for_guns) {
            return;
        }
        let found = brawl.weapon_that_can_be_taken(body).filter(|found| has_a_free_hand || found.ability.is_some());
        let Some(PickUp { lying, weapon, un_ending, ability, current_dead_time }) = found else { return };
        if stage.side.is_online() {
            if now > current_dead_time {
                brawl.delay_by(body, lying, ASKS_AGAIN_AFTER);
                brawl.fighters[index].events.push(Event::Reached { loose: body, weapon });
            }
            return;
        }
        if let Some(ability) = ability {
            SetMovementAbility::set_ability(brawl, index, ability);
        }
        brawl.news.extend(ability.filter(|_| !un_ending).map(|ability| News::BossWeaponIsGone { ability }));
        brawl.take_what_lies(body, lying, un_ending);
        brawl.note_what_is_picked_up(weapon);
        let fighter = &mut brawl.fighters[index];
        Fighting::pick_up_weapon(fighter, &brawl.anatomy, stage, weapon, stage.scene.settings.step_seconds);
        fighter.stats.weapons_picked_up += 1;
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, Tree};
    use sf_physics::BodyId;
    use sf_physics::math::{Quat, Vec3, vec3};
    use sf_stage::Stage;

    use super::WeaponPickUp;
    use crate::body_part::BodyPart;
    use crate::puppet::{GUN, SWORD, puppet, two_players};
    use crate::{Brawl, Event, Limb, MAP, Moment, News, Toss};

    const FAST: Vec3 = vec3(0.0, 0.0, -30.0);

    fn ready_to_take(is_network_match: bool, toss: Toss) -> (Stage, Brawl, BodyId) {
        let (mut stage, mut brawl) = two_players(is_network_match);
        let body = brawl.lay(&mut stage, GUN, vec3(0.0, 50.0, 0.0), Quat::IDENTITY, toss).expect("a gun");
        let own = &mut brawl.loose.get_mut(&body).expect("a gun").pick_up;
        (own.counter, own.cant_be_pickled_up_for) = (1.0, -1.0);
        (stage, brawl, body)
    }

    #[test]
    fn a_weapon_from_the_sky_counts_from_the_frame_after_it_is_made() {
        let (mut stage, mut brawl) = two_players(false);
        let body = brawl.drop_from_the_sky(&mut stage, GUN, vec3(0.0, 50.0, 0.0), Quat::IDENTITY).expect("a gun");
        let counted = [(); 3].map(|()| {
            brawl.every_frame(&mut stage, Moment { seconds: 0.25, real_seconds: 0.25 });
            brawl.loose[&body].pick_up.counter
        });
        assert_eq!(counted.map(f32::to_bits), [0.0_f32, 0.25, 0.5].map(f32::to_bits));
    }

    fn map_with_a_gun() -> Tree {
        let gun = puppet().armory[GUN].drop.as_ref().expect("a gun on the ground").nodes[0].clone();
        let map = Node { name: "Map".into(), parts: vec![], ..gun.clone() };
        Tree { name: "Map".into(), nodes: vec![map, Node { parent: Some(0), ..gun }] }
    }

    #[test]
    fn a_weapon_that_lies_on_the_map_can_be_picked_up_after_a_second() {
        const FRAME: Moment = Moment { seconds: 0.25, real_seconds: 0.25 };
        let (mut stage, mut brawl) = two_players(false);
        brawl.enter(&mut stage, &map_with_a_gun());
        let body = brawl.levels[&MAP].added.bodies[1].expect("a gun");
        assert!(brawl.is_a_weapon_to_pick_up(body));
        let mut held_after = |frames: usize, player: usize| {
            (0..frames).for_each(|_| brawl.every_frame(&mut stage, FRAME));
            BodyPart::on_collision_enter(&mut brawl, &mut stage, player, body);
            holds(&brawl, player)
        };
        assert_eq!([held_after(4, 0), held_after(1, 0), held_after(0, 1)], [None, Some(GUN), None]);
        brawl.every_frame(&mut stage, FRAME);
        assert!(!brawl.is_a_weapon_to_pick_up(body), "it is gone from the map");
    }

    #[test]
    fn the_music_of_the_boss_starts_when_its_weapon_is_taken_or_leaves_with_the_map() {
        let mut map = map_with_a_gun();
        for part in &mut map.nodes[1].parts {
            if let Part::WeaponPickup { send_the_movement_ability, .. } = part {
                *send_the_movement_ability = Some(2);
            }
        }
        for is_taken in [true, false] {
            let (mut stage, mut brawl) = two_players(false);
            brawl.enter(&mut stage, &map);
            if is_taken {
                let body = brawl.levels[&MAP].added.bodies[1].expect("a gun");
                brawl.on_weapon_was_picked_up(&mut stage, body);
            } else {
                brawl.unload(&mut stage, MAP);
            }
            assert!(matches!(brawl.news[..], [News::BossWeaponIsGone { ability: 2 }]), "{:?}", brawl.news);
        }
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
                crate::Fighting::pick_up_weapon(&mut brawl.fighters[0], &brawl.anatomy, &mut stage, SWORD, 0.02);
            }
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
            BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
            assert_eq!(holds(&brawl, 0), wanted);
        }
    }

    #[test]
    fn a_boss_weapon_that_was_thrown_is_the_gun_it_looks_like() {
        let (mut stage, mut brawl) = two_players(false);
        let armory = &brawl.anatomy.armory;
        let boss_gun = armory.len();
        brawl.anatomy.armory = armory.iter().chain([&armory[GUN]]).cloned().collect();
        let body = brawl.lay(&mut stage, boss_gun, vec3(0.0, 50.0, 0.0), Quat::IDENTITY, Toss::Falls).expect("a gun");
        let own = &mut brawl.loose.get_mut(&body).expect("a gun").pick_up;
        (own.counter, own.cant_be_pickled_up_for) = (1.0, -1.0);
        BodyPart::on_collision_enter(&mut brawl, &mut stage, 0, body);
        assert_eq!(holds(&brawl, 0), Some(GUN));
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
        let (mut stage, mut brawl, body) = ready_to_take(false, Toss::thrown_by(0, vec3(0.0, 0.0, -1.0), false));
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
        let (mut stage, mut brawl, body) = ready_to_take(false, Toss::thrown_by(0, vec3(0.0, 0.0, -1.0), false));
        crate::Fighting::pick_up_weapon(&mut brawl.fighters[1], &brawl.anatomy, &mut stage, SWORD, 0.02);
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
