use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VersionInfo {
    pub major: i32,
    pub minor: i32,
    pub patch: i32,
    pub build: i32,
}

impl VersionInfo {
    pub const fn new(major: i32, minor: i32, patch: i32, build: i32) -> Self {
        Self { major, minor, patch, build }
    }

    pub const fn in_control_version() -> Self {
        Self::new(1, 6, 13, 8995)
    }

    pub const fn unity_version() -> Self {
        Self::new(5, 6, 7, 0)
    }

    pub const fn hash_code(&self) -> i32 {
        self.major ^ self.minor ^ self.patch ^ self.build
    }

    pub fn to_short_string(&self) -> String {
        let Self { major, minor, patch, build } = self;
        if *build == 0 { format!("{major}.{minor}.{patch}") } else { format!("{major}.{minor}.{patch}b{build}") }
    }
}

impl fmt::Display for VersionInfo {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let Self { major, minor, patch, build } = self;
        write!(out, "{major}.{minor}.{patch}")?;
        if *build == 0 { Ok(()) } else { write!(out, " build {build}") }
    }
}
