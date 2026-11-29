pub mod configuration;
pub mod engine;
pub mod model;
pub mod platform;
pub mod rules;
pub mod storage;
pub mod template;

#[cfg(feature = "desktop")]
mod desktop {
    use crate::{
        configuration::{self, WINDOW_STATE_FILE},
        engine::Engine,
        model::*,
        storage::{history_path, APP_SUBDIRECTORY},
    };
    use std::{
        path::{Path, PathBuf},
        sync::{Arc, Mutex, OnceLock},
    };
    use tauri::{Emitter, Manager};
    use tauri_plugin_window_state::{StateFlags, WindowExt};

    const WINDOW_STATE_FLAGS: StateFlags = StateFlags::SIZE
        .union(StateFlags::POSITION)
        .union(StateFlags::MAXIMIZED);

    struct State(Arc<Mutex<Engine>>);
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
        legacy: configuration::Values,
    ) -> Result<configuration::Snapshot> {
        let state = Arc::clone(state.inner());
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
        group: String,
        changes: std::collections::BTreeMap<String, Option<String>>,
        reset: bool,
    ) -> Result<crate::configuration::Values> {
        let state = Arc::clone(state.inner());
        tauri::async_runtime::spawn_blocking(move || {
            state
                .store
                .lock()
                .map_err(|e| AppError::new("configurationSave", e))?
                .as_mut()
                .ok_or_else(|| AppError::new("configurationRead", "not initialized"))?
                .save(&group, changes, reset)
        })
        .await
        .map_err(|e| AppError::new("configurationSave", e))?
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

                let database = history_path(&app.path().data_dir()?);
                std::fs::create_dir_all(database.parent().expect("history directory"))?;
                let engine =
                    Engine::open(&database).map_err(|e| std::io::Error::other(e.detail))?;
                app.manage(State(Arc::new(Mutex::new(engine))));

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
