use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Done,
    Runs,
    Uncalled,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Game,
    Look,
    Extra,
    Code,
}

pub const GAME: &[Kind] = &[Kind::Game];
pub const AROUND_IT: &[Kind] = &[Kind::Look, Kind::Extra];
pub const CODE: &[Kind] = &[Kind::Code];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub state: State,
    pub proof: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    pub kind: Kind,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub sections: Vec<Section>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub done: usize,
    pub runs: usize,
    pub uncalled: usize,
    pub all: usize,
}

impl State {
    pub fn words(self, kind: Kind) -> &'static str {
        match (self, kind) {
            (Self::Done, Kind::Game) => "bit for bit",
            (Self::Done, Kind::Look) => "looks the same",
            (Self::Done, Kind::Extra) => "works",
            (Self::Runs, Kind::Game) => "runs, not bit for bit yet",
            (Self::Runs, Kind::Look) => "drawn, not the same picture yet",
            (Self::Runs, Kind::Extra) => "there, without a test",
            (Self::Done, Kind::Code) => "ported, and the same as in the game",
            (Self::Runs, Kind::Code) => "ported",
            (Self::Uncalled, _) => "nothing in the game calls it",
            (Self::Open, Kind::Code) => "no counterpart named yet",
            (Self::Open, _) => "not yet",
        }
    }
}

impl Kind {
    pub fn short_words(self) -> [&'static str; 2] {
        match self {
            Self::Game => ["exact", "running"],
            Self::Look => ["the same picture", "drawn"],
            Self::Extra => ["work", "without a test"],
            Self::Code => ["ported and exact", "ported"],
        }
    }
}

impl Count {
    pub fn of<'a>(groups: impl IntoIterator<Item = &'a Group>) -> Self {
        let parts = groups.into_iter().flat_map(|group| &group.parts);
        parts.fold(Self::default(), |count, part| Self {
            done: count.done + usize::from(part.state == State::Done),
            runs: count.runs + usize::from(part.state == State::Runs),
            uncalled: count.uncalled + usize::from(part.state == State::Uncalled),
            all: count.all + 1,
        })
    }

    pub fn open(self) -> usize {
        self.all - self.done - self.runs - self.uncalled
    }
}

impl Report {
    pub fn count(&self, kinds: &[Kind]) -> Count {
        let counted = self.sections.iter().filter(|section| kinds.contains(&section.kind));
        Count::of(counted.flat_map(|section| &section.groups))
    }
}
