use crate::editor::{Done, Editor, Engine};
use crate::editor_ui_base::{EditorUIBase, WindowOpen};
use crate::input::Input;
use crate::level_editor_input_manager::LevelEditorInputManager;
use crate::publishing::Steam;
use crate::scene::Scene;
use crate::workshop_state_handler;

#[derive(Clone, Debug, Default)]
pub struct PlaytestingUI {
    base: EditorUIBase,
}

impl PlaytestingUI {
    pub fn click(&mut self, editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        if self.base.validate(WindowOpen::None, editor.managers.inputs.can_use_mouse()) {
            return Self::on_play_testing_button_pressed(editor, engine);
        }
        Ok(())
    }

    pub fn update(&mut self, editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        if LevelEditorInputManager::did_press_escape(engine.input) {
            workshop_state_handler::exit_play_mode(editor, engine)?;
        }
        let inputs = &editor.managers.inputs;
        if inputs.did_press_space(engine.input) && self.base.validate(WindowOpen::None, inputs.can_use_mouse()) {
            workshop_state_handler::start_play_mode(editor, engine)?;
        }
        Ok(())
    }

    pub fn on_play_testing_button_pressed(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Playtesting pressed!");
        workshop_state_handler::start_play_mode(editor, engine)
    }
}
