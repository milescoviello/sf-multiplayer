#[derive(Clone, Copy)]
pub enum Yield {
    Null,
    WaitForSeconds(f32),
    WaitForEndOfFrame,
}

#[derive(Clone, Debug)]
enum Until {
    AfterTheUpdates,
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
            Yield::Null => Until::AfterTheUpdates,
            Yield::WaitForSeconds(seconds) => Until::Time(self.time + f64::from(seconds)),
            Yield::WaitForEndOfFrame => Until::EndOfFrame,
        };
        self.waiting.push((until, routine));
    }

    pub fn due_after_the_updates(&mut self) -> Vec<R> {
        let time = self.time;
        self.take(|until| match until {
            Until::AfterTheUpdates => true,
            Until::Time(due) => *due <= time,
            Until::EndOfFrame => false,
        })
    }

    pub fn due_at_the_end_of_the_frame(&mut self) -> Vec<R> {
        self.take(|until| matches!(until, Until::EndOfFrame))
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

    fn take(&mut self, is_due: impl Fn(&Until) -> bool) -> Vec<R> {
        self.waiting.extract_if(.., |(until, _)| is_due(until)).map(|(_, routine)| routine).collect()
    }
}
