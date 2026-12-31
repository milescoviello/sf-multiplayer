use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use sf_game::multiplayer_manager::elsewhere::AfterTheDownload;
use sf_game::workshop::{FileDownloaded, ItemDetails, ItemState, Items, QueryCompleted, Workshop};
use sf_game::{
    ItemDownloaded, LoaderRequest, LocalWorkshopWrapper, MapSelectionHandler, Visibility, WaitThenPerformAction,
    Waited, WorkshopMapsLoader,
};
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject, write_custom_level};

use crate::answers::Answers;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::{compare, hex, list, map_selection_handler as maps, yes};

const FIRST_MAP: u64 = 1_000_001;
const APP_ID: u32 = 674_940;

#[derive(Default)]
struct Shop {
    states: HashMap<u64, u32>,
    subscribed: Vec<u64>,
    results: Vec<ItemDetails>,
    refuses: bool,
    is_initialized: bool,
    said: Vec<String>,
}

impl Items for Shop {
    fn item_state(&self, item: u64) -> ItemState {
        ItemState(self.states.get(&item).copied().unwrap_or(0))
    }

    fn download_item(&mut self, item: u64, high_priority: bool) -> bool {
        self.said.push(format!("downloads {item} {}", yes(high_priority)));
        !self.refuses
    }
}

impl Workshop for Shop {
    fn is_initialized(&self) -> bool {
        self.is_initialized
    }

    fn app_id(&self) -> u32 {
        APP_ID
    }

    fn subscribed_items(&self) -> Vec<u64> {
        self.subscribed.clone()
    }

    fn subscribe_item(&mut self, item: u64) {
        self.said.push(format!("subscribes to {item}"));
    }

    fn unsubscribe_item(&mut self, item: u64) {
        self.said.push(format!("unsubscribes from {item}"));
    }

    fn query_details(&mut self, items: &[u64]) {
        self.said.push(format!("asks about {}", list(items)));
    }

    fn query_result(&mut self, _: u64, index: u32) -> Option<ItemDetails> {
        self.results.get(index as usize).filter(|details| details.publish_id != 0).cloned()
    }

    fn download_file(&mut self, file: u64, priority: u32) {
        self.said.push(format!("loads {file} {priority}"));
    }

    fn read_file(&mut self, file: u64, size_in_bytes: usize) -> Vec<u8> {
        (0..size_in_bytes).map(|index| (file as usize + index) as u8).collect()
    }
}

struct Scene {
    root: PathBuf,
    shop: Shop,
    loader: WorkshopMapsLoader,
    maps: Option<MapSelectionHandler>,
    seconds_ahead_of_utc: i32,
    is_showing_loading_screen: bool,
}

type Tried = Result<(), std::io::Error>;

fn map(dice: &mut Dice) -> u64 {
    FIRST_MAP + u64::from(dice.roll(6))
}

fn share(dice: &mut Dice) -> f32 {
    dice.roll(100) as f32 / 8.0
}

fn level(dice: &mut Dice) -> CustomLevel {
    let spawn_points = (0..4).map(|_| [share(dice), share(dice)]).collect();
    let objects = dice.some(0, 3, |dice, index| SaveableLevelObject {
        position: [share(dice), 0.0],
        rotation: [0.0; 2],
        scale: [share(dice), 0.0],
        object_id: format!("block {index}"),
        has_mirror_object: false,
        props_seed: dice.roll(99) as i32,
        network_id: -1,
    });
    let weapons = dice.some(0, 2, |dice, index| SaveableWeaponObject {
        position: [0.0, share(dice)],
        weapon_index: index as i32,
        has_mirror_object: false,
        network_id: -1,
    });
    let map_size = if dice.chance() { 0.0 } else { share(dice) };
    CustomLevel { spawn_points, objects, weapons, map_size, theme: dice.roll(4) as i32, version: Some("1".into()) }
}

fn furnish(folder: &Path, is_from_the_shop: bool, dice: &mut Dice) -> Tried {
    fs::create_dir_all(folder)?;
    if is_from_the_shop && dice.one_in(5) {
        fs::write(folder.join("A.txt"), [1, 2, 3])?;
    }
    match dice.roll(5) {
        0 => fs::write(folder.join("Level.bin"), [0, 1, 0, 0, 0])?,
        1 => {}
        _ => fs::write(folder.join("Level.bin"), write_custom_level(&level(dice)).expect("a level is written"))?,
    }
    if dice.chance() {
        fs::write(folder.join("ScreenShot.png"), dice.some(1, 5, |dice, _| dice.roll(256) as u8))?;
    }
    Ok(())
}

