#[cfg(test)]
#[macro_use]
mod fault_macros {
    macro_rules! fault_point {
        ($name:literal) => {
            $crate::fault::hit($name);
        };
    }
}

#[cfg(not(test))]
#[macro_use]
mod fault_macros {
    macro_rules! fault_point {
        ($name:literal) => {};
    }
}

#[cfg(test)]
mod fault;

pub mod configuration;
pub mod engine;
pub mod media;
pub mod model;
pub mod platform;
pub mod presets;
pub mod rename_log;
pub mod rules;
pub mod storage;
pub mod template;

#[cfg(feature = "desktop")]
mod desktop {
    use crate::{
        configuration::{self, WINDOW_STATE_FILE},
        engine::{Engine, ExecutionResult},
        model::*,
        rename_log::{LogStatus, RenameLog, Retention, LOG_FILE, RETENTION_KEY},
        storage::{APP_SUBDIRECTORY, RECOVERY_FILE},
    };
    use std::{
        path::{Path, PathBuf},
        sync::{
            atomic::{AtomicU64, Ordering},
            Arc, Mutex, OnceLock,
        },
        time::Duration,
    };
    use tauri::{Emitter, Manager};
    use tauri_plugin_window_state::{StateFlags, WindowExt};

    const WINDOW_STATE_FLAGS: StateFlags = StateFlags::SIZE
        .union(StateFlags::POSITION)
        .union(StateFlags::MAXIMIZED);

    struct State {
        engine: Arc<Mutex<Engine>>,
        preview_revision: Arc<AtomicU64>,
    }
    type LogState = Arc<Mutex<RenameLog>>;
    const LOG_STATUS_EVENT: &str = "rename-log-status";

    fn emit_log_status(app: &tauri::AppHandle, log: &RenameLog) {
        let _ = app.emit(LOG_STATUS_EVENT, log.status());
    }

    fn apply_retention(log: &mut RenameLog, settings: &configuration::Values) {
        let retention = settings
            .get(RETENTION_KEY)
            .and_then(|value| Retention::parse(value));
        log.set_retention(retention.unwrap_or_default(), chrono::Utc::now());
    }

    fn apply_video_time_local(engine: &mut Engine, settings: &configuration::Values) {
        let local = settings
            .get(configuration::VIDEO_TIME_LOCAL_KEY)
            .is_some_and(|value| value == "true");
        engine.set_video_time_local(local);
    }

