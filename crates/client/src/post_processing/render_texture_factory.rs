use crate::render::{Gpu, SCENE_FORMAT};

#[derive(Default)]
pub struct RenderTextureFactory {
    temporary: Vec<wgpu::Texture>,
    released: Vec<wgpu::Texture>,
}

impl RenderTextureFactory {
    pub fn get(&mut self, gpu: &Gpu, size: [u32; 2]) -> wgpu::Texture {
        let fitting = self.released.iter().position(|texture| [texture.width(), texture.height()] == size);
        let texture =
            fitting.map_or_else(|| gpu.target(size, SCENE_FORMAT), |fitting| self.released.swap_remove(fitting));
        self.temporary.push(texture.clone());
        texture
    }

    pub fn release_all(&mut self) {
        self.released = std::mem::take(&mut self.temporary);
    }
}
