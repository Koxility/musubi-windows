//! Looks for a newer release on GitHub and installs it.
//!
//! A copy that the setup installed is replaced by the setup of the new release, which runs
//! once the app has ended: Windows does not let anyone replace a running program. Any other
//! copy is pointed at the release page.

use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use windows_registry::CURRENT_USER;

use crate::{Core, CoreError, Result};

const LATEST_RELEASE: &str = "https://api.github.com/repos/Koxility/musubi-windows/releases/latest";
const RELEASES: &str = "https://api.github.com/repos/Koxility/musubi-windows/releases";
const RELEASE_PAGES: &str = "https://github.com/Koxility/musubi-windows/releases/tag";
/// Where the setup notes its installation. The ID is the `AppId` in `packaging/musubi.iss`.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B0C5C1E-6D0B-4C55-9E0B-3F6A2D1C8E47}_is1";
/// The setup is large, so it may take longer than other requests.
const SETUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// A release version such as `0.5.0`. Ordered, so a newer one compares greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Reads `0.5.0` or the tag form `v0.5.0`. Anything else, pre-releases included, is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || parts.next()?.parse::<u32>().ok();
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        parts.next().is_none().then_some(version)
    }

    /// The version of this build.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION"))
            .expect("the workspace version is three numbers separated by dots")
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// What a release says about itself on GitHub, in Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: Version,
    pub text: String,
}

/// How the running copy got onto this machine, which decides how it is updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    /// Installed by the setup.
    Setup,
    /// Built with cargo, run from a checkout, or otherwise unknown.
    Other,
}

/// A newer version than the running one, and what is needed to install it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    /// The release's page on GitHub.
    pub page: String,
    pub install: InstallKind,
    setup: Option<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Asset {
    url: String,
    checksum_url: String,
}

/// What pressing "Update" led to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// The setup is downloaded and checked. It runs after [`Core::prepare_restart`].
    Ready,
    /// Nothing was changed. The user updates by hand, from this page.
    Manual { page: String },
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
    body: Option<String>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn failed(message: impl Into<String>) -> CoreError {
    CoreError::Update(message.into())
}

fn setup_asset(release: &Release, version: Version) -> Option<Asset> {
    let name = format!("musubi-{version}-x86_64-setup.exe");
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
    };
    Some(Asset {
        url: url_of(&name)?,
        checksum_url: url_of(&format!("{name}.sha256"))?,
    })
}

/// Whether `exe` sits below the folder the setup installed into.
fn installed_at(exe: &Path, folder: &Path) -> bool {
    match (exe.canonicalize(), folder.canonicalize()) {
        (Ok(exe), Ok(folder)) => exe.starts_with(folder),
        _ => false,
    }
}

