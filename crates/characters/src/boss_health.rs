use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result, evaluate};
use sf_stage::{Coroutines, Yield};

use crate::health_handler::HealthHandler;
use crate::{FromScript, curve};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BossHealth {
    pub red: f32,
    pub white: f32,
    pub is_shown: bool,
    red_curve: Curve,
    white_curve: Curve,
    duration: f32,
    boss_hp: f32,
    #[serde(skip)]
    coroutines: Coroutines<ShowDamage>,
}

#[derive(Clone, Copy, Debug)]
struct ShowDamage {
    percentage_lost: f32,
    is_red: bool,
    f: f32,
    last_value: f32,
}

impl Default for BossHealth {
    fn default() -> Self {
        let none = || Curve { keys: vec![] };
        Self {
            red: 1.0,
            white: 1.0,
            is_shown: false,
            red_curve: none(),
            white_curve: none(),
            duration: 1.0,
            boss_hp: 0.0,
            coroutines: Coroutines::default(),
        }
    }
}

impl FromScript for BossHealth {
    const SCRIPT: &'static str = "BossHealth";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            red_curve: curve(values, "redCurve")?,
            white_curve: curve(values, "whiteCurve")?,
            duration: values.number("duration")?,
            ..Self::default()
        })
    }
}

impl BossHealth {
    pub(crate) fn attach_boss(&mut self, boss: &HealthHandler) {
        (self.red, self.white, self.boss_hp) = (1.0, 1.0, boss.health);
    }

    pub(crate) fn update(&mut self, boss: &HealthHandler, is_shown: bool, seconds: f32) {
        self.is_shown = is_shown;
        self.coroutines.begin_a_frame(seconds);
        let due = self.coroutines.due_after_the_updates();
        if is_shown {
            if boss.health > self.boss_hp {
                self.attach_boss(boss);
            } else if boss.health < self.boss_hp {
                let damage = self.boss_hp - boss.health;
                let percentage_lost = damage / boss.max_health;
                self.show_damage(ShowDamage { percentage_lost, is_red: true, f: 0.0, last_value: 0.0 }, seconds);
                self.boss_hp = boss.health;
            }
        }
        for routine in due {
            self.show_damage(routine, seconds);
        }
    }

    fn show_damage(&mut self, routine: ShowDamage, seconds: f32) {
        const WHITE_WAITS: f32 = 0.3;
        let ShowDamage { percentage_lost, is_red, f, last_value } = routine;
        if f >= 1.0 {
            if is_red {
                let white = ShowDamage { percentage_lost, is_red: false, f: 0.0, last_value: 0.0 };
                self.coroutines.wait(Yield::WaitForSeconds(WHITE_WAITS), white);
            }
            return;
        }
        let f = (f64::from(f) + f64::from(seconds) / f64::from(self.duration)) as f32;
        let (curve, fill) =
            if is_red { (&self.red_curve, &mut self.red) } else { (&self.white_curve, &mut self.white) };
        let curve_value = evaluate(curve, f);
        let delta_value = curve_value - last_value;
        let left = f64::from(*fill) - f64::from(delta_value) * f64::from(percentage_lost);
        *fill = (left as f32).clamp(0.0, 1.0);
        self.coroutines.wait(Yield::Null, ShowDamage { f, last_value: curve_value, ..routine });
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Curve, Key};

    use super::BossHealth;
    use crate::health_handler::HealthHandler;

    const FRAME: f32 = 0.05;

    fn bar() -> BossHealth {
        let key = |time: f32, value: f32| Key { time, value, slope_in: 1.0, slope_out: 1.0 };
        let rises = Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] };
        BossHealth { red_curve: rises.clone(), white_curve: rises, duration: 0.2, ..BossHealth::default() }
    }

    #[test]
    fn white_follows_red_a_third_of_a_second_after_the_damage() {
        let (mut bar, mut boss) = (bar(), HealthHandler::start(100.0, 5.0, true));
        bar.attach_boss(&boss);
        boss.health = 75.0;
        bar.update(&boss, true, FRAME);
        assert!((bar.red - 0.9375).abs() < 1e-6 && (bar.white - 1.0).abs() < f32::EPSILON);
        (0..4).for_each(|_| bar.update(&boss, true, FRAME));
        assert!((bar.red - 0.75).abs() < 1e-6 && (bar.white - 1.0).abs() < f32::EPSILON);
        (0..11).for_each(|_| bar.update(&boss, true, FRAME));
        assert!((bar.white - 0.75).abs() < 1e-6);
        boss.health = 100.0;
        bar.update(&boss, true, FRAME);
        assert!((bar.red - 1.0).abs() < f32::EPSILON && (bar.white - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_bar_that_nobody_sees_stays_as_it_is() {
        let (mut bar, mut boss) = (bar(), HealthHandler::start(100.0, 5.0, true));
        bar.attach_boss(&boss);
        boss.health = 10.0;
        bar.update(&boss, false, FRAME);
        assert!((bar.red - 1.0).abs() < f32::EPSILON);
    }
}