impl Scene {
    fn set_up(root: &Path, dice: &mut Dice, answers: &mut Answers) -> Result<Self, std::io::Error> {
        start(dice);
        if root.exists() {
            fs::remove_dir_all(root)?;
        }
        let (own, from_the_shop) = (root.join("own/CustomLevels"), root.join("Workshop/Content/674940"));
        for name in ["boat", "Arena", "temp", "x y", "zoo"] {
            if dice.chance() {
                furnish(&own.join(name), false, dice)?;
            }
        }
        let mut shop = Shop::default();
        for map in FIRST_MAP..FIRST_MAP + 6 {
            if dice.chance() {
                furnish(&from_the_shop.join(map.to_string()), true, dice)?;
            }
            shop.states.insert(map, dice.of(&[0, 1, 4, 5, 5, 8, 12, 13]));
        }
        if dice.one_in(6) {
            furnish(&from_the_shop.join("notes"), true, dice)?;
        }
        shop.subscribed = dice.some(0, 4, |dice, _| map(dice));
        shop.is_initialized = !dice.one_in(4);
        let seconds_ahead_of_utc = (dice.roll(25) as i32 - 12) * 3600;
        let maps = dice.one_in(3).then(|| maps::of_chance(dice, vec![]));
        let loader = WorkshopMapsLoader::awake(own, from_the_shop)?;
        let own =
            Self { root: root.to_owned(), shop, loader, maps, seconds_ahead_of_utc, is_showing_loading_screen: false };
        own.tell_the_local(&own.loader.all_local_levels, answers);
        Ok(own)
    }

    fn short(&self, path: &Path) -> String {
        path.strip_prefix(&self.root).expect("it lies in the root").to_string_lossy().into_owned()
    }

    fn tell_the_local(&self, levels: &[LocalWorkshopWrapper], answers: &mut Answers) {
        for own in levels {
            let picture = hex(own.image_data.as_deref().unwrap_or_default());
            answers.say(format_args!("{} {} {picture}", own.map_name, self.short(Path::new(&own.map_path))));
        }
    }

    fn tell(&mut self, answers: &mut Answers) {
        self.shop.said.drain(..).for_each(|words| answers.say(words));
        for request in self.loader.take_requests() {
            match request {
                LoaderRequest::StartLoading => self.is_showing_loading_screen = true,
                LoaderRequest::ChangeLoadingScreenText(text) => answers.say(format_args!("writes {text}")),
                LoaderRequest::StopLoading => {
                    self.is_showing_loading_screen = false;
                    answers.say("stops loading");
                }
                LoaderRequest::LoadThenFail(error) => answers.say(format_args!("fails with {error:?}")),
                LoaderRequest::CallBack(_) => answers.say("calls back"),
            }
        }
    }

    fn act(&mut self, dice: &mut Dice, answers: &mut Answers) -> Tried {
        let Self { shop, loader, .. } = self;
        let call_back = |dice: &mut Dice| (!dice.chance()).then_some(AfterTheDownload::LoadMap);
        match dice.roll(18) {
            0 => {
                let ids: Vec<u64> = loader.load_all_workshop_maps(shop)?.iter().map(|own| own.publish_id).collect();
                self.tell(answers);
                answers.say(list(ids));
            }
            1 => {
                for own in loader.get_all_workshop_maps()? {
                    answers.say(format_args!("{} {}", self.short(&own.path), own.map_id));
                }
            }
            2..=4 => {
                let is_silent = dice.one_in(3);
                let maps = dice.some(0, 3, |dice, _| map(dice));
                let needs = loader.new_map_cycle_loaded(&maps, call_back(dice), is_silent, shop);
                self.tell(answers);
                answers.say(yes(needs));
            }
            5 => {
                let map = map(dice);
                let call_back = call_back(dice);
                let needs = loader.check_new_workshop_maps(map, call_back, dice.chance(), shop);
                self.tell(answers);
                answers.say(yes(needs));
            }
            6..=9 => {
                let app_id = if dice.one_in(9) { 1 } else { APP_ID };
                loader.on_item_downloaded(ItemDownloaded { app_id, item: map(dice), is_ok: !dice.one_in(7) }, shop);
            }
            10 | 11 => self.complete_a_query(dice),
            12 => {
                let levels = loader.load_all_local_custom_levels()?;
                self.tell_the_local(&levels, answers);
            }
            13 => {
                let folders = loader.load_all_local_maps()?;
                answers.say(list(folders.iter().map(|folder| self.short(folder))));
            }
            14 => {
                let paths = ["boat", "boat/Level.bin", "Arena/Level.bin", "zoo", "nowhere"];
                let path = self.root.join("own/CustomLevels").join(dice.of(&paths));
                tell_the_level(WorkshopMapsLoader::get_workshop_map_on_disk(&path)?, answers);
            }
            15 => tell_the_level(loader.get_workshop_map_on_disk_with_id(map(dice))?, answers),
            16 => self.subscribe(dice, answers),
            _ => self.wait(dice, answers),
        }
        Ok(())
    }

