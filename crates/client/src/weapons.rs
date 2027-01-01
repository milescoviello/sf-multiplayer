use sf_characters::Source;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Model {
    Held(u8),
    Dropped(u8),
    Present(u8),
    Crown,
    Shot { source: Source, flight: u8 },
    Part { of: Thing, node: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    Made(Source),
    InHand(u8),
    Lying(u8),
    Wings(u8),
}
