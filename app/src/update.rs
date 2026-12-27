//! New versions. Only an app that was built with a place to look for them (HIDEOUT_UPDATES) and the key they are
//! signed with (HIDEOUT_UPDATE_KEY) looks for any.

use hideout_engine::Engine;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const EVERY: Duration = Duration::from_secs(3 * 3600);
/// Long enough for the whole download on a slow line.
const PATIENCE: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

fn view(u: &Option<Update>) -> Value {
    u.as_ref().map_or(Value::Null, |u| json!({ "version": u.version, "notes": u.body }))
}

pub fn start(app: &AppHandle) {
    app.manage(Updates::default());
    let (Some(place), Some(key)) = (option_env!("HIDEOUT_UPDATES"), option_env!("HIDEOUT_UPDATE_KEY")) else { return };
    let app = app.clone();
    let _ = std::thread::Builder::new().name("updates".into()).spawn(move || loop {
        // Without internet it just tries again later: nothing is wrong with the app you have.
        if let Ok(found) = tauri::async_runtime::block_on(look(&app, place, key)) {
            let value = view(&found);
            *app.state::<Updates>().0.lock() = found;
            let _ = app.emit("news", json!({ "topic": "update", "value": value }));
        }
        std::thread::sleep(EVERY);
    });
}

async fn look(app: &AppHandle, place: &str, key: &str) -> Result<Option<Update>, Box<dyn std::error::Error + Send + Sync>> {
    let engine = app.state::<Arc<Engine>>().inner().clone();
    // On Windows the installer takes over and closes the app: first put the night away.
    let updater = app.updater_builder().endpoints(vec![place.parse()?])?.pubkey(key).timeout(PATIENCE).on_before_exit(move || engine.stop()).build()?;
    Ok(updater.check().await?)
}

pub fn waiting(app: &AppHandle) -> Value {
    view(&app.state::<Updates>().0.lock())
}

pub async fn install(app: &AppHandle) -> Result<Value, String> {
    let found = app.state::<Updates>().0.lock().clone().ok_or("There's no new version waiting.")?;
    found.download_and_install(|_, _| {}, || {}).await.map_err(|e| {
        eprintln!("update: {e}");
        "The new version didn't come through. Try again in a minute.".to_string()
    })?;
    app.restart()
}
