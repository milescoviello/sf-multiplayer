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
pub struct Coroutines<R> {
    waiting: Vec<(Until, R)>,
    time: f64,
}

impl<R> Default for Coroutines<R> {
    fn default() -> Self {
        Self { waiting: Vec::new(), time: 0.0 }
    }
}

impl<R> Coroutines<R> {
    pub fn pass(&mut self, seconds: f32) {
        self.time += f64::from(seconds);
    }

    pub fn wait(&mut self, what: Yield, routine: R) {
        let until = match what {
            Yield::Null => Until::Time(self.time),
            Yield::WaitForSeconds(seconds) => Until::Time(self.time + f64::from(seconds)),
            Yield::WaitForEndOfFrame => Until::EndOfFrame,
        };
        self.waiting.push((until, routine));
    }

    pub fn due_after_the_updates(&mut self) -> Vec<R> {
        let time = self.time;
        let mut due: Vec<(f64, R)> = Vec::new();
        let is_due = |(until, _): &mut (Until, R)| matches!(until, Until::Time(due) if *due <= time);
        for (until, routine) in self.waiting.extract_if(.., is_due) {
            if let Until::Time(at) = until {
                due.push((at, routine));
            }
        }
        due.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        due.into_iter().map(|(_, routine)| routine).collect()
    }

    pub fn due_at_the_end_of_the_frame(&mut self) -> Vec<R> {
        let is_due = |(until, _): &mut (Until, R)| matches!(until, Until::EndOfFrame);
        self.waiting.extract_if(.., is_due).map(|(_, routine)| routine).collect()
    }

    pub fn wait_for_the_end_of_the_frame(&self) -> bool {
        self.waiting.iter().any(|(until, _)| matches!(until, Until::EndOfFrame))
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn stop_all(&mut self) {
        self.waiting.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Coroutines, Yield};

    #[test]
    fn what_waits_for_a_frame_goes_before_what_came_due_in_between() {
        let mut coroutines = Coroutines::default();
        coroutines.wait(Yield::WaitForSeconds(0.25), "late");
        coroutines.wait(Yield::Null, "next frame");
        coroutines.wait(Yield::WaitForEndOfFrame, "end");
        coroutines.wait(Yield::Null, "after it");
        coroutines.pass(0.25);
        assert_eq!(coroutines.due_after_the_updates(), ["next frame", "after it", "late"]);
        assert_eq!(coroutines.due_at_the_end_of_the_frame(), ["end"]);
        assert!(coroutines.is_empty());
    }
}
