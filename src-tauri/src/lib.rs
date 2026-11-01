pub mod configuration;
pub mod engine;
pub mod model;
pub mod platform;
pub mod rules;
pub mod storage;
pub mod template;

#[cfg(feature = "desktop")]
mod desktop {
    use crate::{engine::Engine, model::*};
    use std::sync::{Arc, Mutex};
    use tauri::{Emitter, Manager};
    struct State(Arc<Mutex<Engine>>);
    struct ConfigurationState {
        store: Mutex<Option<crate::configuration::Configuration>>,
        window_issue: Option<AppError>,
    }
    #[tauri::command]
    fn load_configuration(
        app: tauri::AppHandle,
        state: tauri::State<'_, ConfigurationState>,
        legacy: crate::configuration::Values,
    ) -> Result<crate::configuration::Snapshot> {
        let mut store = state
            .store
            .lock()
            .map_err(|e| AppError::new("configurationRead", e))?;
        if store.is_none() {
            let directory = app
                .path()
                .app_config_dir()
                .map_err(|e| AppError::new("configurationRead", e))?;
            *store = Some(crate::configuration::Configuration::open(
                &directory, &legacy,
            )?);
        }
        let mut snapshot = store.as_ref().unwrap().snapshot();
        if let Some(issue) = &state.window_issue {
            snapshot.issues.push(issue.clone());
        }
        Ok(snapshot)
    }
    #[tauri::command]
    fn save_configuration(
        state: tauri::State<'_, ConfigurationState>,
        group: String,
        changes: std::collections::BTreeMap<String, Option<String>>,
        reset: bool,
    ) -> Result<crate::configuration::Values> {
        state
            .store
            .lock()
            .map_err(|e| AppError::new("configurationSave", e))?
            .as_mut()
            .ok_or_else(|| AppError::new("configurationRead", "not initialized"))?
            .save(&group, changes, reset)
    }
    #[tauri::command]
    fn list_variables() -> Vec<crate::template::VariableDefinition> {
        crate::template::variables().to_vec()
    }
    #[tauri::command]
    fn system_accent_color() -> Option<[u8; 3]> {
        #[cfg(windows)]
        {
            use windows::UI::ViewManagement::{UIColorType, UISettings};
            let color = UISettings::new()
                .ok()?
                .GetColorValue(UIColorType::Accent)
                .ok()?;
            Some([color.R, color.G, color.B])
        }
        #[cfg(target_os = "macos")]
        {
            use objc2_app_kit::{NSColor, NSColorSpace};
            // System colors are dynamic and may use a non-RGB color space.
            let color = NSColor::controlAccentColor()
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
            let channels = [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
            ];
            if channels.iter().any(|channel| !channel.is_finite()) {
                return None;
            }
            Some(channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8))
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        None
    }

