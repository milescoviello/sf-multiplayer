use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;

use crate::boss_health::BossHealth;
use crate::boss_timer::BossTimer;
use crate::fighter::{Brawl, Event, Fighter};
use crate::wings::Wings;
use crate::{FromScript, records};

const HEALTH_OF_A_PLAYER: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovementAbility {
    pub can_fly: bool,
    pub fly_speed: f32,
    pub max_hp: f32,
    pub show_hp_bar: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SetMovementAbility {
    pub abilities: Vec<MovementAbility>,
    pub ability: Option<usize>,
    pub wings: Wings,
    pub boss_health: BossHealth,
    pub boss_timer: BossTimer,
}

impl FromScript for SetMovementAbility {
    const SCRIPT: &'static str = "SetMovementAbility";

    fn from_values(values: &Record) -> Result<Self> {
        let ability = |values: &Record| {
            Ok(MovementAbility {
                can_fly: values.flag("canFly")?,
                fly_speed: values.number("flySpeed")?,
                max_hp: values.number("maxHP")?,
                show_hp_bar: values.flag("showHPBar")?,
            })
        };
        let abilities = records(values, "abilities")?.into_iter().map(ability).collect::<Result<_>>()?;
        Ok(Self { abilities, ..Self::default() })
    }
}

impl SetMovementAbility {
    pub fn set_ability(brawl: &mut Brawl, index: usize, ability: usize) {
        let others = brawl.seats as f32 - 1.0;
        let fighter = &mut brawl.fighters[index];
        let Some(own) = fighter.movement_ability.abilities.get(ability).copied() else { return };
        fighter.movement_ability.ability = Some(ability);
        (fighter.controller.can_fly, fighter.controller.fly_speed) = (own.can_fly, own.fly_speed);
        fighter.health_handler.boss_health_z = own.max_hp + own.max_hp * others;
        brawl.fighters.iter_mut().filter(|fighter| !fighter.bodies.is_empty()).for_each(Fighter::revive);
        brawl.fighters[index].events.push(Event::BecameTheBoss);
    }

    pub fn shows_the_bar(&self) -> bool {
        self.ability.is_some_and(|ability| self.abilities[ability].show_hp_bar)
    }

    pub fn reset(fighter: &mut Fighter) {
        fighter.movement_ability.ability = None;
        fighter.health_handler.boss_health_z = HEALTH_OF_A_PLAYER;
        fighter.controller.can_fly = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{MovementAbility, SetMovementAbility};
    use crate::Event;
    use crate::puppet::two_players;

    const FLIES: MovementAbility = MovementAbility { can_fly: true, fly_speed: 0.4, max_hp: 250.0, show_hp_bar: true };

    #[test]
    fn the_boss_flies_with_more_health_for_each_other_player_and_wakes_the_dead() {
        let (_, mut brawl) = two_players(false);
        brawl.fighters[0].movement_ability.abilities = vec![FLIES];
        brawl.seats = 3;
        brawl.fighters[1].info.is_dead = true;
        brawl.fighters[0].health_handler.health = 20.0;
        SetMovementAbility::set_ability(&mut brawl, 0, 0);
        let boss = &brawl.fighters[0];
        assert!(boss.controller.can_fly && !brawl.fighters[1].info.is_dead);
        assert_eq!((boss.health_handler.health, boss.health_handler.boss_health_z), (100.0, 750.0));
        assert_eq!(boss.events, [Event::BecameTheBoss]);
        SetMovementAbility::reset(&mut brawl.fighters[0]);
        assert_eq!((brawl.fighters[0].controller.can_fly, brawl.fighters[0].movement_ability.ability), (false, None));
    }

    #[test]
    fn an_ability_that_nobody_has_changes_nothing() {
        let (_, mut brawl) = two_players(false);
        SetMovementAbility::set_ability(&mut brawl, 0, 5);
        assert!(!brawl.fighters[0].controller.can_fly && brawl.fighters[0].events.is_empty());
    }
}
