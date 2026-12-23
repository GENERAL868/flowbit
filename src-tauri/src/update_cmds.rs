//! Commands for updates, and the daily look for a new version

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use crate::{
    changelog::Release,
    errors::UserError,
    i18n, on_screen,
    problems::Problem,
    report, stop_engine,
    updates::{Started, UpdateView, Updates},
    AppState,
};

#[derive(Serialize)]
pub struct Releases {
    /// What's new in the update that was found
    update: Vec<Release>,
    /// What's new since the version used before this one
    news: Vec<Release>,
}

#[tauri::command]
pub fn update_releases(updates: State<'_, Updates>) -> Releases {
    Releases {
        update: updates.found_releases(),
        news: updates.news(),
    }
}

/// What's new in this version, whenever the user wants to see it
#[tauri::command]
pub fn changelog() -> Vec<Release> {
    crate::changelog::built_in().into_iter().take(1).collect()
}

/// Looks for an update now. Returns nothing when this is the newest version.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    updates: State<'_, Updates>,
) -> Result<Option<UpdateView>, UserError> {
    let found = updates.check(&app).await?;
    Ok(updates.view().filter(|_| found))
}

#[tauri::command]
pub fn download_update(app: AppHandle, updates: State<'_, Updates>) {
    updates.download(&app);
}

#[tauri::command]
pub fn cancel_update(updates: State<'_, Updates>) {
    updates.cancel_download();
}

#[tauri::command]
pub fn update_later(updates: State<'_, Updates>) {
    updates.later();
}

#[tauri::command]
pub fn skip_update(updates: State<'_, Updates>) {
    updates.skip();
}

#[tauri::command]
pub fn news_seen(updates: State<'_, Updates>) {
    updates.news_seen();
}

#[tauri::command]
pub fn open_update_page(app: AppHandle, updates: State<'_, Updates>) -> Result<(), String> {
    let page = updates.page();
    let opened = app.opener().open_url(page, None::<&str>);
    opened.map_err(|e| e.to_string())
}

/// Closes Flowbit, installs the update and opens the new version
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), UserError> {
    Ok(install(&app, true).await?)
}

/// Only returns if the update can't start; after that, Flowbit ends either way
pub async fn install(app: &AppHandle, reopen: bool) -> anyhow::Result<()> {
    let (update, bytes) = {
        let updates = app.state::<Updates>();
        let ready = updates.prepare(&app.state::<AppState>().mpv)?;
        updates.installing(reopen);
        ready
    };
    stop_engine(app).await;
    // On Windows this starts the installer and ends Flowbit. If it fails, the engine is
    // already stopped: the new start says what happened.
    if let Err(e) = update.restart_after_install(reopen).install(bytes) {
        eprintln!("couldn't install the update: {e}");
    }
    if reopen {
        app.restart();
    }
    app.exit(0);
    Ok(())
}

/// Says so when the update that closed Flowbit didn't work
pub fn after_start(app: &AppHandle, started: Started) {
    let Some(version) = started.failed else {
        return;
    };
    let problem = Problem {
        key: format!("update:{version}"),
        error: UserError {
            code: "update-install",
            detail: format!(
                "{} is still running instead of {version}",
                env!("CARGO_PKG_VERSION")
            ),
            source: None,
        },
        name: None,
        torrent: None,
        pending: None,
    };
    report(app, problem, "notify.updateFailed");
}

/// Looks for a new version shortly after the start, and then once a day
pub async fn watch(app: AppHandle) {
    const HOUR: Duration = Duration::from_secs(60 * 60);
    tokio::time::sleep(Duration::from_secs(10)).await;
    let mut hours = 0;
    loop {
        let state = app.state::<AppState>();
        if state.prefs().check_updates {
            // Without a connection it tries again in an hour
            if hours % 24 == 0 {
                match app.state::<Updates>().check(&app).await {
                    Ok(_) => hours += 1,
                    Err(e) => eprintln!("couldn't look for updates: {e:#}"),
                }
            } else {
                hours += 1;
            }
            announce(&app);
        }
        tokio::time::sleep(HOUR).await;
    }
}

/// With no window on the screen, a notification says there's an update, once
fn announce(app: &AppHandle) {
    let state = app.state::<AppState>();
    if on_screen(app) || !state.prefs().notifications {
        return;
    }
    if let Some(version) = app.state::<Updates>().to_announce() {
        app.notification()
            .builder()
            .title(i18n::t(state.lang(), "notify.update"))
            .body(format!("Flowbit {version}"))
            .show()
            .ok();
    }
}