    #[cfg(all(test, target_os = "macos"))]
    #[test]
    fn macos_accent_can_be_read_as_rgb() {
        assert!(system_accent_color().is_some());
    }
    async fn task<T: Send + 'static>(
        engine: Arc<Mutex<Engine>>,
        work: impl FnOnce(&mut Engine) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        tauri::async_runtime::spawn_blocking(move || {
            let mut engine = engine
                .lock()
                .map_err(|_| AppError::new("internal", "state"))?;
            work(&mut engine)
        })
        .await
        .map_err(|e| AppError::new("internal", e))?
    }
    #[tauri::command]
    async fn scan_entries(
        state: tauri::State<'_, State>,
        app: tauri::AppHandle,
        paths: Vec<String>,
        contents: bool,
        recursive: bool,
    ) -> Result<Vec<FileEntry>> {
        task(state.0.clone(), move |e| {
            e.scan(paths, contents, recursive, &|p| {
                let _ = app.emit("operation-progress", p);
            })
        })
        .await
    }
    #[tauri::command]
    async fn scan_folder_contents(
        state: tauri::State<'_, State>,
        app: tauri::AppHandle,
        paths: Vec<String>,
        include_files: bool,
        include_folders: bool,
        recursive: bool,
    ) -> Result<Vec<FileEntry>> {
        task(state.0.clone(), move |e| {
            e.scan_folder_contents(paths, include_files, include_folders, recursive, &|p| {
                let _ = app.emit("operation-progress", p);
            })
        })
        .await
    }
    #[tauri::command]
    async fn preview_rename(
        state: tauri::State<'_, State>,
        ids: Vec<String>,
        selected: Vec<String>,
        rules: Vec<RenameRule>,
        revision: u64,
    ) -> Result<RenamePlan> {
        task(state.0.clone(), move |e| {
            e.preview(ids, selected, rules, revision)
        })
        .await
    }
    #[tauri::command]
    async fn execute_rename(
        state: tauri::State<'_, State>,
        app: tauri::AppHandle,
        plan_id: String,
    ) -> Result<HistoryEntry> {
        task(state.0.clone(), move |e| {
            e.execute(&plan_id, &|p| {
                let _ = app.emit("operation-progress", p);
            })
        })
        .await
    }
    #[tauri::command]
    async fn list_history(state: tauri::State<'_, State>) -> Result<Vec<HistoryEntry>> {
        task(state.0.clone(), move |e| e.journal.history()).await
    }
    #[tauri::command]
    async fn clear_history(
        state: tauri::State<'_, State>,
        operation_id: Option<String>,
    ) -> Result<()> {
        task(state.0.clone(), move |e| {
            e.journal
                .clear_history(operation_id.as_deref())
                .map_err(|error| {
                    if error.code == "database" {
                        AppError::new("historyClear", error.detail)
                    } else {
                        error
                    }
                })
        })
        .await
    }
    #[tauri::command]
    async fn undo_rename(
        state: tauri::State<'_, State>,
        app: tauri::AppHandle,
        operation_id: String,
    ) -> Result<HistoryEntry> {
        task(state.0.clone(), move |e| {
            e.undo(&operation_id, &|p| {
                let _ = app.emit("operation-progress", p);
            })
        })
        .await
    }
    pub fn run() {
        tauri::Builder::default()
            .plugin(
                tauri_plugin_snap_layout::init()
                    .button_id("window-maximize")
                    .build(),
            )
            .plugin(tauri_plugin_single_instance::init(|app, _, _| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }))
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_clipboard_manager::init())
            .plugin(
                tauri::plugin::Builder::<tauri::Wry>::new("configuration")
                    .setup(|app, _| {
                        let issue = app
                            .path()
                            .app_config_dir()
                            .map_err(|e| AppError::new("configurationRead", e))
                            .and_then(|directory| {
                                crate::configuration::migrate_window_state(&directory)
                            })
                            .err();
                        app.manage(ConfigurationState {
                            store: Mutex::new(None),
                            window_issue: issue,
                        });
                        Ok(())
                    })
                    .build(),
            )
            .plugin(
                tauri_plugin_window_state::Builder::default()
                    .with_filename(crate::configuration::WINDOW_STATE_FILE)
                    .with_state_flags(
                        tauri_plugin_window_state::StateFlags::SIZE
                            | tauri_plugin_window_state::StateFlags::POSITION
                            | tauri_plugin_window_state::StateFlags::MAXIMIZED
                            | tauri_plugin_window_state::StateFlags::VISIBLE,
                    )
                    .build(),
            )
            .setup(|app| {
                let data = app.path().app_data_dir()?;
                std::fs::create_dir_all(&data)?;
                let engine = Engine::open(&crate::storage::history_path(&data))
                    .map_err(|e| std::io::Error::other(e.detail))?;
                app.manage(State(Arc::new(Mutex::new(engine))));
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                load_configuration,
                save_configuration,
                system_accent_color,
                list_variables,
                scan_entries,
                scan_folder_contents,
                preview_rename,
                execute_rename,
                list_history,
                clear_history,
                undo_rename
            ])
            .run(tauri::generate_context!())
            .expect("Unable to start MRenamer");
    }
}
#[cfg(feature = "desktop")]
pub use desktop::run;
