use crate::render::{Gpu, SCENE_FORMAT, Target};

#[derive(Default)]
pub struct RenderTextureFactory {
    temporary: Vec<Target>,
    released: Vec<Target>,
}

impl RenderTextureFactory {
    pub fn get(&mut self, gpu: &Gpu, size: [u32; 2]) -> Target {
        let fitting = self.released.iter().position(|target| target.size() == size);
        let target =
            fitting.map_or_else(|| Target::new(gpu, size, SCENE_FORMAT), |fitting| self.released.remove(fitting));
        self.temporary.push(target.clone());
        target
    }

    pub fn release_all(&mut self) {
        self.released = std::mem::take(&mut self.temporary);
    }

    pub fn forget_all(&mut self) {
        *self = Self::default();
    }
}
