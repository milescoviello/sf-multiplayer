use crate::input::Input;
use crate::scene::{Scene, Thing};

#[derive(Clone, Copy, Debug)]
pub struct InterfaceManager {
    ui_parent: Thing,
}

impl InterfaceManager {
    pub fn awake(ui_parent: Thing, scene: &mut impl Scene) -> Self {
        scene.set_time_scale(1.0);
        Self { ui_parent }
    }

    pub fn is_outside_of_editor_area(input: &impl Input, scene: &impl Scene) -> bool {
        let at = scene.screen_to_viewport_point(input.mouse_position());
        at.x < 0.0 || at.y < 0.0
    }

    pub fn hide_all_ui(&self, scene: &mut impl Scene) {
        scene.set_active(self.ui_parent, false);
    }

    pub fn show_all_ui(&self, scene: &mut impl Scene) {
        scene.set_active(self.ui_parent, true);
    }
}
