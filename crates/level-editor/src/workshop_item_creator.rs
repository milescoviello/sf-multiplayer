use sf_runtime::single_to_string;

use crate::dialouge_panel_ui::{Choice, Deed};
use crate::editor::{Done, Editor, Engine};
use crate::error::EditorError;
use crate::input::Input;
use crate::publishing::Steam;
use crate::scene::{Level, Scene};

const LEGAL_AGREEMENT: &str = "steam://url/CommunityFilePage/674940";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToUpload {
    pub path: String,
    pub level_name: String,
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterTheUpdate {
    OfferTheSteamPage,
    ForgetTheFolder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemCreated<'a> {
    pub result: &'a str,
    pub item: u64,
    pub needs_to_accept_the_legal_agreement: bool,
}

pub const RESULT_OK: &str = "k_EResultOK";

#[derive(Clone, Debug, Default)]
pub struct WorkshopItemCreator {
    published_file_id: u64,
    on_create: Vec<ToUpload>,
    on_item_updated: Vec<AfterTheUpdate>,
}

impl WorkshopItemCreator {
    pub fn upload(&mut self, item: ToUpload, steam: &mut impl Steam, scene: &mut impl Scene) {
        let ToUpload { path, level_name, description } = &item;
        scene.info(format!("Uploading item: {path} Name: {level_name} Description: {description}"));
        Self::create_new_item(steam, scene);
        self.on_item_created_action(item);
    }

    pub fn create_new_item(steam: &mut impl Steam, scene: &mut impl Scene) {
        scene.info("Creating New Item...");
        steam.create_item();
    }

    pub fn update_item(
        &mut self,
        id: u64,
        item: &ToUpload,
        preview_image_path: Option<&str>,
        steam: &mut impl Steam,
        scene: &mut impl Scene,
    ) -> Done {
        let ToUpload { path, level_name, description } = item;
        self.published_file_id = id;
        let update = steam.start_item_update(id);
        steam.set_item_title(update, level_name);
        steam.set_item_description(update, description);
        steam.set_item_content(update, path);
        steam.set_item_preview(update, preview_image_path.ok_or(EditorError::Gone("picture of the level"))?);
        scene.info(format!("Updating Item: {id} Path: {path} LevelName: {level_name}"));
        steam.submit_item_update(update, "");
        self.on_item_updated_action(AfterTheUpdate::OfferTheSteamPage);
        Ok(())
    }

    pub fn on_item_created(
        created: Option<ItemCreated<'_>>,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let Some(created) = created else {
            engine.scene.log(Level::Error, "Bio failure".into());
            return Ok(());
        };
        if created.result == RESULT_OK {
            engine.scene.info("Item Created!");
            let own = &mut editor.item_creator;
            own.published_file_id = created.item;
            for item in own.on_create.clone() {
                let (id, preview) = (own.get_publish_file_id(), &editor.workshop_data.preview_image_path);
                own.update_item(id, &item, preview.as_deref(), engine.steam, engine.scene)?;
            }
        } else {
            let text = format!("There was an error creating a new workshop item: {}", created.result);
            engine.scene.log(Level::Error, text);
        }
        if created.needs_to_accept_the_legal_agreement {
            engine.steam.activate_game_overlay_to_web_page(LEGAL_AGREEMENT);
            engine.scene.info("User need to accept Steams Workshop legal agreement!");
        }
        Ok(())
    }

    pub fn on_submit_item_update_result(
        result: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        if result != RESULT_OK {
            engine.scene.log(Level::Error, format!("Updating item failed, Error: {result}"));
            editor.prompt(format!("Upload Error: {result}"), Deed::Nothing, engine.scene);
            return Ok(());
        }
        engine.scene.info("Item Successfully Updated!");
        for action in editor.item_creator.on_item_updated.clone() {
            match action {
                AfterTheUpdate::OfferTheSteamPage => Self::offer_the_steam_page(editor, engine),
                AfterTheUpdate::ForgetTheFolder => editor.forget_the_published_folder(engine)?,
            }
        }
        Ok(())
    }

    fn offer_the_steam_page(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) {
        let item = editor.item_creator.published_file_id;
        editor.workshop_data.published_file_id = item;
        let page = format!("http://steamcommunity.com/sharedfiles/filedetails/?id={item}");
        let choice = Choice {
            message: "Upload Successful! Do you want to go to the steampage?".into(),
            yes: Some((Deed::OpenWebPage(page), "Yes")),
            no: Some((Deed::Nothing, "No")),
            cancel: None,
        };
        editor.give_choice(choice, engine.scene);
        Self::subscribe_to_item(item, engine.steam, engine.scene);
        editor.item_creator.reset();
    }

    pub fn on_item_downloaded(item: u64, result: &str, scene: &mut impl Scene) {
        let time = single_to_string(scene.unscaled_time());
        scene.info(format!("Download Result: For Item: {item} : {result} TIME: {time}"));
    }

    pub fn get_publish_file_id(&self) -> u64 {
        self.published_file_id
    }

    fn subscribe_to_item(item: u64, steam: &mut impl Steam, scene: &mut impl Scene) {
        let time = single_to_string(scene.unscaled_time());
        scene.info(format!("Subscribing and Downloading item: {item} TIme: {time}"));
        steam.subscribe_item(item);
        steam.download_item(item, true);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn on_item_created_action(&mut self, item: ToUpload) {
        self.on_create.push(item);
    }

    pub fn on_item_updated_action(&mut self, action: AfterTheUpdate) {
        self.on_item_updated.push(action);
    }
}
