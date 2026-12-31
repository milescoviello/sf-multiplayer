#[derive(Clone, Copy)]
pub enum Yield {
    Null,
    WaitForSeconds(f32),
    WaitForEndOfFrame,
}

#[derive(Clone, Debug)]
enum Until {
    Time(f64),
    EndOfFrame,
}

#[derive(Clone, Debug)]
struct Waiting<R> {
    until: Until,
    since_frame: u64,
    routine: R,
}

#[derive(Clone, Debug)]
pub struct Coroutines<R> {
    waiting: Vec<Waiting<R>>,
    time: f64,
    frame: u64,
}

impl<R> Default for Coroutines<R> {
    fn default() -> Self {
        Self { waiting: Vec::new(), time: 0.0, frame: 0 }
    }
}

impl<R> Coroutines<R> {
    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.time += f64::from(seconds);
        self.frame += 1;
    }

    pub fn wait(&mut self, what: Yield, routine: R) {
        let until = match what {
            Yield::Null => Until::Time(self.time),
            Yield::WaitForSeconds(seconds) => Until::Time(self.time + f64::from(seconds)),
            Yield::WaitForEndOfFrame => Until::EndOfFrame,
        };
        self.waiting.push(Waiting { until, since_frame: self.frame, routine });
    }

    pub fn due_after_the_updates(&mut self) -> Vec<R> {
        let (time, frame) = (self.time, self.frame);
        let mut due: Vec<(f64, R)> = Vec::new();
        let is_due =
            |own: &mut Waiting<R>| own.since_frame < frame && matches!(own.until, Until::Time(due) if due <= time);
        for Waiting { until, routine, .. } in self.waiting.extract_if(.., is_due) {
            if let Until::Time(at) = until {
                due.push((at, routine));
            }
        }
        due.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        due.into_iter().map(|(_, routine)| routine).collect()
    }

    pub fn due_at_the_end_of_the_frame(&mut self) -> Vec<R> {
        let is_due = |own: &mut Waiting<R>| matches!(own.until, Until::EndOfFrame);
        self.waiting.extract_if(.., is_due).map(|own| own.routine).collect()
    }

    pub fn wait_for_the_end_of_the_frame(&self) -> bool {
        self.waiting.iter().any(|own| matches!(own.until, Until::EndOfFrame))
    }

    pub fn how_many_wait(&self) -> usize {
        self.waiting.len()
    }

    pub fn stop_all(&mut self) {
        self.waiting.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Coroutines, Yield};

    #[test]
    fn what_waits_for_a_frame_goes_on_in_the_next_one_before_what_came_due_in_between() {
        let mut coroutines = Coroutines::default();
        coroutines.wait(Yield::WaitForSeconds(0.25), "late");
        coroutines.wait(Yield::Null, "next frame");
        coroutines.wait(Yield::WaitForEndOfFrame, "end");
        coroutines.wait(Yield::Null, "after it");
        assert_eq!(coroutines.due_after_the_updates(), [""; 0]);
        assert_eq!(coroutines.due_at_the_end_of_the_frame(), ["end"]);
        coroutines.begin_a_frame(0.25);
        assert_eq!(coroutines.due_after_the_updates(), ["next frame", "after it", "late"]);
    }
}
