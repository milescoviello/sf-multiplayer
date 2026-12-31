use std::collections::BTreeSet;

use super::drawing::{Drawing, Filter, Format, ReadWrite, Texture, Wrap};
use super::models::PostProcessingProfile;
use super::slots::Slots;

#[derive(Clone, Debug, Default)]
pub struct MaterialFactory {
    materials: BTreeSet<&'static str>,
}

impl MaterialFactory {
    pub fn get(&mut self, drawing: &mut Drawing, shader: &'static str) -> &'static str {
        if self.materials.insert(shader) {
            drawing.say(super::drawing::Call::MakesMaterial(shader));
        }
        shader
    }

    pub fn dispose(&mut self) {
        self.materials.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct RenderTextureFactory {
    temporary: Slots<Texture>,
}

impl RenderTextureFactory {
    pub fn get_like(&mut self, drawing: &mut Drawing, base: Texture) -> Texture {
        let base = *drawing.surface(base);
        self.get_with(drawing, base.size, base.depth, base.format, base.filter, base.wrap)
    }

    pub fn get(&mut self, drawing: &mut Drawing, size: [i32; 2], format: Format) -> Texture {
        self.get_with(drawing, size, 0, format, Filter::Bilinear, Wrap::Clamp)
    }

    fn get_with(
        &mut self,
        drawing: &mut Drawing,
        size: [i32; 2],
        depth: i32,
        format: Format,
        filter: Filter,
        wrap: Wrap,
    ) -> Texture {
        let texture = drawing.get_temporary(size, depth, format, ReadWrite::Default);
        drawing.set_filter(texture, filter);
        drawing.set_wrap(texture, wrap);
        self.temporary.insert(texture);
        texture
    }

    pub fn release(&mut self, drawing: &mut Drawing, texture: Texture) {
        self.temporary.remove(|own| *own == texture).expect("it was taken here");
        drawing.release_temporary(texture);
    }

    pub fn release_all(&mut self, drawing: &mut Drawing) {
        for texture in self.temporary.take_all() {
            drawing.release_temporary(texture);
        }
    }

    pub fn dispose(&mut self, drawing: &mut Drawing) {
        self.release_all(drawing);
    }
}

pub struct PostProcessingContext<'a> {
    pub drawing: &'a mut Drawing,
    pub profile: &'a mut PostProcessingProfile,
    pub material_factory: &'a mut MaterialFactory,
    pub render_texture_factory: &'a mut RenderTextureFactory,
    pub interrupted: &'a mut bool,
    pub time: Time,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Time {
    pub time: f32,
    pub realtime_since_startup: f32,
    pub frame_count: i32,
}

impl PostProcessingContext<'_> {
    pub fn is_g_buffer_available(&self) -> bool {
        self.drawing.camera.is_deferred
    }

    pub fn is_hdr(&self) -> bool {
        self.drawing.camera.is_hdr
    }

    pub fn default_format(&self) -> Format {
        if self.is_hdr() { Format::DefaultHdr } else { Format::Default }
    }

    pub fn width(&self) -> i32 {
        self.drawing.camera.size[0]
    }

    pub fn height(&self) -> i32 {
        self.drawing.camera.size[1]
    }

    pub fn size(&self) -> [i32; 2] {
        self.drawing.camera.size
    }

    pub fn show(&mut self, texture: Option<Texture>) {
        const MARGIN: f32 = 8.0;
        let Some(texture) = texture else { return };
        let left = f64::from(self.drawing.camera.rect[0]) * f64::from(self.drawing.screen[0] as f32);
        let [width, height] = self.drawing.size(texture).map(|side| side as f32);
        let place = [(left + f64::from(MARGIN)) as f32, MARGIN, width, height];
        self.drawing.say(super::drawing::Call::Shows(texture, place));
    }

    pub fn interrupt(&mut self) {
        *self.interrupted = true;
    }

    pub fn material(&mut self, shader: &'static str) -> &'static str {
        self.material_factory.get(self.drawing, shader)
    }

    pub fn get(&mut self, size: [i32; 2], format: Format) -> Texture {
        self.render_texture_factory.get(self.drawing, size, format)
    }

    pub fn release(&mut self, texture: Texture) {
        self.render_texture_factory.release(self.drawing, texture);
    }
}
