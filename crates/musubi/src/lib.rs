//! Logging, startup and the command line, shared by the two programs: `musubi.exe` shows
//! the window and has no console, `musubi-cli.exe` runs in one.

use std::io::{BufRead, Write};
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use musubi_core::domain::MediaKind;
use musubi_core::{
    AniListLoginFlow, Core, CoreOptions, Instance, Paths, PlayerBackend, PlayerCommand,
    SyncDirection,
};
use secrecy::SecretString;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "musubi-cli",
    version,
    about = "Jellyfin streaming and AniList management"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Parser)]
#[command(name = "musubi", version)]
struct App {
    #[command(subcommand)]
    command: Option<AppCommand>,
}

#[derive(Subcommand)]
enum AppCommand {
    /// Start the app (also without a command)
    Gui {
        /// Start in the tray, without a window
        #[arg(long)]
        hidden: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ServiceArg {
    Jellyfin,
    Anilist,
}

#[derive(Subcommand)]
enum Command {
    /// Log in to a service
    Login {
        service: ServiceArg,
        /// AniList: paste the token by hand instead of using the local redirect
        #[arg(long)]
        pin: bool,
        /// Jellyfin: use an API key instead of the password
        #[arg(long)]
        api_key: bool,
    },
    /// Log out of a service
    Logout { service: ServiceArg },
    /// Compare Jellyfin and AniList and settle the differences
    Sync {
        /// Only show them, change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Close a running Musubi
    Quit {
        /// Also stop starting with the computer. For the uninstaller.
        #[arg(long, hide = true)]
        forget_autostart: bool,
    },
}

fn init_logging(paths: &Paths) -> tracing_appender::non_blocking::WorkerGuard {
    let appender = tracing_appender::rolling::daily(&paths.state_dir, "musubi.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("MUSUBI_LOG")
        .unwrap_or_else(|_| EnvFilter::new("warn,musubi=info,musubi_core=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .init();
    guard
}

fn prompt(label: &str) -> Result<String> {
    print!("{label}: ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

fn prompt_secret(label: &str) -> Result<SecretString> {
    Ok(SecretString::from(rpassword::prompt_password(format!(
        "{label}: "
    ))?))
}

async fn login_jellyfin(core: &Core, api_key: bool) -> Result<()> {
    let default = core.config().jellyfin.url.unwrap_or_default();
    let mut url = prompt(&format!("Server URL [{default}]"))?;
    if url.is_empty() {
        url = default;
    }
    let user = prompt("Username")?;
    let name = if api_key {
        core.login_jellyfin_api_key(&url, prompt_secret("API key")?, &user)
            .await?
    } else {
        core.login_jellyfin(&url, &user, &prompt_secret("Password")?)
            .await?
    };
    println!("Logged in to Jellyfin as {name}.");
    Ok(())
}

async fn login_anilist(core: &Core, pin: bool) -> Result<()> {
    let use_pin = pin || core.config().anilist.login_flow == AniListLoginFlow::Pin;
    let viewer = if use_pin {
        println!(
            "Open this page and authorize Musubi:\n{}",
            core.anilist_authorize_url()
        );
        println!(
            "Afterwards copy the token, or the whole address of the page the browser lands \
             on, even if that page does not load."
        );
        let input = prompt_secret("Token or redirect URL")?;
        core.login_anilist_pin(secrecy::ExposeSecret::expose_secret(&input))
            .await?
    } else {
        println!("Waiting for the browser…");
        core.login_anilist_loopback().await?
    };
    println!("Logged in to AniList as {}.", viewer.name);
    Ok(())
}

async fn run_sync(core: &Core, dry_run: bool) -> Result<()> {
    core.refresh_list(MediaKind::Anime).await?;
    let rows = core.sync_diff().await?;
    if rows.is_empty() {
        println!("Jellyfin and AniList agree.");
        return Ok(());
    }
    for row in &rows {
        let direction = match row.direction {
            SyncDirection::Push => "-> AniList",
            SyncDirection::Pull => "-> Jellyfin",
            SyncDirection::Skip => "skip",
        };
        println!(
            "{:<45} Jellyfin {:>4}  AniList {:>4}  {direction}",
            row.media_title, row.jellyfin_progress, row.anilist_progress
        );
    }
    if dry_run {
        println!("Dry run, nothing changed.");
        return Ok(());
    }
    let report = core.apply_sync(&rows).await?;
    // The program ends right after: wait for the outbox, so the changes are really sent.
    for _ in 0..600 {
        if core.pending_writes().await?.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    println!(
        "{} pushed, {} episodes marked, {} conflicts, {} failed, {} writes still queued",
        report.pushed,
        report.pulled,
        report.conflicts,
        report.failed,
        core.pending_writes().await?.len()
    );
    Ok(())
}

fn core_options(player: Option<Arc<dyn PlayerBackend>>) -> CoreOptions {
    let mut options = CoreOptions {
        player,
        ..CoreOptions::default()
    };
    // Debug builds only: release builds send the token to AniList alone and ask GitHub
    // alone about updates.
    #[cfg(debug_assertions)]
    {
        options.anilist_endpoint = std::env::var("MUSUBI_DEV_ANILIST_ENDPOINT").ok();
        options.update_endpoint = std::env::var("MUSUBI_DEV_UPDATE_ENDPOINT").ok();
    }
    #[cfg(not(debug_assertions))]
    let _ = &mut options;
    options
}

fn run_gui(
    runtime: &tokio::runtime::Runtime,
    core: &Core,
    video: Option<musubi_gui::VideoLink>,
    instance: &Instance,
    hidden: bool,
) -> Result<()> {
    let _enter = runtime.enter();
    instance.serve(core);
    core.watch_airings();
    core.watch_arrivals();
    core.join_desktop();
    musubi_gui::run(core.clone(), video, hidden)?;
    runtime.block_on(async {
        let _ = core.player_command(PlayerCommand::Stop).await;
    });
    Ok(())
}

/// `musubi.exe`: the window and the tray.
pub fn run_app() -> Result<()> {
    let hidden = matches!(App::parse().command, Some(AppCommand::Gui { hidden: true }));
    let paths = Paths::resolve().context("could not prepare the data directories")?;
    let _log_guard = init_logging(&paths);

    let runtime = tokio::runtime::Runtime::new()?;
    // Before the database opens: two apps at once would both work through its queues.
    let Some(instance) = runtime.block_on(Instance::claim(!hidden)) else {
        return Ok(());
    };
    let (player, video) = musubi_gui::embedded_player().unzip();
    let core = runtime.block_on(Core::open(paths, core_options(player)))?;
    run_gui(&runtime, &core, video, &instance, hidden)?;

    let replacement = core.replacement();
    runtime.block_on(instance.release());
    drop(core);
    runtime.shutdown_timeout(std::time::Duration::from_secs(1));
    if let Some(mut setup) = replacement {
        setup.spawn().context("could not start the setup")?;
    }
    Ok(())
}

/// Waits until `musubi.exe` next to this program can be replaced. Windows locks it until the
/// process has fully ended, a moment after it let go of its name.
fn program_is_free() -> bool {
    let Ok(program) = std::env::current_exe().map(|cli| cli.with_file_name("musubi.exe")) else {
        return true;
    };
    (0..40).any(|_| {
        let free = match std::fs::OpenOptions::new().write(true).open(&program) {
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            Ok(_) => true,
        };
        if !free {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        free
    })
}

/// `musubi-cli.exe`: everything that needs no window.
pub fn run_cli() -> Result<()> {
    let command = Cli::parse().command;
    let runtime = tokio::runtime::Runtime::new()?;
    if let Command::Quit { forget_autostart } = command {
        if forget_autostart {
            musubi_core::forget_autostart();
        }
        let quit = runtime.block_on(Instance::quit_running());
        anyhow::ensure!(quit && program_is_free(), "Musubi did not quit");
        return Ok(());
    }
    let paths = Paths::resolve().context("could not prepare the data directories")?;
    let _log_guard = init_logging(&paths);
    let core = runtime.block_on(Core::open(paths, core_options(None)))?;
    runtime.block_on(async {
        match command {
            Command::Login {
                service,
                pin,
                api_key,
            } => match service {
                ServiceArg::Jellyfin => login_jellyfin(&core, api_key).await,
                ServiceArg::Anilist => login_anilist(&core, pin).await,
            },
            Command::Logout { service } => Ok(match service {
                ServiceArg::Jellyfin => core.logout_jellyfin().await,
                ServiceArg::Anilist => core.logout_anilist().await,
            }?),
            Command::Sync { dry_run } => run_sync(&core, dry_run).await,
            Command::Quit { .. } => Ok(()),
        }
    })
}
