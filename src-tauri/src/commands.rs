//! Tauri commands: thin wrappers that forward to `kern`.

use crate::Staat;

/// Full path of the database file, shown in Instellingen.
#[tauri::command]
pub fn database_pad(staat: tauri::State<'_, Staat>) -> String {
    staat.db_pad.display().to_string()
}
