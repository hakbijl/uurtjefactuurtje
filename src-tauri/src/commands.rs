//! Tauri commands: thin wrappers that forward to `kern`.
//! Parameter names are single words, so they match on both sides of the bridge.

use std::sync::MutexGuard;

use kern::facturen::{
    self, Berekening, ConceptInvoer, Nummerreeks, RegelInvoer, Suggestie, Waarschuwing,
};
use kern::instellingen::{self, Formulier, InstellingenInvoer, LogoType};
use kern::klanten::{self, Klant, KlantInvoer};
use kern::omzet::{self, KorOverzicht};
use kern::weergave::{self, FactuurSamenvatting, FactuurWeergave, Filter};
use kern::{Connection, Fout, datum};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::Staat;

fn db<'a>(staat: &'a State<'_, Staat>) -> Result<MutexGuard<'a, Connection>, Fout> {
    staat
        .db
        .lock()
        .map_err(|_| Fout::Intern("de database is vergrendeld na een eerdere fout".to_string()))
}

/// Full path of the database file, shown in Instellingen.
#[tauri::command]
pub fn database_pad(staat: State<'_, Staat>) -> String {
    staat.db_pad.display().to_string()
}

/// Today as dd-mm-jjjj.
#[tauri::command]
pub fn vandaag() -> String {
    datum::toon(datum::vandaag())
}

#[tauri::command]
pub fn instellingen_lezen(staat: State<'_, Staat>) -> Result<Formulier, Fout> {
    instellingen::formulier(&*db(&staat)?)
}

#[tauri::command]
pub fn instellingen_bewaren(
    staat: State<'_, Staat>,
    invoer: InstellingenInvoer,
) -> Result<(), Fout> {
    instellingen::bewaar(&*db(&staat)?, &invoer)
}

