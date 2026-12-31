pub const USUAL_MAP_SIZE: f32 = 10.0;
const NARROWEST: f32 = 1.78;
const DRAG: f32 = 0.5;
const SPRING: f32 = 0.2;

#[derive(Clone, Copy, Debug)]
pub struct AspectFix {
    pub scale: bool,
    map_size: f32,
    current_map_size: f32,
    map_size_velocity: f32,
    zoom: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EditorsMapSize {
    pub map_size: f32,
    pub is_play_testing: bool,
}

impl Default for AspectFix {
    fn default() -> Self {
        Self { scale: false, map_size: USUAL_MAP_SIZE, current_map_size: 20.0, map_size_velocity: 0.0, zoom: 1.0 }
    }
}

impl AspectFix {
    pub fn set_map_size(&mut self, map_size: f32) {
        self.map_size = map_size;
    }

    pub fn update_size(&mut self, editor: Option<EditorsMapSize>, screen: [i32; 2], aspect_of_the_camera: f32) -> f32 {
        self.fixed_update(editor);
        self.orthographic_size(screen, aspect_of_the_camera)
    }

    pub fn fixed_update(&mut self, editor: Option<EditorsMapSize>) {
        self.zoom = match editor {
            Some(editor) if editor.is_play_testing || self.scale => editor.map_size / USUAL_MAP_SIZE,
            Some(_) => 1.0,
            None => self.spring(),
        };
    }

    pub fn map_size(&self) -> f32 {
        self.map_size
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn orthographic_size(&self, screen: [i32; 2], aspect_of_the_camera: f32) -> f32 {
        let [width, height] = screen.map(|side| f64::from(side as f32));
        let aspect = ((width / height) as f32).max(NARROWEST);
        let [aspect, own, zoom] = [aspect, aspect_of_the_camera, self.zoom].map(f64::from);
        (aspect * f64::from(USUAL_MAP_SIZE) / own * zoom) as f32
    }

    fn spring(&mut self) -> f32 {
        let [size, current, velocity] = [self.map_size, self.current_map_size, self.map_size_velocity].map(f64::from);
        let pulled = (velocity + (size - current) * f64::from(SPRING)) as f32;
        self.map_size_velocity = (f64::from(pulled) * f64::from(DRAG)) as f32;
        self.current_map_size += self.map_size_velocity;
        self.current_map_size / USUAL_MAP_SIZE
    }
}
