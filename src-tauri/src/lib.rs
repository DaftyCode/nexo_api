use nexo_domain::{Text, text};
use nexo_server::{
    Config, Mode, Running,
    log_file::{LOG_LIMIT, RotatingLog},
    random_token, serve,
};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{Manager, RunEvent};

mod database_files;
mod native_files;
mod sign_in;
mod transfer;

#[derive(Clone, Serialize)]
struct DesktopInfo {
    base_url: String,
    token: String,
}
/// What a command answers when it fails: the message (`{text, template, params}`) the
/// interface says in the person's language.
pub(crate) type Failure = serde_json::Value;
pub(crate) fn failure(text: Text) -> Failure {
    text.json()
}
/// A failure of the system or a library, said as it came.
pub(crate) fn io(error: impl std::fmt::Display) -> Failure {
    failure(Text::verbatim(error.to_string()))
}

/// Backend status shared with the interface through `desktop_info`.
struct Backend {
    info: Result<DesktopInfo, Failure>,
    running: Mutex<Option<Running>>,
}
/// Opens the system print dialog for the page, where "Save as PDF" is one of the printers.
/// `window.print()` does nothing in some system webviews (WKWebView on macOS).
#[tauri::command]
fn print_page(webview: tauri::Webview) -> Result<(), Failure> {
    webview.print().map_err(io)
}

#[tauri::command]
fn desktop_info(state: tauri::State<'_, Backend>) -> Result<DesktopInfo, Failure> {
    state.info.clone()
}

/// Writes logs, including execution engine errors, to the app log directory: `nexo.log`
/// and the one before it, 10 MB at most between both.
fn start_logging(app: &tauri::App) {
    let Ok(directory) = app.path().app_log_dir() else {
        return;
    };
    let Ok(file) = RotatingLog::open(&directory, "nexo.log", LOG_LIMIT) else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,tower_http=warn")),
        )
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
}

fn start_backend(app: &tauri::App) -> Result<(DesktopInfo, Running), Failure> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let token = random_token();
    let mut origins = vec![
        "tauri://localhost".to_string(),
        "http://tauri.localhost".into(),
        "https://tauri.localhost".into(),
    ];
    if cfg!(debug_assertions) {
        origins.push("http://localhost:4200".into());
    }
    let config = Config {
        data,
        mode: Mode::Desktop,
        token: token.clone(),
        origins,
        web_root: None,
        master_key: None,
    };
    let running =
        tauri::async_runtime::block_on(serve(config, "127.0.0.1:0")).map_err(|error| {
            failure(text!(
                "Nexo could not start its local service: {error}",
                error
            ))
        })?;
    Ok((
        DesktopInfo {
            base_url: format!("http://127.0.0.1:{}", running.port),
            token,
        },
        running,
    ))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let application = tauri::Builder::default()
        // `window.Notification` shows system notifications (monitors that fail).
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            start_logging(app);
            let backend = match start_backend(app) {
                Ok((info, running)) => Backend {
                    info: Ok(info),
                    running: Mutex::new(Some(running)),
                },
                Err(error) => {
                    let said = error["text"].as_str().unwrap_or_default().to_owned();
                    eprintln!("{said}");
                    tracing::error!(error = %said, "Nexo API could not start its local service");
                    Backend {
                        info: Err(error),
                        running: Mutex::new(None),
                    }
                }
            };
            app.manage(backend);
            app.manage(sign_in::Current::default());
            app.manage(transfer::Files::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desktop_info,
            print_page,
            sign_in::oauth2_sign_in_window,
            sign_in::oauth2_sign_in_window_close,
            transfer::transfer_open,
            transfer::transfer_read,
            transfer::transfer_save,
            transfer::transfer_write,
            transfer::transfer_write_bytes,
            transfer::transfer_close,
            database_files::db_file_choose,
            native_files::native_choose
        ])
        .build(tauri::generate_context!());
    let application = match application {
        Ok(application) => application,
        Err(error) => {
            eprintln!("Unable to start Nexo API: {error}");
            std::process::exit(1);
        }
    };
    application.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(running) = app
                .state::<Backend>()
                .running
                .lock()
                .ok()
                .and_then(|mut running| running.take())
        {
            tauri::async_runtime::block_on(running.stop());
        }
    });
}
