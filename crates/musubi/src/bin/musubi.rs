//! The app. A program of the "windows" subsystem, so no console opens next to it.
#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    // Nobody sees the output of a program without a console, so failures go to the log.
    musubi_app::run_app().inspect_err(|error| tracing::error!("{error:#}"))
}
