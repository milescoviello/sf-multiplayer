use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::{fs, io};

use sf_maps::editor::{CustomLevel, read_custom_level};

use crate::map_selection_handler::MapSelectionHandler;
use crate::multiplayer_manager::elsewhere::{AfterTheDownload, ConnectionErrorType};
use crate::single_map_ui::LocalWorkshopWrapper;
use crate::workshop::{ItemState, Items, QueryCompleted, Workshop};
use crate::workshop_map_wrapper::{WorkshopMapWrapper, to_short_date_string};

const LEVEL_FILE: &str = "Level.bin";
const PICTURE_FILE: &str = "ScreenShot.png";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayableWorkshopLevel {
    pub path: PathBuf,
    pub map_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoaderRequest {
    StartLoading,
    ChangeLoadingScreenText(String),
    StopLoading,
    LoadThenFail(ConnectionErrorType),
    CallBack(AfterTheDownload),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemDownloaded {
    pub app_id: u32,
    pub item: u64,
    pub is_ok: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WorkshopMapsLoader {
    pub is_downloading: bool,
    pub last_map_needed_downloading: bool,
    pub loaded_custom_levels: Vec<WorkshopMapWrapper>,
    pub all_local_levels: Vec<LocalWorkshopWrapper>,
    pub workshop_path: PathBuf,
    local_save_path: PathBuf,
    registered_maps: Vec<u64>,
    total_registered_maps: usize,
    download_failed: bool,
    call_back: Option<AfterTheDownload>,
    wait_for_subscribed: usize,
    wait_for_unsubbed: usize,
    requests: Vec<LoaderRequest>,
}

#[derive(Clone, Copy, Debug)]
pub struct WaitThenPerformAction {
    seconds: i32,
    passed: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waited {
    ASecondMore,
    Enough,
}

fn directories_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    entries_in(folder, Path::is_dir)
}

/// Windows lists a folder in the order of the names without their case.
fn entries_in(folder: &Path, is_wanted: impl Fn(&Path) -> bool) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(folder)?.map(|entry| entry.map(|entry| entry.path()));
    let mut entries =
        entries.filter(|path| path.as_ref().map_or(true, |path| is_wanted(path))).collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|path| name_of(path).to_uppercase());
    Ok(entries)
}

/// The runtime of the game takes a file for a folder that holds only itself.
fn files_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    if folder.is_file() { Ok(vec![folder.to_owned()]) } else { entries_in(folder, Path::is_file) }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn id_of(folder: &Path) -> Option<u64> {
    name_of(folder).trim().parse().ok()
}

pub fn deserialize_level(file: &Path) -> Option<CustomLevel> {
    read_custom_level(&fs::read(file).ok()?).ok()
}

fn day_of_creation(file: &Path) -> io::Result<String> {
    let created = fs::metadata(file)?.created()?;
    let unix_seconds = created.duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_secs();
    Ok(to_short_date_string(unix_seconds.cast_signed()))
}

fn first_file_in(folder: &Path) -> io::Result<PathBuf> {
    let first = files_in(folder)?.into_iter().next();
    first.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no file lies in {}", folder.display())))
}

impl WorkshopMapsLoader {
    pub fn awake(local_save_path: PathBuf, workshop_path: PathBuf) -> io::Result<Self> {
        let mut own = Self { workshop_path, local_save_path, ..Self::default() };
        own.all_local_levels = own.load_all_local_custom_levels()?;
        fs::create_dir_all(&own.workshop_path)?;
        Ok(own)
    }

    pub fn of_the_levels_in(folder: PathBuf) -> io::Result<Self> {
        if folder.is_dir() { Self::awake(folder.clone(), folder) } else { Ok(Self::default()) }
    }

    pub fn start(&self, workshop: &mut impl Workshop) -> io::Result<()> {
        self.check_downloaded_items(workshop)?;
        Self::check_subscribed_items(workshop);
        Ok(())
    }

    pub fn take_requests(&mut self) -> Vec<LoaderRequest> {
        std::mem::take(&mut self.requests)
    }

    fn check_downloaded_items(&self, workshop: &mut impl Workshop) -> io::Result<()> {
        let folders = directories_in(&self.workshop_path)?;
        let items = folders.iter().filter_map(|folder| id_of(folder));
        let subscribed: Vec<u64> = items.filter(|item| Self::is_subbed_to_item(*item, workshop)).collect();
        workshop.query_details(&subscribed);
        Ok(())
    }

    fn is_subbed_to_item(item: u64, workshop: &impl Workshop) -> bool {
        workshop.item_state(item).has(ItemState::SUBSCRIBED)
    }

    fn check_subscribed_items(workshop: &mut impl Workshop) {
        for item in workshop.subscribed_items() {
            if [ItemState::NEEDS_UPDATE, ItemState::NONE].contains(&workshop.item_state(item)) {
                workshop.download_item(item, false);
            }
        }
    }

    pub fn subscribe_to_item(item: u64, workshop: &mut impl Workshop) {
        workshop.subscribe_item(item);
    }

    fn un_subscribe_to_item(item: u64, workshop: &mut impl Workshop) {
        workshop.unsubscribe_item(item);
    }

    pub fn get_all_workshop_maps(&self) -> io::Result<Vec<PlayableWorkshopLevel>> {
        let workshop = directories_in(&self.workshop_path)?;
        let local = directories_in(&self.local_save_path)?;
        let local = local.into_iter().map(|path| Ok(PlayableWorkshopLevel { path, map_id: u64::MAX }));
        let with_a_level = workshop.into_iter().filter(|folder| folder.join(LEVEL_FILE).is_file());
        let of_the_workshop = with_a_level.map(|path| {
            let no_id = || io::Error::new(io::ErrorKind::InvalidData, format!("{} has no number", path.display()));
            let map_id = id_of(&path).ok_or_else(no_id)?;
            Ok(PlayableWorkshopLevel { path, map_id })
        });
        local.chain(of_the_workshop).collect()
    }

    pub fn check_new_workshop_maps(
        &mut self,
        map: u64,
        call_back: Option<AfterTheDownload>,
        silent_download: bool,
        workshop: &mut impl Items,
    ) -> bool {
        self.new_map_cycle_loaded(&[map], call_back, silent_download, workshop)
    }

    pub fn new_map_cycle_loaded(
        &mut self,
        maps: &[u64],
        call_back: Option<AfterTheDownload>,
        silent_download: bool,
        workshop: &mut impl Items,
    ) -> bool {
        self.registered_maps.clear();
        self.last_map_needed_downloading = false;
        self.download_failed = false;
        for map in maps {
            let state = Self::get_item_state(*map, workshop);
            if state.has(ItemState::INSTALLED) && !state.has(ItemState::NEEDS_UPDATE) {
                continue;
            }
            self.last_map_needed_downloading = true;
            if workshop.download_item(*map, false) {
                self.is_downloading = true;
                self.register_map(*map);
            }
        }
        let needs_downloading = self.last_map_needed_downloading;
        self.call_back = call_back.filter(|_| needs_downloading);
        if needs_downloading && !silent_download {
            self.requests.push(LoaderRequest::StartLoading);
            self.tell_how_many_are_here();
        }
        needs_downloading
    }

    fn tell_how_many_are_here(&mut self) {
        let here = self.total_registered_maps as i32 - self.registered_maps.len() as i32;
        let text = format!("Downloading Custom Maps: {here}/{}", self.total_registered_maps);
        self.requests.push(LoaderRequest::ChangeLoadingScreenText(text));
    }

    fn register_map(&mut self, map: u64) {
        if !self.registered_maps.contains(&map) {
            self.registered_maps.push(map);
            self.total_registered_maps = self.registered_maps.len();
        }
    }

    fn check_map(&mut self, map: u64) {
        let Some(place) = self.registered_maps.iter().position(|own| *own == map) else { return };
        self.registered_maps.remove(place);
        self.tell_how_many_are_here();
        if !self.registered_maps.is_empty() {
            return;
        }
        self.is_downloading = false;
        if std::mem::take(&mut self.download_failed) {
            self.requests.push(LoaderRequest::LoadThenFail(ConnectionErrorType::DownloadFailure));
            return;
        }
        self.requests.push(LoaderRequest::StopLoading);
        self.requests.extend(self.call_back.map(LoaderRequest::CallBack));
    }

    fn get_item_state(map: u64, workshop: &impl Items) -> ItemState {
        workshop.item_state(map)
    }

    pub fn load_all_local_custom_levels(&self) -> io::Result<Vec<LocalWorkshopWrapper>> {
        let mut levels = vec![];
        for folder in self.load_all_local_maps()? {
            if deserialize_level(&folder.join(LEVEL_FILE)).is_none() {
                continue;
            }
            let picture = folder.join(PICTURE_FILE);
            levels.push(LocalWorkshopWrapper {
                map_name: name_of(&folder),
                map_path: folder.to_string_lossy().into_owned(),
                image_data: if picture.is_file() { Some(fs::read(picture)?) } else { None },
                created_on: day_of_creation(&folder.join(LEVEL_FILE))?,
            });
        }
        Ok(levels)
    }

    pub fn get_workshop_map_on_disk(folder: &Path) -> io::Result<Option<CustomLevel>> {
        Ok(deserialize_level(&first_file_in(folder)?))
    }

    pub fn get_workshop_map_on_disk_with_id(&self, map: u64) -> io::Result<Option<CustomLevel>> {
        let folders = directories_in(&self.workshop_path)?;
        let folder = folders.iter().find(|folder| name_of(folder) == map.to_string());
        folder.map_or(Ok(None), |folder| Self::get_workshop_map_on_disk(folder))
    }

    fn check_local_workshop_folder(&self) -> io::Result<()> {
        fs::create_dir_all(&self.local_save_path)
    }

    pub fn on_steam_ugc_query_completed(
        &mut self,
        query: Option<QueryCompleted>,
        seconds_ahead_of_utc: i32,
        maps: Option<&mut MapSelectionHandler>,
        workshop: &mut impl Workshop,
    ) {
        let Some(QueryCompleted { handle, is_ok: true, results }) = query else { return };
        self.loaded_custom_levels.clear();
        for index in 0..results {
            let Some(details) = workshop.query_result(handle, index) else { continue };
            if details.title.is_empty() {
                Self::un_subscribe_to_item(details.publish_id, workshop);
            } else {
                self.loaded_custom_levels.push(WorkshopMapWrapper::new(details, seconds_ahead_of_utc, workshop));
            }
        }
        if let Some(maps) = maps {
            maps.custom_maps_was_loaded(&self.loaded_custom_levels);
        }
    }

    pub fn on_item_downloaded(&mut self, downloaded: ItemDownloaded, workshop: &impl Workshop) {
        if downloaded.app_id != workshop.app_id() {
            return;
        }
        self.download_failed |= !downloaded.is_ok;
        if self.is_downloading {
            self.check_map(downloaded.item);
        }
    }

    pub fn add_on_subscribded_action(&mut self) {
        self.wait_for_subscribed += 1;
    }

    pub fn on_un_subscribed(&mut self) -> usize {
        std::mem::take(&mut self.wait_for_unsubbed)
    }

    pub fn on_subscribed(&mut self) -> usize {
        std::mem::take(&mut self.wait_for_subscribed)
    }

    pub fn load_all_local_maps(&self) -> io::Result<Vec<PathBuf>> {
        self.check_local_workshop_folder()?;
        directories_in(&self.local_save_path)
    }

    pub fn load_all_workshop_maps(&self, workshop: &mut impl Workshop) -> io::Result<Vec<&WorkshopMapWrapper>> {
        if !workshop.is_initialized() {
            return Ok(vec![]);
        }
        self.check_downloaded_items(workshop)?;
        let folders = directories_in(&self.workshop_path)?;
        let is_here = |item: &u64| {
            let state = workshop.item_state(*item);
            state.has(ItemState::INSTALLED) && state.has(ItemState::SUBSCRIBED)
        };
        let items = folders.iter().filter_map(|folder| id_of(folder)).filter(is_here);
        Ok(items.filter_map(|item| self.find_wrapper_with_id(item)).collect())
    }

    fn find_wrapper_with_id(&self, item: u64) -> Option<&WorkshopMapWrapper> {
        self.loaded_custom_levels.iter().find(|level| level.publish_id == item)
    }

    pub fn delete_workshop_map(&mut self, item: u64, workshop: &mut impl Workshop) {
        self.wait_for_unsubbed += 1;
        workshop.unsubscribe_item(item);
    }
}

impl WaitThenPerformAction {
    pub fn new(seconds: f32) -> Self {
        Self { seconds: seconds as i32, passed: None }
    }

    pub fn move_next(&mut self, loader: &mut WorkshopMapsLoader) -> Waited {
        if let Some(passed) = self.passed {
            let text = format!("Downloading Custom Maps: {passed}/{}", self.seconds);
            loader.requests.push(LoaderRequest::ChangeLoadingScreenText(text));
        }
        let next = self.passed.map_or(0, |passed| passed + 1);
        self.passed = Some(next);
        if next < self.seconds { Waited::ASecondMore } else { Waited::Enough }
    }
}
