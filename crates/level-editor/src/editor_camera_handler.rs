use crate::scene::{Scene, Thing};

#[derive(Clone, Copy, Debug)]
pub struct EditorCameraHandler {
    main_camera: Thing,
    start_rect: [f32; 2],
}

impl EditorCameraHandler {
    pub fn start(main_camera: Thing, scene: &impl Scene) -> Self {
        let [x, y, ..] = scene.view_of(main_camera);
        Self { main_camera, start_rect: [x, y] }
    }

    pub fn fill_screen(&self, scene: &mut impl Scene) {
        self.change_camera_view_port([0.0; 2], scene);
    }

    pub fn back_to_editor_mode(&self, scene: &mut impl Scene) {
        self.change_camera_view_port(self.start_rect, scene);
    }

    fn change_camera_view_port(&self, [x, y]: [f32; 2], scene: &mut impl Scene) {
        scene.set_view_of(self.main_camera, [x, y, 1.0, 1.0]);
    }
}
