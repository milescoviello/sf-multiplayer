use super::drawing::{Call, Drawing, NO_COLOR, PictureFormat, Shape, Texture, Value, WHITE};

const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];

#[derive(Clone, Copy, Debug, Default)]
pub struct GraphicsUtils {
    white_texture: Option<Texture>,
    has_quad: bool,
    is_quad_doomed: bool,
}

impl GraphicsUtils {
    pub fn white_texture(&mut self, drawing: &mut Drawing) -> Texture {
        *self.white_texture.get_or_insert_with(|| {
            let texture = drawing.new_picture([1, 1], PictureFormat::Argb32);
            drawing.say(Call::PaintsOne(texture, [0, 0], WHITE));
            drawing.say(Call::Applies(texture, true));
            texture
        })
    }

    pub fn make_the_quad(&mut self, drawing: &mut Drawing) {
        if std::mem::replace(&mut self.has_quad, true) {
            return;
        }
        let points = vec![[-1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, 1.0, 0.0]];
        let places = vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]];
        let triangles = Shape::Triangles(vec![0, 1, 2, 1, 0, 3]);
        let shape =
            [Shape::Made, Shape::Points(points), Shape::Places(places), triangles, Shape::Normals, Shape::Bounds];
        drawing.calls.extend(shape.map(Call::Shape));
    }

    pub fn dispose(&mut self) {
        self.is_quad_doomed = true;
    }

    pub fn end_of_frame(&mut self) {
        self.has_quad &= !std::mem::take(&mut self.is_quad_doomed);
    }
}

pub fn supports_dx11(drawing: &Drawing) -> bool {
    const DX11: i32 = 50;
    drawing.card.shader_level >= DX11 && drawing.card.supports_compute_shaders
}

pub fn blit(drawing: &mut Drawing, material: &'static str, pass: i32) {
    drawing.say(Call::PushesMatrix);
    drawing.say(Call::LooksFlat);
    draw_the_corners(drawing, material, pass);
}

fn draw_the_corners(drawing: &mut Drawing, material: &'static str, pass: i32) {
    drawing.say(Call::UsesPass(material, pass));
    drawing.say(Call::BeginsStrip);
    drawing.calls.extend(CORNERS.map(Call::Corner));
    drawing.say(Call::Ends);
    drawing.say(Call::PopsMatrix);
}

pub fn clear_and_blit(
    drawing: &mut Drawing,
    source: Option<Texture>,
    destination: Option<Texture>,
    (material, pass): (&'static str, i32),
    clears_the_color: bool,
) {
    let before = drawing.draw_into(destination);
    drawing.say(Call::Cleans(clears_the_color, NO_COLOR));
    drawing.say(Call::PushesMatrix);
    drawing.say(Call::LooksFlat);
    drawing.set(material, "_MainTex", Value::Texture(source));
    draw_the_corners(drawing, material, pass);
    drawing.draw_into(before);
}
