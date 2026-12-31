use std::collections::{BTreeMap, VecDeque};

const MILESTONES: &str = "milestones";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Number(i32),
    Text(String),
}

#[derive(Clone, Debug, Default)]
pub struct PlayerPrefs {
    kept: BTreeMap<String, Kept>,
    pub times_saved: usize,
}

impl PlayerPrefs {
    pub fn get_int(&self, name: &str) -> i32 {
        match self.kept.get(name) {
            Some(Kept::Number(number)) => *number,
            _ => 0,
        }
    }

    pub fn get_string(&self, name: &str) -> &str {
        match self.kept.get(name) {
            Some(Kept::Text(text)) => text,
            _ => "",
        }
    }

    pub fn has_key(&self, name: &str) -> bool {
        self.kept.contains_key(name)
    }

    pub fn set(&mut self, name: &str, value: Kept) {
        self.kept.insert(name.to_owned(), value);
    }

    pub fn delete_key(&mut self, name: &str) {
        self.kept.remove(name);
    }

    pub fn delete_all(&mut self) {
        self.kept.clear();
    }

    pub fn kept(&self) -> &BTreeMap<String, Kept> {
        &self.kept
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub milestone: String,
    save_player_prefs: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub response_code: i64,
    pub error: Option<String>,
    pub is_done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribution {
    pub license_key: String,
    pub send_first_run_event: bool,
    pub debug_mode: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Pending {
    milestones: VecDeque<String>,
}

impl Request {
    pub const HEADER: (&str, &str) = ("cache-control", "no-cache");
}

impl Default for Attribution {
    fn default() -> Self {
        Self { license_key: String::new(), send_first_run_event: true, debug_mode: true }
    }
}

impl Attribution {
    pub fn begin(&self, prefs: &PlayerPrefs) -> Pending {
        Pending { milestones: get_known_milestones(prefs).into() }
    }

    pub fn post_the_first_run(&self, prefs: &mut PlayerPrefs) -> Option<Request> {
        if self.send_first_run_event { self.send_milestone_form("firstrun", prefs) } else { None }
    }

    pub fn post_pending_milestones(&self, pending: &mut Pending, prefs: &mut PlayerPrefs) -> Option<Request> {
        while let Some(milestone) = pending.milestones.pop_front() {
            if prefs.get_int(&milestone) > 0 {
                return Some(self.request(milestone, false));
            }
        }
        prefs.times_saved += 1;
        None
    }

    pub fn send_milestone_form(&self, milestone: &str, prefs: &mut PlayerPrefs) -> Option<Request> {
        if prefs.has_key(milestone) {
            return None;
        }
        prefs.set(milestone, Kept::Number(1));
        add_known_milestone(milestone, prefs);
        Some(self.request(milestone.to_owned(), true))
    }

    fn request(&self, milestone: String, save_player_prefs: bool) -> Request {
        Request { url: self.get_backend_url(&milestone), milestone, save_player_prefs }
    }

    pub fn handle_the_answer(&self, request: &Request, answer: &Answer, prefs: &mut PlayerPrefs) -> Option<String> {
        const NO_SUCH_MILESTONE: i64 = 400;
        const FINE: i64 = 200;
        let milestone = &request.milestone;
        let mut log = None;
        if answer.response_code == NO_SUCH_MILESTONE {
            log = Some(format!("SteamDataSuite ERROR: Milestone does not exist? milestone: {milestone}"));
        } else if let Some(error) = &answer.error {
            log = Some(format!("SteamDataSuite ERROR: {error}"));
        } else if answer.is_done && answer.response_code == FINE {
            prefs.set(milestone, Kept::Number(0));
        }
        if request.save_player_prefs {
            prefs.times_saved += 1;
        }
        log.filter(|_| self.debug_mode)
    }

    fn get_backend_url(&self, milestone: &str) -> String {
        format!("http://ldns.co/ca/{}?m={milestone}", self.license_key)
    }
}

fn get_known_milestones(prefs: &PlayerPrefs) -> Vec<String> {
    let text = prefs.get_string(MILESTONES);
    if text.is_empty() { vec![] } else { text.split(',').map(str::to_owned).collect() }
}

fn add_known_milestone(milestone: &str, prefs: &mut PlayerPrefs) {
    let known = prefs.get_string(MILESTONES);
    let text = if known.is_empty() {
        milestone.to_owned()
    } else if known.contains(milestone) {
        known.to_owned()
    } else {
        format!("{known},{milestone}")
    };
    prefs.set(MILESTONES, Kept::Text(text));
}

pub fn reset_milestones(prefs: &mut PlayerPrefs) {
    for milestone in get_known_milestones(prefs) {
        prefs.delete_key(&milestone);
    }
    prefs.times_saved += 1;
}

pub fn clear_all_playerprefs(prefs: &mut PlayerPrefs) {
    prefs.delete_all();
}

#[derive(Clone, Debug, Default)]
pub struct Singleton {
    pub instance: Option<Attribution>,
    error_was_thrown: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Posted {
    Nothing,
    Request(Request),
    Complaint(&'static str),
}

impl Singleton {
    pub fn lets_stay(&self, is_the_instance: bool) -> bool {
        self.instance.is_none() || is_the_instance
    }

    pub fn post_milestone(&mut self, milestone: &str, prefs: &mut PlayerPrefs) -> Posted {
        const NO_PREFAB: &str =
            "SteamDataSuite ERROR: Please add the SteamDataAttribution prefab to your startup scene";
        let Some(own) = &self.instance else {
            let was_thrown = std::mem::replace(&mut self.error_was_thrown, true);
            return if was_thrown { Posted::Nothing } else { Posted::Complaint(NO_PREFAB) };
        };
        own.send_milestone_form(milestone, prefs).map_or(Posted::Nothing, Posted::Request)
    }
}
