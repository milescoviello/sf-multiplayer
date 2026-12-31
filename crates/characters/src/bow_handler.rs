use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, fail};
use sf_physics::script::clamp;

use super::FromScript;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BowHandler {
    pub limbs: [(usize, f32); 4],
    pub string: usize,
    #[serde(default)]
    pub velocity_increase: f32,
    #[serde(skip)]
    pub draw_amount: f32,
    #[serde(skip)]
    pub draw_velocity: f32,
    #[serde(skip)]
    pub current_draw: f32,
}

impl BowHandler {
    pub fn fixed_update(&mut self) {
        self.draw_velocity *= 0.8;
    }

    pub fn update(&mut self, current_charge: f32, max_charge_time: f32, seconds: f32) {
        self.draw_amount = current_charge / max_charge_time;
        let missing = f64::from(self.draw_amount) - f64::from(self.current_draw);
        let gained = f64::from(seconds) * f64::from(clamp(missing.abs() as f32, 0.0, 1.0));
        let gained = if self.draw_amount > self.current_draw { gained } else { -gained };
        self.draw_velocity = (f64::from(self.draw_velocity) + gained) as f32;
        let drawn = f64::from(self.draw_velocity) * f64::from(self.velocity_increase);
        self.current_draw = (f64::from(self.current_draw) + drawn) as f32;
    }

    pub fn degrees_of_the_limbs(&self) -> [(usize, f32); 4] {
        const BENDS_BY: f64 = 20.0;
        let bent = f64::from(self.current_draw) * BENDS_BY;
        self.limbs.map(|(limb, at_rest)| {
            let bent = if at_rest < 0.0 { -bent } else { bent };
            (limb, (f64::from(at_rest) + bent) as f32)
        })
    }

    pub fn place_of_the_string(&self) -> [f32; 3] {
        const BEHIND_THE_BOW: f64 = 0.3_f32 as f64;
        const DRAWN_BY: f64 = 0.8_f32 as f64;
        [0.0, 0.0, (BEHIND_THE_BOW + f64::from(self.current_draw) * DRAWN_BY) as f32]
    }
}

impl FromScript for BowHandler {
    const SCRIPT: &'static str = "BowHandler";

    fn from_values(values: &Record) -> Result<Self> {
        let part = |name: &str| values.part(name)?.map_or_else(|| fail(format!("a bow without {name}")), Ok);
        Ok(Self {
            limbs: [(part("top1")?, 105.0), (part("top2")?, 15.0), (part("bot1")?, -105.0), (part("bot2")?, -15.0)],
            string: part("stringPos")?,
            velocity_increase: values.number("velocityIncrease")?,
            ..Self::default()
        })
    }
}
