#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    pub name: String,
    pub system_build_number: i32,
}

impl Platform {
    pub fn new(name: &str, system_build_number: i32) -> Self {
        Self { name: name.to_uppercase(), system_build_number }
    }

    pub(crate) fn is(&self, platform: &str) -> bool {
        self.name.contains(&platform.to_uppercase())
    }
}