    fn start_log_cleanup(app: tauri::AppHandle, log: LogState) {
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60 * 60)).await;
                let app = app.clone();
                let log = Arc::clone(&log);
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    if let Ok(mut log) = log.lock() {
                        log.cleanup(chrono::Utc::now());
                        emit_log_status(&app, &log);
                    }
                })
                .await;
            }
        });
    }
    struct ConfigurationState {
        directory: PathBuf,
        store: Mutex<Option<configuration::Configuration>>,
        window_issue: OnceLock<AppError>,
    }

    fn configure_window_state(
        app: &tauri::AppHandle,
        directory: &Path,
    ) -> Result<Option<AppError>> {
        let filename = directory.join(WINDOW_STATE_FILE);
        crate::platform::check_ancestors(&filename)
            .map_err(|e| AppError::new("configurationRead", e.detail))?;
        let filename = filename
            .to_str()
            .ok_or_else(|| AppError::new("configurationRead", filename.display()))?;
        let issue = match configuration::migrate_window_state(directory) {
            Ok(()) => None,
            Err(e) if e.code == "configurationRecovered" => Some(e),
            Err(e) => return Err(e),
        };
        std::fs::create_dir_all(directory).map_err(|e| AppError::new("configurationSave", e))?;
        // The plugin joins its filename to Tauri's app config directory. An absolute
        // path keeps window state with our settings without changing the bundle identifier.
        app.plugin(
            tauri_plugin_window_state::Builder::default()
                .with_filename(filename)
                .with_state_flags(WINDOW_STATE_FLAGS)
                .skip_initial_state("main")
                .build(),
        )
        .map_err(|e| AppError::new("configurationRead", e))?;
        Ok(issue)
    }

    #[tauri::command]
    async fn load_configuration(
        state: tauri::State<'_, Arc<ConfigurationState>>,
        log: tauri::State<'_, LogState>,
        engine: tauri::State<'_, State>,
        legacy: configuration::Values,
    ) -> Result<configuration::Snapshot> {
        let state = Arc::clone(state.inner());
        let log = Arc::clone(log.inner());
        let engine = Arc::clone(&engine.engine);
        tauri::async_runtime::spawn_blocking(move || {
            let mut store = state
                .store
                .lock()
                .map_err(|e| AppError::new("configurationRead", e))?;
            if store.is_none() {
                *store = Some(configuration::Configuration::open(
                    &state.directory,
                    &legacy,
                )?);
            }
            let mut snapshot = store.as_ref().unwrap().snapshot();
            let mut log = log
                .lock()
                .map_err(|e| AppError::new("configurationRead", e))?;
            apply_retention(&mut log, &snapshot.settings);
            if let Ok(mut engine) = engine.lock() {
                apply_video_time_local(&mut engine, &snapshot.settings);
            }
            if let Some(issue) = state.window_issue.get() {
                snapshot.issues.push(issue.clone());
            }
            Ok(snapshot)
        })
        .await
        .map_err(|e| AppError::new("configurationRead", e))?
    }
    #[tauri::command]
    async fn save_configuration(
        state: tauri::State<'_, Arc<ConfigurationState>>,
        log: tauri::State<'_, LogState>,
        engine: tauri::State<'_, State>,
        app: tauri::AppHandle,
        group: String,
        changes: std::collections::BTreeMap<String, Option<String>>,
        reset: bool,
    ) -> Result<crate::configuration::Values> {
        let state = Arc::clone(state.inner());
        let log = Arc::clone(log.inner());
        let engine_arc = Arc::clone(&engine.engine);
        let preview_revision = Arc::clone(&engine.preview_revision);
        tauri::async_runtime::spawn_blocking(move || {
            let mut store = state
                .store
                .lock()
                .map_err(|e| AppError::new("configurationSave", e))?;
            let store = store
                .as_mut()
                .ok_or_else(|| AppError::new("configurationRead", "not initialized"))?;
            let updates_retention =
                group == "settings" && (reset || changes.contains_key(RETENTION_KEY));
            let updates_video_time = group == "settings"
                && (reset || changes.contains_key(configuration::VIDEO_TIME_LOCAL_KEY));
            if !updates_retention && !updates_video_time {
                return store.save(&group, changes, reset);
            }
            if updates_retention {
                let mut log = log
                    .lock()
                    .map_err(|e| AppError::new("configurationSave", e))?;
                let settings = store.save(&group, changes, reset)?;
                apply_retention(&mut log, &settings);
                emit_log_status(&app, &log);
                if updates_video_time {
                    preview_revision.fetch_add(1, Ordering::AcqRel);
                    if let Ok(mut engine) = engine_arc.lock() {
                        apply_video_time_local(&mut engine, &settings);
                    }
                }
                return Ok(settings);
            }
            let settings = store.save(&group, changes, reset)?;
            preview_revision.fetch_add(1, Ordering::AcqRel);
            if let Ok(mut engine) = engine_arc.lock() {
                apply_video_time_local(&mut engine, &settings);
            }
            Ok(settings)
        })
        .await
        .map_err(|e| AppError::new("configurationSave", e))?
    }
    #[tauri::command]
    async fn list_presets(
        state: tauri::State<'_, Arc<ConfigurationState>>,
    ) -> Result<crate::presets::PresetList> {
        let directory = state.directory.clone();
        tauri::async_runtime::spawn_blocking(move || crate::presets::list_presets(&directory))
            .await
            .map_err(|e| AppError::new("presetRead", e))?
    }
    #[tauri::command]
    async fn load_preset(
        state: tauri::State<'_, Arc<ConfigurationState>>,
        name: String,
    ) -> Result<crate::presets::PresetDetail> {
        let directory = state.directory.clone();
        tauri::async_runtime::spawn_blocking(move || crate::presets::load_preset(&directory, &name))
            .await
            .map_err(|e| AppError::new("presetRead", e))?
    }
    #[tauri::command]
    async fn save_preset(
        state: tauri::State<'_, Arc<ConfigurationState>>,
        name: String,
        rules: Vec<crate::presets::PresetRule>,
        overwrite: bool,
    ) -> Result<crate::presets::PresetSummary> {
        let directory = state.directory.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::presets::save_preset(&directory, &name, rules, overwrite)
        })
        .await
        .map_err(|e| AppError::new("presetSave", e))?
    }
    #[tauri::command]
    async fn delete_preset(
        state: tauri::State<'_, Arc<ConfigurationState>>,
        name: String,
    ) -> Result<()> {
        let directory = state.directory.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::presets::delete_preset(&directory, &name)
        })
        .await
        .map_err(|e| AppError::new("presetDelete", e))?
    }
    #[tauri::command]
    fn list_variables() -> Vec<crate::template::VariableDefinition> {
        crate::template::variables().to_vec()
    }
    #[tauri::command]
    fn validate_template(input: String) -> crate::template::TemplateValidation {
        crate::template::validate_template(&input)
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
        state.preview_revision.fetch_add(1, Ordering::AcqRel);
        task(state.engine.clone(), move |e| {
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
        state.preview_revision.fetch_add(1, Ordering::AcqRel);
        task(state.engine.clone(), move |e| {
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
        let seq = state.preview_revision.fetch_add(1, Ordering::AcqRel) + 1;
        let tracker = Arc::clone(&state.preview_revision);
        task(state.engine.clone(), move |e| {
            e.preview_cancellable(ids, selected, rules, revision, &|| {
                tracker.load(Ordering::Acquire) != seq
            })
        })
        .await
    }
    #[tauri::command]
    async fn execute_rename(
        state: tauri::State<'_, State>,
        log: tauri::State<'_, LogState>,
        app: tauri::AppHandle,
        plan_id: String,
    ) -> Result<ExecutionResult> {
        state.preview_revision.fetch_add(1, Ordering::AcqRel);
        let log = Arc::clone(log.inner());
        task(state.engine.clone(), move |e| {
            let entry = e.execute(&plan_id, &|p| {
                let _ = app.emit("operation-progress", p);
            })?;
            log_completed(&app, &log, e, &entry.operation);
            Ok(entry)
        })
        .await
    }

    fn log_completed(
        app: &tauri::AppHandle,
        log: &LogState,
        engine: &Engine,
        entry: &HistoryEntry,
    ) {
        if !matches!(entry.status.as_str(), "completed" | "undone") {
            return;
        }
        match log.lock() {
            Ok(mut log) => {
                log.record(
                    chrono::Local::now(),
                    entry.status == "undone",
                    engine.journal.changes(&entry.id),
                );
                emit_log_status(app, &log);
            }
            Err(error) => {
                let _ = app.emit(
                    LOG_STATUS_EVENT,
                    LogStatus {
                        available: false,
                        issue: Some(AppError::new("renameLogWrite", error)),
                    },
                );
            }
        }
    }

    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct SessionHistory {
        entries: Vec<HistoryEntry>,
        recovery_issue: Option<AppError>,
    }

    #[tauri::command]
    async fn list_history(state: tauri::State<'_, State>) -> Result<SessionHistory> {
        task(state.engine.clone(), move |e| {
            Ok(SessionHistory {
                entries: e.journal.history(),
                recovery_issue: e.journal.issue().cloned(),
            })
        })
        .await
    }
    #[tauri::command]
    async fn clear_history(
        state: tauri::State<'_, State>,
        operation_id: Option<String>,
    ) -> Result<()> {
        task(state.engine.clone(), move |e| {
            e.journal.clear_history(operation_id.as_deref())
        })
        .await
    }

    #[tauri::command]
    async fn get_rename_log_status(log: tauri::State<'_, LogState>) -> Result<LogStatus> {
        let log = Arc::clone(log.inner());
        tauri::async_runtime::spawn_blocking(move || {
            Ok(log
                .lock()
                .map_err(|e| AppError::new("renameLogRead", e))?
                .status())
        })
        .await
        .map_err(|e| AppError::new("renameLogRead", e))?
    }

    #[tauri::command]
    async fn open_rename_log(log: tauri::State<'_, LogState>, app: tauri::AppHandle) -> Result<()> {
        let log = Arc::clone(log.inner());
        tauri::async_runtime::spawn_blocking(move || {
            let log = log.lock().map_err(|e| AppError::new("renameLogOpen", e))?;
            let result = if log.status().available {
                tauri_plugin_opener::open_path(log.path(), None::<&str>)
                    .map_err(|e| AppError::new("renameLogOpen", e))
            } else {
                Err(AppError::new("renameLogOpen", log.path().display()))
            };
            emit_log_status(&app, &log);
            result
        })
        .await
        .map_err(|e| AppError::new("renameLogOpen", e))?
    }
    #[tauri::command]
    async fn undo_rename(
        state: tauri::State<'_, State>,
        log: tauri::State<'_, LogState>,
        app: tauri::AppHandle,
        operation_id: String,
    ) -> Result<HistoryEntry> {
        state.preview_revision.fetch_add(1, Ordering::AcqRel);
        let log = Arc::clone(log.inner());
        task(state.engine.clone(), move |e| {
            let entry = e.undo(&operation_id, &|p| {
                let _ = app.emit("operation-progress", p);
            })?;
            log_completed(&app, &log, e, &entry);
            Ok(entry)
        })
        .await
    }
    #[cfg(all(windows, not(debug_assertions)))]
    fn disable_browser_accelerators(window: &tauri::WebviewWindow) -> tauri::Result<()> {
        use webview2_com::{
            AcceleratorKeyPressedEventHandler,
            Microsoft::Web::WebView2::Win32::ICoreWebView2AcceleratorKeyPressedEventArgs2,
        };
        use windows::core::Interface;

        window.with_webview(|webview| {
            // The event override applies immediately, without another navigation.
            let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args.and_then(|args| {
                    args.cast::<ICoreWebView2AcceleratorKeyPressedEventArgs2>()
                        .ok()
                }) {
                    unsafe { args.SetIsBrowserAcceleratorKeyEnabled(false)? };
                }
                Ok(())
            }));
            let mut token = 0;
            let result = unsafe {
                webview
                    .controller()
                    .add_AcceleratorKeyPressed(&handler, &mut token)
            };
            if let Err(error) = result {
                eprintln!("Could not disable WebView2 browser shortcuts: {error}");
            }
        })
    }

    pub fn run() {
        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _, _| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }))
            .plugin(
                tauri_plugin_snap_layout::init()
                    .button_id("window-maximize")
                    .build(),
            )
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_clipboard_manager::init())
            .setup(|app| {
                let directory = app.path().config_dir()?.join(APP_SUBDIRECTORY);
                let window_state = configure_window_state(app.handle(), &directory);
                let restore_window_state = window_state.is_ok();
                let configuration = Arc::new(ConfigurationState {
                    directory,
                    store: Mutex::new(None),
                    window_issue: OnceLock::new(),
                });
                if let Some(issue) = window_state.unwrap_or_else(Some) {
                    let _ = configuration.window_issue.set(issue);
                }
                app.manage(Arc::clone(&configuration));

                let data = app.path().local_data_dir()?.join(APP_SUBDIRECTORY);
                let engine = Engine::open(&data.join(RECOVERY_FILE));
                app.manage(State {
                    engine: Arc::new(Mutex::new(engine)),
                    preview_revision: Arc::new(AtomicU64::new(0)),
                });
                let log = Arc::new(Mutex::new(RenameLog::new(data.join(LOG_FILE))));
                app.manage(Arc::clone(&log));
                start_log_cleanup(app.handle().clone(), log);

                // Create the configured window after registering its state plugin.
                let window = app
                    .config()
                    .app
                    .windows
                    .iter()
                    .find(|w| w.label == "main")
                    .ok_or_else(|| std::io::Error::other("Missing main window configuration"))?;
                let builder = tauri::WebviewWindowBuilder::from_config(app.handle(), window)?;
                #[cfg(target_os = "linux")]
                let builder = builder.decorations(true);
                #[cfg(any(target_os = "linux", windows))]
                let builder = builder.data_directory(
                    app.path()
                        .local_data_dir()?
                        .join(APP_SUBDIRECTORY)
                        .join("webview"),
                );
                #[cfg(windows)]
                let builder =
                    builder.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay);
                let window = builder.build()?;
                if restore_window_state {
                    if let Err(error) = window.restore_state(WINDOW_STATE_FLAGS) {
                        let _ = configuration
                            .window_issue
                            .set(AppError::new("configurationRead", error));
                    }
                }
                #[cfg(all(windows, not(debug_assertions)))]
                disable_browser_accelerators(&window)?;
                window.show()?;
                let _ = window.set_focus();
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                load_configuration,
                save_configuration,
                list_presets,
                load_preset,
                save_preset,
                delete_preset,
                system_accent_color,
                list_variables,
                validate_template,
                scan_entries,
                scan_folder_contents,
                preview_rename,
                execute_rename,
                list_history,
                clear_history,
                get_rename_log_status,
                open_rename_log,
                undo_rename
            ])
            .run(tauri::generate_context!())
            .expect("Unable to start MRenamer");
    }
}
#[cfg(feature = "desktop")]
pub use desktop::run;
