use sf_physics::math::Vec3;

#[derive(Clone, Debug, Default)]
pub struct PlayParticles {
    pub parts: Vec<usize>,
    pub position: Vec3,
}

impl PlayParticles {
    pub fn move_and_go(&mut self, position: Vec3) -> &[usize] {
        self.position = position;
        self.go()
    }

    pub fn go(&self) -> &[usize] {
        &self.parts
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayParticlesFromAnimation<Event> {
    pub event1: Event,
    pub event2: Event,
}

impl<Event> PlayParticlesFromAnimation<Event> {
    pub fn play1(&self) -> &Event {
        &self.event1
    }

    pub fn play2(&self) -> &Event {
        &self.event2
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetFree {
    pub part: usize,
    pub removed_after_seconds: f32,
}

pub struct SetParticlesFree;

impl SetParticlesFree {
    pub fn go(removes_itself: &[bool]) -> Vec<SetFree> {
        const REMOVED_AFTER: f32 = 5.0;
        let stays = removes_itself.iter().enumerate().filter(|(_, removes_itself)| !**removes_itself);
        stays.map(|(part, _)| SetFree { part, removed_after_seconds: REMOVED_AFTER }).collect()
    }
}
