#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllNotFound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InitializedTwice;

const INVALID_APP: u32 = 0;
const WRONG_PACK_SIZE: &str = "[Steamworks.NET] Packsize Test returned false, the wrong version of Steamworks.NET \
                               is being run in this platform.";
const NO_DLL: &str = "[Steamworks.NET] Could not load [lib]steam_api.dll/so/dylib. It's likely not in the correct \
                      location. Refer to the README for more details.";
const INIT_FAILED: &str = "[Steamworks.NET] SteamAPI_Init() failed. Refer to Valve's documentation or the comment \
                           above this line for more information.";

pub trait SteamApi {
    fn test_the_pack_size(&mut self) -> bool;
    fn restart_app_if_necessary(&mut self, app: u32) -> Result<bool, DllNotFound>;
    fn init(&mut self) -> bool;
    fn shutdown(&mut self);
    fn run_callbacks(&mut self);
    fn set_warning_message_hook(&mut self);
    fn quit(&mut self);
    fn destroy(&mut self, manager: SteamManagerId);
    fn log_exception(&mut self, text: &str);
    fn log_error(&mut self, text: &str);
    fn log_warning(&mut self, text: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteamManagerId(u32);

#[derive(Clone, Copy, Debug)]
pub struct SteamManager {
    pub id: SteamManagerId,
    pub is_initialized: bool,
    has_the_hook: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SteamManagers {
    pub all: Vec<SteamManager>,
    instance: Option<SteamManagerId>,
    ever_initialized: bool,
    next: u32,
}

impl SteamManagers {
    fn get(&mut self, id: SteamManagerId) -> Option<&mut SteamManager> {
        self.all.iter_mut().find(|own| own.id == id)
    }

    pub fn has_an_instance(&self) -> bool {
        self.instance.is_some()
    }

    fn get_instance(&mut self, steam: &mut impl SteamApi) -> SteamManagerId {
        self.instance.unwrap_or_else(|| self.add(steam))
    }

    pub fn get_initialized(&mut self, steam: &mut impl SteamApi) -> bool {
        let instance = self.get_instance(steam);
        self.get(instance).is_some_and(|own| own.is_initialized)
    }

    pub fn add(&mut self, steam: &mut impl SteamApi) -> SteamManagerId {
        let id = SteamManagerId(self.next);
        self.next += 1;
        self.all.push(SteamManager { id, is_initialized: false, has_the_hook: false });
        match self.awake(id, steam) {
            Ok(()) => self.on_enable(id, steam),
            Err(InitializedTwice) => steam.log_exception("Tried to Initialize the SteamAPI twice in one session!"),
        }
        id
    }

    fn awake(&mut self, id: SteamManagerId, steam: &mut impl SteamApi) -> Result<(), InitializedTwice> {
        if self.instance.is_some() {
            steam.destroy(id);
            return Ok(());
        }
        self.instance = Some(id);
        if self.ever_initialized {
            return Err(InitializedTwice);
        }
        if !steam.test_the_pack_size() {
            steam.log_error(WRONG_PACK_SIZE);
        }
        match steam.restart_app_if_necessary(INVALID_APP) {
            Ok(false) => {}
            Ok(true) => {
                steam.quit();
                return Ok(());
            }
            Err(DllNotFound) => {
                steam.log_error(NO_DLL);
                steam.quit();
                return Ok(());
            }
        }
        let is_initialized = steam.init();
        if is_initialized {
            self.ever_initialized = true;
        } else {
            steam.log_error(INIT_FAILED);
        }
        self.get(id).into_iter().for_each(|own| own.is_initialized = is_initialized);
        Ok(())
    }

    pub fn on_enable(&mut self, id: SteamManagerId, steam: &mut impl SteamApi) {
        self.instance.get_or_insert(id);
        if let Some(own) = self.get(id).filter(|own| own.is_initialized && !own.has_the_hook) {
            own.has_the_hook = true;
            steam.set_warning_message_hook();
        }
    }

    pub fn on_destroy(&mut self, id: SteamManagerId, steam: &mut impl SteamApi) {
        let gone = self.all.iter().position(|own| own.id == id).map(|place| self.all.remove(place));
        if self.instance == Some(id) {
            self.instance = None;
            if gone.is_some_and(|own| own.is_initialized) {
                steam.shutdown();
            }
        }
    }
}

impl SteamManager {
    pub fn update(&self, steam: &mut impl SteamApi) {
        if self.is_initialized {
            steam.run_callbacks();
        }
    }
}

pub fn steam_api_debug_text_hook(debug_text: &str, steam: &mut impl SteamApi) {
    steam.log_warning(debug_text);
}