    fn complete_a_query(&mut self, dice: &mut Dice) {
        self.shop.results = dice.some(0, 4, |dice, index| ItemDetails {
            publish_id: match (dice.one_in(8), index) {
                (true, _) => 0,
                _ if dice.chance() => map(dice),
                _ => 8_000_000 + u64::from(index),
            },
            title: if dice.one_in(6) { String::new() } else { format!("map {index}") },
            description: format!("it is {index}"),
            owner: dice.roll(1000).into(),
            created_in_unix_seconds: dice.roll(40_000) * 100_000 + dice.roll(86_400),
            visibility: dice.of(&[Visibility::Public, Visibility::FriendsOnly, Visibility::Private]),
            preview_file: dice.roll(1000).into(),
        });
        let query = QueryCompleted { handle: 3, is_ok: !dice.one_in(7), results: self.shop.results.len() as u32 };
        let query = (!dice.one_in(9)).then_some(query);
        let ahead = self.seconds_ahead_of_utc;
        self.loader.on_steam_ugc_query_completed(query, ahead, self.maps.as_mut(), &mut self.shop);
    }

    fn subscribe(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let hears = |count: usize, what: &str, answers: &mut Answers| (0..count).for_each(|_| answers.say(what));
        match dice.roll(5) {
            0 => WorkshopMapsLoader::subscribe_to_item(map(dice), &mut self.shop),
            1 => self.loader.add_on_subscribded_action(),
            2 => hears(self.loader.on_subscribed(), "hears it is subscribed", answers),
            3 => {
                dice.roll(3);
                self.loader.delete_workshop_map(7_000_000_001, &mut self.shop);
            }
            _ => hears(self.loader.on_un_subscribed(), "hears it is unsubscribed", answers),
        }
    }

    fn wait(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let mut waiting = WaitThenPerformAction::new(dice.roll(9) as f32 / 2.0);
        while waiting.move_next(&mut self.loader) == Waited::ASecondMore {
            self.tell(answers);
            answers.say("waits 3f800000");
        }
        self.tell(answers);
        answers.say("performs");
    }

    fn tell_the_loaded(&mut self, dice: &mut Dice, answers: &mut Answers) {
        for own in &mut self.loader.loaded_custom_levels {
            let is_ok = !dice.one_in(4);
            let file = FileDownloaded { is_ok, file: dice.roll(200).into(), size_in_bytes: dice.roll(5) as usize };
            own.on_preview_image_downloaded((!dice.one_in(4)).then_some(file), &mut self.shop);
            let (day, id, author) = (&own.date_time, own.publish_id, own.author_id);
            let picture = hex(own.preview_file_data.as_deref().unwrap_or_default());
            let words = format!("{day} {id} {author} {}", own.visibility as i32);
            answers.say(format_args!("{} {} {words} {picture}", own.level_name, own.description));
        }
    }
}

fn tell_the_level(own: Option<CustomLevel>, answers: &mut Answers) {
    match own {
        Some(own) => answers.say(format_args!("{} {} {}", own.objects.len(), own.weapons.len(), own.theme)),
        None => answers.say("no level"),
    }
}

#[test]
fn maps_are_loaded_and_downloaded_as_in_the_game() {
    let root = std::env::temp_dir().join(format!("sf-workshop-{}", std::process::id()));
    compare("WorkshopMapsLoader", |dice, answers| {
        let mut own = Scene::set_up(&root, dice, answers).expect("the folders are made");
        let started = own.loader.start(&mut own.shop);
        own.tell(answers);
        assert!(started.is_ok());
        for _ in 0..14 {
            own.shop.refuses = dice.one_in(6);
            let tried = own.act(dice, answers);
            own.tell(answers);
            if tried.is_err() {
                answers.ask("acts", None);
            }
            let loader = &own.loader;
            let states =
                [loader.is_downloading, loader.last_map_needed_downloading, own.is_showing_loading_screen].map(yes);
            answers.say(states.join(" "));
        }
        own.tell_the_loaded(dice, answers);
        if let Some(maps) = &own.maps {
            let has = ["8000000", "8000001"].map(|map| yes(maps.find_single_map_by_index(map).is_some()));
            answers.say(has.join(" "));
        }
    });
    fs::remove_dir_all(root).expect("the folders are ours");
}
