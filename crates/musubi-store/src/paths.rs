//! Where Musubi keeps its files.

use std::path::{Path, PathBuf};

use directories::{ProjectDirs, UserDirs};

/// The registry key below `HKEY_CURRENT_USER` that holds what Windows starts at login.
pub const AUTOSTART_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion";

#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub state_dir: PathBuf,
    /// Default folder for offline downloads. Created only when the first download starts.
    pub downloads_dir: PathBuf,
    /// Like [`AUTOSTART_KEY`].
    pub autostart_key: String,
}

impl Paths {
    /// The usual places: settings and data in `%APPDATA%`, the rest in `%LOCALAPPDATA%`.
    pub fn resolve() -> std::io::Result<Self> {
        let dirs = ProjectDirs::from("", "", "musubi")
            .ok_or_else(|| std::io::Error::other("could not determine the home directory"))?;
        // The videos folder may have been moved to another drive.
        let videos = UserDirs::new().and_then(|user| {
            user.video_dir()
                .map(Path::to_path_buf)
                .or_else(|| Some(user.home_dir().join("Videos")))
        });
        let paths = Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_dir().to_path_buf(),
            cache_dir: dirs.cache_dir().to_path_buf(),
            state_dir: dirs.data_local_dir().with_file_name("logs"),
            autostart_key: AUTOSTART_KEY.to_owned(),
            downloads_dir: videos
                .unwrap_or_else(|| dirs.data_dir().join("downloads"))
                .join("Musubi"),
        };
        paths.ensure()?;
        Ok(paths)
    }

    /// All paths below one directory, and a registry key of its own. For tests.
    pub fn under(root: &Path) -> std::io::Result<Self> {
        let name = root.file_name().unwrap_or_default().to_string_lossy();
        let paths = Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            state_dir: root.join("state"),
            autostart_key: format!(r"Software\Musubi tests\{name}"),
            downloads_dir: root.join("videos").join("Musubi"),
        };
        paths.ensure()?;
        Ok(paths)
    }

    fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.data_dir] {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::create_dir_all(self.images_dir())?;
        std::fs::create_dir_all(&self.state_dir)?;
        Ok(())
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn credentials_file(&self) -> PathBuf {
        self.config_dir.join("credentials.toml")
    }

    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("musubi.db")
    }

    pub fn images_dir(&self) -> PathBuf {
        self.cache_dir.join("images")
    }
}
