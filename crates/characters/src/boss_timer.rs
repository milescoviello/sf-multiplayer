use serde::{Deserialize, Serialize};
use sf_maps::UnityRandom;

use crate::CountDown;
use crate::fighter::Held;
use crate::weapon::Weapon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhaseText {
    Wait,
    Name { weapon: usize },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BossTimer {
    pub is_active: bool,
    pub phase_ring: f32,
    pub text: Option<PhaseText>,
    has_switched: bool,
    #[serde(skip)]
    starts_to_count: bool,
    #[serde(skip)]
    realtime_since_startup: f64,
    #[serde(skip)]
    count: CountDown,
}

impl BossTimer {
    pub(crate) fn connect_weapon(&mut self, weapon: Option<&Weapon>) {
        self.is_active = weapon.is_some();
        if weapon.is_some_and(|weapon| !weapon.is_lost_on_reload) {
            self.has_switched = false;
        }
    }

    pub(crate) fn update(&mut self, weapon: &Weapon, held: &Held, counter: f32) {
        let passed = held.lose_weapon_current_time;
        self.phase_ring = if weapon.is_lost_on_reload {
            0.0
        } else {
            let share = (f64::from(passed) / f64::from(weapon.lasts_seconds)) as f32;
            share.clamp(0.0, 1.0) * 0.5
        };
        let ends = f64::from(weapon.lasts_seconds) - f64::from(passed) < 1.0 && !self.has_switched;
        self.has_switched |= ends;
        self.starts_to_count |= ends;
        self.text = Some(if counter < 0.0 { PhaseText::Wait } else { PhaseText::Name { weapon: held.weapon } });
    }

    pub(crate) fn count_down(&mut self, random: &mut UnityRandom, realtime_seconds: f32) -> Vec<usize> {
        self.realtime_since_startup += f64::from(realtime_seconds);
        let shown = self.count.count(self.realtime_since_startup, random);
        if std::mem::take(&mut self.starts_to_count) {
            self.count.countdown();
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::{BossTimer, PhaseText};
    use crate::puppet::{GUN, puppet};
    use crate::weapon::Weapon;

    #[test]
    fn a_phase_fills_the_ring_and_counts_down_once_before_it_ends() {
        let anatomy = puppet();
        let weapon = Weapon { lasts_seconds: 4.0, ..anatomy.armory[GUN].settings.clone() };
        let mut held = crate::fighter::Held::new(GUN, &anatomy.armory[GUN], &sf_physics::unity::Object::world());
        let mut timer = BossTimer::default();
        timer.connect_weapon(Some(&weapon));
        held.lose_weapon_current_time = 2.0;
        timer.update(&weapon, &held, -0.5);
        assert!(!timer.starts_to_count);
        assert_eq!((timer.phase_ring, timer.text), (0.25, Some(PhaseText::Wait)));
        held.lose_weapon_current_time = 3.5;
        timer.update(&weapon, &held, 0.5);
        assert!(std::mem::take(&mut timer.starts_to_count));
        timer.update(&weapon, &held, 0.5);
        assert!(!timer.starts_to_count);
        assert_eq!(timer.text, Some(PhaseText::Name { weapon: GUN }));
        timer.connect_weapon(None);
        assert!(!timer.is_active);
    }
}
