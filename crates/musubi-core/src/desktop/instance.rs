//! One Musubi per user. A second start shows the window of the first.
//!
//! The running copy owns a named pipe. A caller sends one byte with its request and gets one
//! back: whether it was carried out, or has to be repeated because the copy still starts.

use std::io::ErrorKind;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use tokio::task::JoinHandle;

use crate::{Core, CoreEvent};

const SHOW: u8 = b's';
const QUIT: u8 = b'q';
const DONE: u8 = 1;
const NOT_YET: u8 = 0;

/// How often and how long a caller waits for the running copy, which may still be starting
/// up or on its way out.
const RETRY: Duration = Duration::from_millis(250);
const ATTEMPTS: u32 = 40;
/// A caller that says nothing must not keep the others waiting.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

/// Proof that this process is the one Musubi of the user. It lasts as long as the value.
pub struct Instance {
    /// Answers callers; missing if Windows gave no pipe.
    server: Option<JoinHandle<()>>,
    core: Arc<OnceLock<Core>>,
}

/// Copies built for development stay apart from the installed one.
fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let kind = if cfg!(debug_assertions) { "-dev" } else { "" };
    format!(r"\\.\pipe\musubi-{user}{kind}")
}

fn carry_out(core: &OnceLock<Core>, request: u8) -> u8 {
    let event = match request {
        SHOW => CoreEvent::ShowWindow,
        QUIT => CoreEvent::Quit,
        _ => return NOT_YET,
    };
    let Some(core) = core.get() else {
        return NOT_YET;
    };
    core.inner.emit(event);
    DONE
}

async fn answer(mut pipe: NamedPipeServer, core: &OnceLock<Core>) -> std::io::Result<()> {
    let request = pipe.read_u8().await?;
    pipe.write_u8(carry_out(core, request)).await?;
    // Waits until the caller has read the answer and hangs up. Closing earlier loses it.
    let _ = pipe.read_u8().await;
    Ok(())
}

async fn serve(name: String, mut pipe: NamedPipeServer, core: Arc<OnceLock<Core>>) {
    loop {
        if let Err(error) = pipe.connect().await {
            tracing::debug!(%error, "a later start hung up");
        }
        // The next pipe before the answer, so the name never becomes free in between.
        let next = match ServerOptions::new().create(&name) {
            Ok(next) => next,
            Err(error) => {
                tracing::warn!(%error, "later starts cannot reach this window");
                // Keeps the name for as long as the app runs.
                return std::future::pending().await;
            }
        };
        let caller = std::mem::replace(&mut pipe, next);
        if let Ok(Err(error)) = tokio::time::timeout(ANSWER_TIMEOUT, answer(caller, &core)).await {
            tracing::debug!(%error, "a later start got no answer");
        }
    }
}

/// Sends `request` to the running copy. `Ok(false)` asks to try again.
async fn call(name: &str, request: u8) -> std::io::Result<bool> {
    let mut pipe = ClientOptions::new().open(name)?;
    let talk = async {
        pipe.write_u8(request).await?;
        pipe.read_u8().await
    };
    match tokio::time::timeout(ANSWER_TIMEOUT, talk).await {
        Ok(answer) => Ok(answer? == DONE),
        Err(_) => Ok(false),
    }
}

impl Instance {
    /// `None` if another Musubi already runs. With `show`, its window comes to the front.
    pub async fn claim(show: bool) -> Option<Self> {
        Self::claim_as(&pipe_name(), show).await
    }

    async fn claim_as(name: &str, show: bool) -> Option<Self> {
        let core = Arc::default();
        for _ in 0..ATTEMPTS {
            match ServerOptions::new().first_pipe_instance(true).create(name) {
                Ok(pipe) => {
                    let server = tokio::spawn(serve(name.to_owned(), pipe, Arc::clone(&core)));
                    return Some(Self {
                        server: Some(server),
                        core,
                    });
                }
                // Someone else has the name.
                Err(error) if error.kind() == ErrorKind::PermissionDenied => {}
                Err(error) => {
                    tracing::warn!(%error, "could not look for another running copy");
                    return Some(Self { server: None, core });
                }
            }
            if !show {
                return None;
            }
            match call(name, SHOW).await {
                Ok(true) => return None,
                // Soon it answers, or the name is free.
                Ok(false) => {}
                Err(error) => tracing::debug!(%error, "the running copy does not answer yet"),
            }
            tokio::time::sleep(RETRY).await;
        }
        tracing::warn!("another copy runs but does not answer");
        None
    }

    /// Asks a running Musubi to quit and waits until it has. `false` if it did not.
    pub async fn quit_running() -> bool {
        Self::quit_as(&pipe_name()).await
    }

    async fn quit_as(name: &str) -> bool {
        for _ in 0..ATTEMPTS {
            match call(name, QUIT).await {
                Err(error) if error.kind() == ErrorKind::NotFound => return true,
                Err(error) => tracing::debug!(%error, "the running copy does not answer yet"),
                Ok(_) => {}
            }
            tokio::time::sleep(RETRY).await;
        }
        false
    }

    /// Makes way for the next copy, which may ask right after.
    pub async fn release(self) {
        if let Some(server) = self.server {
            server.abort();
            // Ends with the task's pipe closed.
            let _ = server.await;
        }
    }

    /// Answers later starts from now on.
    pub fn serve(&self, core: &Core) {
        let _ = self.core.set(core.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoreOptions, Paths};

    fn name() -> String {
        format!(r"\\.\pipe\musubi-test-{}", uuid::Uuid::new_v4().simple())
    }

    #[tokio::test]
    async fn a_second_start_shows_the_window_of_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(Paths::under(dir.path()).unwrap(), CoreOptions::default())
            .await
            .unwrap();
        let mut events = core.subscribe();
        let name = name();
        let first = Instance::claim_as(&name, true).await.expect("the first");
        assert!(Instance::claim_as(&name, false).await.is_none());

        // It answers only once the app has started.
        let second = tokio::spawn({
            let name = name.clone();
            async move { Instance::claim_as(&name, true).await.is_none() }
        });
        tokio::time::sleep(RETRY).await;
        first.serve(&core);
        assert!(second.await.unwrap());
        assert!(matches!(events.recv().await, Ok(CoreEvent::ShowWindow)));

        first.release().await;
        assert!(Instance::claim_as(&name, false).await.is_some());
    }

    #[tokio::test]
    async fn quitting_waits_until_the_running_copy_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(Paths::under(dir.path()).unwrap(), CoreOptions::default())
            .await
            .unwrap();
        let mut events = core.subscribe();
        let name = name();
        assert!(Instance::quit_as(&name).await, "nothing runs");

        let running = Instance::claim_as(&name, true).await.unwrap();
        running.serve(&core);
        let caller = tokio::spawn({
            let name = name.clone();
            async move { Instance::quit_as(&name).await }
        });
        assert!(matches!(events.recv().await, Ok(CoreEvent::Quit)));
        assert!(!caller.is_finished());
        running.release().await;
        assert!(caller.await.unwrap());
    }
}
