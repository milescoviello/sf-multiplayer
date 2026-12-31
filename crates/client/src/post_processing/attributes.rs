#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GetSetAttribute {
    pub name: String,
    pub dirty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinAttribute {
    pub min: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackballAttribute {
    pub method: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackballGroupAttribute;

impl GetSetAttribute {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), dirty: false }
    }
}

impl MinAttribute {
    pub fn new(min: f32) -> Self {
        Self { min }
    }
}

impl TrackballAttribute {
    pub fn new(method: &str) -> Self {
        Self { method: method.into() }
    }
}