/// Lets the user pick a PNG or SVG file and stores it as the logo.
/// Returns `None` when the dialog is cancelled.
#[tauri::command]
pub async fn logo_kiezen(
    app: tauri::AppHandle,
    staat: State<'_, Staat>,
) -> Result<Option<LogoType>, Fout> {
    let Some(gekozen) = app
        .dialog()
        .file()
        .set_title("Logo kiezen")
        .add_filter("Afbeelding (PNG of SVG)", &["png", "svg"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let pad = gekozen
        .into_path()
        .map_err(|fout| Fout::Intern(format!("onbruikbaar bestandspad: {fout}")))?;
    instellingen::laad_logo(&*db(&staat)?, &pad).map(Some)
}

#[tauri::command]
pub fn logo_verwijderen(staat: State<'_, Staat>) -> Result<(), Fout> {
    instellingen::verwijder_logo(&*db(&staat)?)
}

#[tauri::command]
pub fn nummerreeks_lezen(staat: State<'_, Staat>, jaar: i32) -> Result<Nummerreeks, Fout> {
    facturen::nummerreeks(&*db(&staat)?, jaar)
}

#[tauri::command]
pub fn nummerreeks_instellen(
    staat: State<'_, Staat>,
    jaar: i32,
    volgende: String,
) -> Result<(), Fout> {
    facturen::stel_volgend_nummer_in(&*db(&staat)?, jaar, &volgende)
}

#[tauri::command]
pub fn klanten_lijst(staat: State<'_, Staat>) -> Result<Vec<Klant>, Fout> {
    klanten::lijst(&*db(&staat)?)
}

#[tauri::command]
pub fn klanten_zoeken(staat: State<'_, Staat>, tekst: String) -> Result<Vec<Klant>, Fout> {
    klanten::zoek(&*db(&staat)?, &tekst)
}

/// Adds a client and returns it as stored (normalised postcode etc.).
#[tauri::command]
pub fn klant_toevoegen(staat: State<'_, Staat>, invoer: KlantInvoer) -> Result<Klant, Fout> {
    let conn = db(&staat)?;
    let id = klanten::voeg_toe(&conn, &invoer)?;
    klanten::haal(&conn, id)
}

#[tauri::command]
pub fn klant_wijzigen(staat: State<'_, Staat>, id: i64, invoer: KlantInvoer) -> Result<(), Fout> {
    klanten::wijzig(&*db(&staat)?, id, &invoer)
}

#[tauri::command]
pub fn klant_archiveren(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    klanten::archiveer(&*db(&staat)?, id)
}

#[tauri::command]
pub fn klant_uit_archief(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    klanten::haal_uit_archief(&*db(&staat)?, id)
}

#[tauri::command]
pub fn klant_verwijderen(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    klanten::verwijder(&*db(&staat)?, id)
}

#[tauri::command]
pub fn facturen_lijst(
    staat: State<'_, Staat>,
    filter: Filter,
) -> Result<Vec<FactuurSamenvatting>, Fout> {
    weergave::lijst(&*db(&staat)?, filter)
}

#[tauri::command]
pub fn kor_overzicht(staat: State<'_, Staat>, jaar: i32) -> Result<KorOverzicht, Fout> {
    omzet::overzicht(&*db(&staat)?, jaar)
}

#[tauri::command]
pub fn dit_jaar() -> i32 {
    datum::dit_jaar()
}

/// Years to choose from for the turnover overview, newest first.
#[tauri::command]
pub fn jaren(staat: State<'_, Staat>) -> Result<Vec<i32>, Fout> {
    omzet::jaren(&*db(&staat)?, datum::dit_jaar())
}

#[tauri::command]
pub fn factuur_haal(staat: State<'_, Staat>, id: i64) -> Result<FactuurWeergave, Fout> {
    weergave::haal(&*db(&staat)?, id)
}

/// Live line totals and invoice total while typing.
#[tauri::command]
pub fn bereken(regels: Vec<RegelInvoer>) -> Result<Berekening, Fout> {
    facturen::bereken(&regels)
}

#[tauri::command]
pub fn concept_maken(staat: State<'_, Staat>, invoer: ConceptInvoer) -> Result<i64, Fout> {
    facturen::maak_concept(&mut *db(&staat)?, &invoer)
}

#[tauri::command]
pub fn concept_wijzigen(
    staat: State<'_, Staat>,
    id: i64,
    invoer: ConceptInvoer,
) -> Result<(), Fout> {
    facturen::wijzig_concept(&mut *db(&staat)?, id, &invoer)
}

#[tauri::command]
pub fn concept_verwijderen(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    facturen::verwijder_concept(&*db(&staat)?, id)
}

/// Makes a concept final; returns its number. Fails with `bevestiging_nodig` for
/// warnings that are not in `bevestigd`.
#[tauri::command]
pub fn definitief_maken(
    staat: State<'_, Staat>,
    id: i64,
    bevestigd: Vec<Waarschuwing>,
) -> Result<String, Fout> {
    facturen::maak_definitief(&mut *db(&staat)?, id, &bevestigd)
}

/// Creates a concept credit invoice dated today; returns its id.
#[tauri::command]
pub fn crediteren(staat: State<'_, Staat>, id: i64) -> Result<i64, Fout> {
    facturen::crediteer(&mut *db(&staat)?, id, datum::vandaag())
}

#[tauri::command]
pub fn betaald_markeren(staat: State<'_, Staat>, id: i64, datum: String) -> Result<(), Fout> {
    facturen::markeer_betaald(&*db(&staat)?, id, &datum)
}

#[tauri::command]
pub fn betaling_ongedaan(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    facturen::maak_betaling_ongedaan(&*db(&staat)?, id)
}

#[tauri::command]
pub fn regel_suggesties(staat: State<'_, Staat>, tekst: String) -> Result<Vec<Suggestie>, Fout> {
    facturen::regel_suggesties(&*db(&staat)?, &tekst)
}
