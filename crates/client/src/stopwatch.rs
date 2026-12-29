use std::fmt;
use std::time::Instant;

struct Lap {
    level: u32,
    seconds: Vec<f32>,
}

#[derive(Default)]
pub struct Stopwatch {
    last: Option<Instant>,
    laps: Vec<Lap>,
}

impl Stopwatch {
    pub fn picture_is_done(&mut self, level: u32) {
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            self.count(level, now.duration_since(last).as_secs_f32());
        }
    }

    fn count(&mut self, level: u32, seconds: f32) {
        match self.laps.last_mut().filter(|lap| lap.level == level) {
            Some(lap) => lap.seconds.push(seconds),
            None => self.laps.push(Lap { level, seconds: vec![seconds] }),
        }
    }
}

impl fmt::Display for Stopwatch {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut line = |name: &str, seconds: &[f32]| {
            let whole: f32 = seconds.iter().sum();
            let slowest = seconds.iter().copied().fold(0.0, f32::max) * 1000.0;
            let a_second = seconds.len() as f32 / whole;
            writeln!(to, "{name}: {a_second:.0} pictures a second, {} pictures, slowest {slowest:.2} ms", seconds.len())
        };
        for lap in &self.laps {
            line(&format!("level {}", lap.level), &lap.seconds)?;
        }
        line("all", &self.laps.iter().flat_map(|lap| lap.seconds.iter().copied()).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::Stopwatch;

    #[test]
    fn each_level_and_the_whole_match_have_a_line() {
        let mut stopwatch = Stopwatch::default();
        for (level, seconds) in [(0, 0.5), (0, 0.25), (7, 0.25)] {
            stopwatch.count(level, seconds);
        }
        let lines = stopwatch.to_string();
        let first = "level 0: 3 pictures a second, 2 pictures, slowest 500.00 ms";
        assert_eq!(lines.lines().next(), Some(first));
        assert_eq!(lines.lines().last(), Some("all: 3 pictures a second, 3 pictures, slowest 500.00 ms"));
    }
}
