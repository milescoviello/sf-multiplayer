use crate::unity::{Reader, Result, fail};

pub const WIND_ZONE: i32 = 182;

#[derive(Clone, Copy, Debug)]
pub struct WindZone {
    main: f32,
    pulse_magnitude: f32,
    pulse_frequency: f32,
}

impl WindZone {
    pub fn strength(&self, time: f32) -> f32 {
        const A_THIRD: f32 = 0.333;
        let turn = time * std::f32::consts::PI * self.pulse_frequency;
        let pulse = ((turn * 0.375).cos() + turn.cos() + (turn * 0.05).cos()) * A_THIRD;
        (pulse * self.pulse_magnitude + 1.0) * self.main
    }
}

pub fn wind_zone(mut data: Reader<'_>) -> Result<Option<WindZone>> {
    const DIRECTIONAL: i32 = 0;
    data.pointer()?;
    let is_enabled = data.script_bool()?;
    let mode = data.i32()?;
    let [_radius, main, _turbulence, pulse_magnitude, pulse_frequency] = data.floats()?;
    if mode != DIRECTIONAL {
        return fail("a wind that blows from one place");
    }
    Ok(is_enabled.then_some(WindZone { main, pulse_magnitude, pulse_frequency }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wind_is_strongest_when_it_begins_and_swells_by_its_pulse() {
        let wind = WindZone { main: 2.0, pulse_magnitude: 0.5, pulse_frequency: 0.25 };
        assert!((wind.strength(0.0) - 2.999).abs() < 1e-4);
        let calmest = (0..400).map(|step| wind.strength(step as f32 / 10.0)).fold(f32::MAX, f32::min);
        assert!((1.0..1.8).contains(&calmest), "{calmest}");
    }
}
