use crate::error::EditorError;
use crate::frame::Frame;
use crate::input::Input;
use crate::level_creator::LevelCreator;
use crate::scene::Scene;

#[derive(Clone, Debug, Default)]
pub struct EditorToolsUI {
    pub mirror: bool,
    pub snap: bool,
    pub mirror_rotation: bool,
    pub audio: bool,
    pub mirror_rotation_is_interactable: bool,
}

type Done = Result<(), EditorError>;

impl EditorToolsUI {
    pub fn awake(&mut self) {
        self.mirror_rotation_is_interactable = self.mirror;
    }

    pub fn on_audio_value_changed(is_on: bool, scene: &mut impl Scene) {
        scene.pause_sounds(!is_on);
    }

    pub fn on_snap_value_changed(
        is_on: bool,
        creator: &mut LevelCreator,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Done {
        let actions = frame.managers.tools.set_new_snap_state(is_on, frame.scene);
        creator.hear(actions, frame)
    }

    pub fn on_mirror_value_changed(
        is_on: bool,
        creator: &mut LevelCreator,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Done {
        let actions = frame.managers.tools.set_new_mirror_state(is_on, frame.scene);
        creator.hear(actions, frame)?;
        let own = &mut frame.managers.tools_ui;
        own.mirror_rotation_is_interactable = own.mirror;
        Ok(())
    }

    pub fn on_mirror_rotation_value_changed(is_on: bool, frame: &mut Frame<'_, impl Scene, impl Input>) {
        frame.managers.tools.set_new_mirror_rotation_state(is_on);
    }

    pub fn toggle_mirror(creator: &mut LevelCreator, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let own = &mut frame.managers.tools_ui;
        own.mirror = !own.mirror;
        Self::on_mirror_value_changed(own.mirror, creator, frame)
    }

    pub fn toggle_snap(creator: &mut LevelCreator, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let own = &mut frame.managers.tools_ui;
        own.snap = !own.snap;
        Self::on_snap_value_changed(own.snap, creator, frame)
    }

    pub fn toggle_mirror_rotation(creator: &mut LevelCreator, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let own = &frame.managers.tools_ui;
        if !own.mirror && !own.mirror_rotation {
            Self::toggle_mirror(creator, frame)?;
        }
        let own = &mut frame.managers.tools_ui;
        own.mirror_rotation = !own.mirror_rotation;
        Self::on_mirror_rotation_value_changed(own.mirror_rotation, frame);
        Ok(())
    }
}
