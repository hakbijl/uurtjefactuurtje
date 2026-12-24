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
    /// Folder for automatic copies of the database.
    pub kopiemap: PathBuf,
    /// Moneybird exports read and previewed, waiting for the user to confirm.
    pub moneybird: Mutex<Option<Vec<kern::moneybird::Jaarexport>>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let staat = open_staat(app.handle())?;
            app.manage(staat);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::database_pad,
            commands::vandaag,
            commands::datum_lezen,
            commands::bedrag_lezen,
            commands::dit_jaar,
            commands::instellingen_lezen,
            commands::instelling_bewaren,
            commands::klanten_lijst,
            commands::klanten_zoeken,
            commands::klant_toevoegen,
            commands::klant_wijzigen,
            commands::klant_archiveren,
            commands::klant_uit_archief,
            commands::klant_verwijderen,
            commands::facturen_lijst,
            commands::kor_overzicht,
            commands::jaren,
            commands::factuur_haal,
            commands::bereken,
            commands::concept_bewaren,
            commands::factuur_verwijderen,
            commands::definitief_controleren,
            commands::definitief_maken,
            commands::crediteren,
            commands::betaald_markeren,
            commands::betaling_ongedaan,
            commands::regel_suggesties,
            commands::kosten_overzicht,
            commands::kosten_jaren,
            commands::resultaat_overzicht,
            commands::kost_toevoegen,
            commands::kost_wijzigen,
            commands::kost_verwijderen,
            commands::pdf_opslaan,
            commands::bon_kiezen,
            commands::bon_bekijken,
            commands::bon_verwijderen,
            commands::app_versie,
            commands::open_pagina,
            commands::moneybird_kiezen,
            commands::moneybird_overnemen,
        ])
        .run(tauri::generate_context!())
        .expect("Uurtje Factuurtje kon niet starten");
}

/// Opens (and migrates) the database in the OS data folder of the app.
fn open_staat(app: &tauri::AppHandle) -> Result<Staat, Box<dyn std::error::Error>> {
    let datamap = app.path().app_data_dir()?;
    let db_pad = datamap.join(DB_BESTAND);
    let kopiemap = datamap.join(KOPIEMAP);
    let conn = kern::db::open(&db_pad, &kopiemap)?;
    Ok(Staat {
        db: Mutex::new(conn),
        db_pad,
        kopiemap,
        moneybird: Mutex::new(None),
    })
}