fn detect_install() -> InstallKind {
    let folder = CURRENT_USER
        .open(UNINSTALL_KEY)
        .and_then(|key| key.get_string("InstallLocation"));
    match (std::env::current_exe(), folder) {
        (Ok(exe), Ok(folder)) if installed_at(&exe, Path::new(&folder)) => InstallKind::Setup,
        _ => InstallKind::Other,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The setup, run without questions. It starts Musubi again, in the tray if it was there.
fn setup_command(setup: &Path, exe: &Path, hidden: bool) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(setup);
    command
        .args(["/SP-", "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
        // Raw, because the setup wants the quotes behind the equals sign.
        .raw_arg(format!("/RELAUNCH=\"{}\"", exe.display()));
    if hidden {
        command.arg("/TRAY=1");
    }
    command
}

impl Core {
    fn latest_release_url(&self) -> String {
        match &self.inner.update_endpoint {
            Some(base) => format!("{base}/releases/latest"),
            None => LATEST_RELEASE.to_owned(),
        }
    }

    fn install_kind(&self) -> InstallKind {
        match &self.inner.install_kind {
            Some(kind) => kind.clone(),
            None => detect_install(),
        }
    }

    async fn download_text(&self, url: &str) -> Result<String> {
        let response = self.inner.http.get(url).send().await?.error_for_status()?;
        Ok(response.text().await?)
    }

    /// The notes of the published releases after `since` up to this version, newest first.
    /// Without `since` only those of this version.
    pub async fn release_notes(&self, since: Option<Version>) -> Result<Vec<ReleaseNotes>> {
        let url = match &self.inner.update_endpoint {
            Some(base) => format!("{base}/releases"),
            None => RELEASES.to_owned(),
        };
        let releases: Vec<Release> = self
            .inner
            .http
            .get(url)
            .query(&[("per_page", "50")])
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let current = Version::current();
        let mut notes: Vec<ReleaseNotes> = releases
            .into_iter()
            .filter_map(|release| {
                Some(ReleaseNotes {
                    version: Version::parse(&release.tag_name)?,
                    text: release.body.unwrap_or_default(),
                })
            })
            .filter(|notes| match since {
                Some(since) => notes.version > since && notes.version <= current,
                None => notes.version == current,
            })
            .collect();
        notes.sort_by_key(|notes| std::cmp::Reverse(notes.version));
        Ok(notes)
    }

    /// Asks GitHub for the latest release. `Some` if it is newer than this build.
    pub async fn check_for_update(&self) -> Result<Option<Update>> {
        let release: Release = self
            .inner
            .http
            .get(self.latest_release_url())
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let current = Version::current();
        let Some(latest) = Version::parse(&release.tag_name).filter(|latest| *latest > current)
        else {
            return Ok(None);
        };
        let install = self.install_kind();
        Ok(Some(Update {
            version: latest,
            page: if release.html_url.is_empty() {
                format!("{RELEASE_PAGES}/v{latest}")
            } else {
                release.html_url.clone()
            },
            setup: setup_asset(&release, latest),
            install,
        }))
    }

    /// Gets `update` ready the way this copy was installed, see [`UpdateOutcome`].
    pub async fn install_update(&self, update: &Update) -> Result<UpdateOutcome> {
        match &update.install {
            InstallKind::Setup => {
                self.fetch_setup(update).await?;
                Ok(UpdateOutcome::Ready)
            }
            InstallKind::Other => Ok(UpdateOutcome::Manual {
                page: update.page.clone(),
            }),
        }
    }

    /// Downloads the setup and keeps it only if it matches its published checksum.
    async fn fetch_setup(&self, update: &Update) -> Result<()> {
        let asset = update
            .setup
            .as_ref()
            .ok_or_else(|| failed("the release has no setup for Windows"))?;
        let dir = self.inner.paths.cache_dir.join("update");
        match tokio::fs::remove_dir_all(&dir).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let published = self.download_text(&asset.checksum_url).await?;
        let expected = published.split_whitespace().next().unwrap_or_default();
        let bytes = self
            .inner
            .http
            .get(&asset.url)
            .timeout(SETUP_TIMEOUT)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        if !expected.eq_ignore_ascii_case(&hex(&Sha256::digest(&bytes))) {
            return Err(failed("the downloaded setup does not match its checksum"));
        }
        tokio::fs::create_dir_all(&dir).await?;
        let setup = dir.join(format!("musubi-{}-setup.exe", update.version));
        tokio::fs::write(&setup, bytes).await?;
        *self.inner.setup.lock().unwrap_or_else(|e| e.into_inner()) = Some(setup);
        Ok(())
    }

    /// Gets ready to hand over to the downloaded setup: the caller quits, and `main` runs
    /// [`Self::replacement`]. With `hidden` the new version starts in the tray.
    pub fn prepare_restart(&self, hidden: bool) -> Result<()> {
        let setup = self
            .inner
            .setup
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .filter(|setup| setup.is_file())
            .ok_or_else(|| failed("the downloaded setup is gone"))?;
        let command = setup_command(&setup, &std::env::current_exe()?, hidden);
        *self
            .inner
            .replacement
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(command);
        Ok(())
    }

    /// What to run once the app has ended, after [`Self::prepare_restart`].
    pub fn replacement(&self) -> Option<std::process::Command> {
        self.inner.replacement.lock().ok()?.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        let v = |text| Version::parse(text).unwrap();
        assert_eq!(v("v0.5.0"), v("0.5.0"));
        assert_eq!(v(" 1.2.3\n").to_string(), "1.2.3");
        assert!(v("0.5.0") > v("0.4.12"));
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        for bad in ["", "0.5", "0.5.0.1", "0.5.0-rc1", "v", "a.b.c"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_a_copy_below_the_folder_of_the_setup_belongs_to_it() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("Musubi").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("musubi.exe");
        std::fs::write(&exe, "").unwrap();
        assert!(installed_at(&exe, &dir.path().join("Musubi")));
        assert!(!installed_at(&exe, &dir.path().join("Mus")));
        assert_eq!(detect_install(), InstallKind::Other, "a test is no install");
    }

    #[test]
    fn the_setup_asks_nothing_and_starts_this_program_again() {
        let args = |hidden| -> Vec<String> {
            setup_command(
                Path::new("setup.exe"),
                Path::new(r"C:\my apps\m.exe"),
                hidden,
            )
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
        };
        assert!(args(false).contains(&"/VERYSILENT".to_owned()));
        assert!(args(false).contains(&r#"/RELAUNCH="C:\my apps\m.exe""#.to_owned()));
        assert!(!args(false).contains(&"/TRAY=1".to_owned()));
        assert!(args(true).contains(&"/TRAY=1".to_owned()));
    }

    #[test]
    fn the_setup_script_uses_the_same_id() {
        let script = include_str!("../../../packaging/musubi.iss");
        let id = UNINSTALL_KEY
            .rsplit('\\')
            .next()
            .and_then(|key| key.strip_suffix("_is1"))
            .unwrap();
        assert!(script.contains(&format!("AppId={{{id}")));
    }
}
