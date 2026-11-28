use crate::{app_state::AppState, car_sync};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Refreshes the car on the interval from settings; restarts its wait whenever the interval
/// changes.
pub async fn run(app: AppHandle) {
    loop {
        let st = app.state::<AppState>();
        let changed = st.settings_changed.notified();
        let minutes = st.settings.lock().expect("settings lock").refresh_minutes;
        let Some(minutes) = minutes else {
            changed.await;
            continue;
        };
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(u64::from(minutes) * 60)) => {
                if st.signed_in() {
                    // Its own task, so a slow read doesn't hold up the next wait.
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { car_sync::refresh_logged(&app).await });
                }
            }
            () = changed => {}
        }
    }
}
