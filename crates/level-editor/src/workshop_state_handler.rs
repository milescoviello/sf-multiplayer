use crate::editor::{Done, Editor, Engine};
use crate::editor_load_save::{EditorLoadSave, PLAYTEST};
use crate::input::Input;
use crate::publishing::Steam;
use crate::scene::Scene;

pub fn start_play_mode(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
    if editor.is_playtest_mode {
        return Ok(());
    }
    engine.scene.info("Entering Playmode!");
    editor.is_playtest_mode = true;
    editor.creator.on_play_test_started(engine.scene);
    editor.set_new_input_state(false, false, engine)?;
    EditorLoadSave::save_level(PLAYTEST, false, editor, engine)?;
    EditorLoadSave::load_level(PLAYTEST, None, editor, engine)?;
    editor.interface.hide_all_ui(engine.scene);
    editor.camera.fill_screen(engine.scene);
    editor.play_the_level(engine.scene)?;
    editor.show_the_map_size(false, engine.scene);
    Ok(())
}

pub fn exit_play_mode(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
    if !editor.is_playtest_mode {
        return Ok(());
    }
    engine.scene.info("Exiting Playmode!");
    editor.interface.show_all_ui(engine.scene);
    editor.camera.back_to_editor_mode(engine.scene);
    EditorLoadSave::load_level(PLAYTEST, None, editor, engine)?;
    editor.load_save.delete_level(PLAYTEST, engine.scene)?;
    editor.populate_level(engine)?;
    editor.end_the_play_test(engine);
    editor.is_playtest_mode = false;
    editor.set_new_input_state(true, true, engine)?;
    editor.show_the_map_size(true, engine.scene);
    Ok(())
}
