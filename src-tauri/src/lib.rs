//! Tauri shell: opens the database at startup and forwards commands to `kern`.

mod commands;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

/// File name of the database inside the OS data folder of the app.
const DB_BESTAND: &str = "uurtjefactuurtje.sqlite";
/// Folder (inside the data folder) for automatic copies before migrations and restores.
const KOPIEMAP: &str = "kopieen";

/// Application state shared by all commands.
pub struct Staat {
    pub db: Mutex<kern::Connection>,
    pub db_pad: PathBuf,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let staat = open_staat(app.handle())?;
            app.manage(staat);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::database_pad])
        .run(tauri::generate_context!())
        .expect("Uurtje Factuurtje kon niet starten");
}

/// Opens (and migrates) the database in the OS data folder of the app.
fn open_staat(app: &tauri::AppHandle) -> Result<Staat, Box<dyn std::error::Error>> {
    let datamap = app.path().app_data_dir()?;
    let db_pad = datamap.join(DB_BESTAND);
    let conn = kern::db::open(&db_pad, &datamap.join(KOPIEMAP))?;
    Ok(Staat {
        db: Mutex::new(conn),
        db_pad,
    })
}
