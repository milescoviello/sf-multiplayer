use crate::dialouge_panel_ui::{Choice, Deed};
use crate::editor::{Done, Editor, Engine};
use crate::editor_ui_base::{EditorUIBase, WindowOpen};
use crate::input::Input;
use crate::publishing::Steam;
use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackToTheGame {
    pub is_paused: bool,
    pub manager_time: f32,
    pub pause_time: f32,
    pub has_played: bool,
    pub scene: &'static str,
}

const BACK_TO_THE_GAME: BackToTheGame =
    BackToTheGame { is_paused: false, manager_time: 1.0, pause_time: 1.0, has_played: true, scene: "MainScene" };

#[derive(Clone, Debug, Default)]
pub struct EditorSystemUI {
    base: EditorUIBase,
}

impl EditorSystemUI {
    pub fn click_quit(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        let can_use_mouse = editor.managers.inputs.can_use_mouse();
        if editor.system_ui.base.validate(WindowOpen::None, can_use_mouse) {
            return Self::on_quit_clicked(editor, engine);
        }
        Ok(())
    }

    fn on_quit_clicked(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        if !editor.load_save.has_been_touched() {
            return editor.carry_out(Deed::Quit, engine);
        }
        let choice = Choice {
            message: "Do You Want To Quit The Editor? Unsaved progress will be lost".into(),
            yes: Some((Deed::Quit, "Yes")),
            no: Some((Deed::Nothing, "No")),
            cancel: None,
        };
        editor.give_choice(choice, engine.scene);
        Ok(())
    }

    pub fn quit(editor: &mut Editor, scene: &mut impl Scene) {
        scene.pause_sounds(false);
        editor.creator.destruct(&mut editor.managers);
        scene.set_time_scale(1.0);
        scene.go_back_to_the_game(BACK_TO_THE_GAME);
    }
}
