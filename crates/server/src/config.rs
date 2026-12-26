use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sf_lobby::Settings;
use sf_maps::MapPack;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub maps: PathBuf,
    #[serde(default)]
    pub default_lobby: Option<String>,
    #[serde(default)]
    pub http: Option<SocketAddr>,
    #[serde(default)]
    pub control_token_file: Option<PathBuf>,
    #[serde(default)]
    pub created: Created,
    #[serde(rename = "lobby", default)]
    pub lobbies: Vec<Settings>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Created {
    pub most_lobbies: usize,
    pub seconds_between: u64,
    pub close_after_empty_minutes: u64,
    pub settings: toml::Table,
}

impl Default for Created {
    fn default() -> Self {
        Self { most_lobbies: 10, seconds_between: 10, close_after_empty_minutes: 30, settings: toml::Table::new() }
    }
}

impl Config {
    pub fn read(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let text = std::fs::read_to_string(path).map_err(|error| format!("{shown}: {error}"))?;
        let config: Self = toml::from_str(&text).map_err(|error| format!("{shown}: {error}"))?;
        config.validate().map_err(|error| format!("{shown}: {error}"))?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        for (index, lobby) in self.lobbies.iter().enumerate() {
            lobby.validate()?;
            if self.lobbies[..index].iter().any(|other| other.code == lobby.code) {
                return Err(format!("lobby {} is listed twice", lobby.code));
            }
        }
        if let Some(code) = &self.default_lobby
            && !self.lobbies.iter().any(|lobby| lobby.code == *code)
        {
            return Err(format!("default_lobby {code} is not one of the lobbies"));
        }
        self.created.settings_for("AAAA", &serde_json::Map::new()).map(drop)
    }

    pub fn control_token(&self) -> Result<Option<String>, String> {
        let Some(path) = &self.control_token_file else { return Ok(None) };
        let shown = path.display();
        let token = std::fs::read_to_string(path).map_err(|error| format!("{shown}: {error}"))?;
        match token.trim() {
            "" => Err(format!("{shown}: the control token is empty")),
            token => Ok(Some(token.to_owned())),
        }
    }
}

impl Created {
    pub fn settings_for(
        &self,
        code: &str,
        wishes: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Settings, String> {
        let base = serde_json::to_value(&self.settings).map_err(|error| error.to_string())?;
        let mut merged = base.as_object().cloned().unwrap_or_default();
        merged.extend(wishes.clone());
        merged.insert("code".into(), code.into());
        let settings: Settings = serde_json::from_value(merged.into()).map_err(|error| error.to_string())?;
        settings.validate()?;
        Ok(settings)
    }
}

pub fn read_maps(path: &Path) -> Result<MapPack, String> {
    let told = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    if path.is_dir() {
        return sf_maps::extract(path).map(|extracted| extracted.pack).map_err(|error| told(&error));
    }
    sf_maps::load(path).map_err(|error| told(&error))
}
