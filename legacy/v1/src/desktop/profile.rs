use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub host: String,
    pub client: String,
    pub port: String,
    pub agent: String,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            host: String::new(),
            client: String::new(),
            port: "7575".into(),
            agent: "/usr/local/bin/bleoverip".into(),
        }
    }
}
impl Profile {
    fn path() -> Result<PathBuf> {
        let root = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .context("APPDATA is unavailable")?;
        Ok(PathBuf::from(root).join("BLEoverIP").join("profile.json"))
    }
    pub fn load() -> (Self, Option<String>) {
        let result = (|| -> Result<Self> {
            let path = Self::path()?;
            if !path.exists() {
                return Ok(Self::default());
            }
            if std::fs::metadata(&path)?.len() > 16_384 {
                anyhow::bail!("profile too large");
            }
            Ok(serde_json::from_slice(&std::fs::read(path)?)?)
        })();
        match result {
            Ok(profile) => (profile, None),
            Err(e) => (
                Self::default(),
                Some(format!("Could not load profile: {e:#}")),
            ),
        }
    }
    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        let parent = path.parent().context("profile has no parent")?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}
