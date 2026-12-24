//! Tauri commands: thin wrappers that forward to `kern`.
//! Parameter names are single words, so they match on both sides of the bridge.

use std::sync::MutexGuard;

use kern::facturen::{
    self, Berekening, Bewaard, ConceptInvoer, Melding, RegelInvoer, Suggestie, Waarschuwing,
};
use kern::instellingen::{self, InstellingenInvoer, Veld};
use kern::klanten::{self, Klant, KlantInvoer};
use kern::kosten::{self, BonType, KostInvoer, KostenOverzicht};
use kern::moneybird::{self, Overgenomen, Voorbeeld};
use kern::omzet::{self, KorOverzicht};
use kern::pagina::Pagina;
use kern::resultaat::{self, ResultaatOverzicht};
use kern::weergave::{self, FactuurSamenvatting, FactuurWeergave, Filter};
use kern::{Connection, Fout, datum, geld, pdf};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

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

/// Version of the installed app, shown under Over Uurtje Factuurtje.
#[tauri::command]
pub fn app_versie(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Opens one of the fixed pages in the default browser. The addresses live in
/// `kern::pagina`, so the interface needs no permission to open links.
#[tauri::command]
pub fn open_pagina(app: tauri::AppHandle, pagina: Pagina) -> Result<(), Fout> {
    app.opener()
        .open_url(pagina.adres(), None::<&str>)
        .map_err(|fout| Fout::Intern(format!("de pagina kon niet worden geopend: {fout}")))
}

/// The amount in standard notation ("1.000,00"), or `None` when it is no amount.
#[tauri::command]
pub fn bedrag_lezen(tekst: String) -> Option<String> {
    geld::herschrijf_bedrag(&tekst)
}

/// Today as dd-mm-jjjj.
#[tauri::command]
pub fn vandaag() -> String {
    datum::toon(datum::vandaag())
}

/// A typed or picked date as shown and as the date picker wants it; None when `tekst`
/// is not a date.
#[tauri::command]
pub fn datum_lezen(tekst: String) -> Option<datum::DatumInvoer> {
    datum::lees_invoer(&tekst)
}

#[tauri::command]
pub fn instellingen_lezen(staat: State<'_, Staat>) -> Result<InstellingenInvoer, Fout> {
    instellingen::formulier(&*db(&staat)?)
}

/// Stores one setting; returns it as the form should show it.
#[tauri::command]
pub fn instelling_bewaren(
    staat: State<'_, Staat>,
    veld: Veld,
    waarde: String,
) -> Result<String, Fout> {
    instellingen::bewaar_veld(&*db(&staat)?, veld, &waarde)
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

/// Saves a concept as typed; creates it when `id` is null.
#[tauri::command]
pub fn concept_bewaren(
    staat: State<'_, Staat>,
    id: Option<i64>,
    invoer: ConceptInvoer,
) -> Result<Bewaard, Fout> {
    facturen::bewaar_concept(&mut *db(&staat)?, id, &invoer, datum::vandaag())
}

#[tauri::command]
pub fn factuur_verwijderen(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    facturen::verwijder(&mut *db(&staat)?, id)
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

/// Checks whether a concept can be made final; returns the warnings to confirm.
#[tauri::command]
pub fn definitief_controleren(staat: State<'_, Staat>, id: i64) -> Result<Vec<Melding>, Fout> {
    facturen::controleer_definitief(&*db(&staat)?, id)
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

#[tauri::command]
pub fn kosten_overzicht(staat: State<'_, Staat>, jaar: i32) -> Result<KostenOverzicht, Fout> {
    kosten::overzicht(&*db(&staat)?, jaar)
}

/// Years to choose from for the costs overview, newest first.
#[tauri::command]
pub fn kosten_jaren(staat: State<'_, Staat>) -> Result<Vec<i32>, Fout> {
    kosten::jaren(&*db(&staat)?, datum::dit_jaar())
}

/// Turnover, costs and result per year.
#[tauri::command]
pub fn resultaat_overzicht(staat: State<'_, Staat>) -> Result<ResultaatOverzicht, Fout> {
    resultaat::overzicht(&*db(&staat)?)
}

/// Adds a cost entry; returns its year, so the screen can show that year.
#[tauri::command]
pub fn kost_toevoegen(staat: State<'_, Staat>, invoer: KostInvoer) -> Result<i32, Fout> {
    let conn = db(&staat)?;
    let id = kosten::voeg_toe(&conn, &invoer)?;
    kosten::jaar(&conn, id)
}

/// Changes a cost entry; returns its year, so the screen can show that year.
#[tauri::command]
pub fn kost_wijzigen(staat: State<'_, Staat>, id: i64, invoer: KostInvoer) -> Result<i32, Fout> {
    let conn = db(&staat)?;
    kosten::wijzig(&conn, id, &invoer)?;
    kosten::jaar(&conn, id)
}

#[tauri::command]
pub fn kost_verwijderen(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    kosten::verwijder(&*db(&staat)?, id)
}

/// A saved pdf: where, and whether the system viewer could open it.
#[derive(serde::Serialize)]
pub struct PdfOpgeslagen {
    pad: String,
    geopend: bool,
}

/// Renders invoice `id` as a pdf, saves it where the user chooses and opens it with
/// the system viewer. Returns `None` when the dialog is cancelled.
#[tauri::command]
pub async fn pdf_opslaan(
    app: tauri::AppHandle,
    staat: State<'_, Staat>,
    id: i64,
) -> Result<Option<PdfOpgeslagen>, Fout> {
    let (inhoud, naam) = {
        let factuur = weergave::haal(&*db(&staat)?, id)?;
        (pdf::render(&factuur)?, pdf::bestandsnaam(&factuur))
    };
    let Some(gekozen) = app
        .dialog()
        .file()
        .set_title("Pdf opslaan")
        .set_file_name(naam)
        .add_filter("Pdf", &["pdf"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let pad = gekozen
        .into_path()
        .map_err(|fout| Fout::Intern(format!("onbruikbaar bestandspad: {fout}")))?;
    std::fs::write(&pad, inhoud).map_err(|bron| Fout::Bestand {
        pad: pad.clone(),
        bron,
    })?;
    // The pdf is saved either way; a failure to open it is reported, not an error.
    let geopend = app
        .opener()
        .open_path(pad.to_string_lossy(), None::<&str>)
        .is_ok();
    Ok(Some(PdfOpgeslagen {
        pad: pad.display().to_string(),
        geopend,
    }))
}

/// Lets the user pick one or more yearly Moneybird exports, reads them and returns
/// what would be taken over. Returns `None` when the dialog is cancelled.
#[tauri::command]
pub async fn moneybird_kiezen(
    app: tauri::AppHandle,
    staat: State<'_, Staat>,
) -> Result<Option<Voorbeeld>, Fout> {
    let Some(gekozen) = app
        .dialog()
        .file()
        .set_title("Moneybird-export kiezen")
        .add_filter("Moneybird-export (zip)", &["zip"])
        .blocking_pick_files()
    else {
        return Ok(None);
    };
    let paden = gekozen
        .into_iter()
        .map(|pad| {
            pad.into_path()
                .map_err(|fout| Fout::Intern(format!("onbruikbaar bestandspad: {fout}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    *wachtend(&staat)? = None;
    let (voorbeeld, exports) = moneybird::voorbeeld(&*db(&staat)?, moneybird::lees(&paden))?;
    if !exports.is_empty() {
        *wachtend(&staat)? = Some(exports);
    }
    Ok(Some(voorbeeld))
}

/// Takes over the exports chosen with `moneybird_kiezen`.
#[tauri::command]
pub fn moneybird_overnemen(staat: State<'_, Staat>) -> Result<Overgenomen, Fout> {
    let exports = wachtend(&staat)?
        .take()
        .ok_or_else(|| Fout::Intern("er is geen Moneybird-export gekozen".to_string()))?;
    moneybird::neem_over(&mut *db(&staat)?, &staat.kopiemap, &exports)
}

fn wachtend<'a>(
    staat: &'a State<'_, Staat>,
) -> Result<MutexGuard<'a, Option<Vec<moneybird::Jaarexport>>>, Fout> {
    staat.moneybird.lock().map_err(|_| {
        Fout::Intern("de Moneybird-export is vergrendeld na een eerdere fout".to_string())
    })
}

/// Lets the user pick a receipt file and stores it with the cost entry.
/// Returns `None` when the dialog is cancelled.
#[tauri::command]
pub async fn bon_kiezen(
    app: tauri::AppHandle,
    staat: State<'_, Staat>,
    id: i64,
) -> Result<Option<BonType>, Fout> {
    let Some(gekozen) = app
        .dialog()
        .file()
        .set_title("Bon kiezen")
        .add_filter("Bon (PDF, JPG of PNG)", &["pdf", "jpg", "jpeg", "png"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let pad = gekozen
        .into_path()
        .map_err(|fout| Fout::Intern(format!("onbruikbaar bestandspad: {fout}")))?;
    kosten::laad_bon(&*db(&staat)?, id, &pad).map(Some)
}

/// Writes the receipt to the cache folder and opens it with the system viewer.
#[tauri::command]
pub fn bon_bekijken(app: tauri::AppHandle, staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    let map = app
        .path()
        .app_cache_dir()
        .map_err(|fout| Fout::Intern(format!("geen cachemap: {fout}")))?
        .join("bonnen");
    let pad = kosten::schrijf_bon(&*db(&staat)?, id, &map)?;
    app.opener()
        .open_path(pad.to_string_lossy(), None::<&str>)
        .map_err(|fout| Fout::Intern(format!("de bon kon niet worden geopend: {fout}")))
}

#[tauri::command]
pub fn bon_verwijderen(staat: State<'_, Staat>, id: i64) -> Result<(), Fout> {
    kosten::verwijder_bon(&*db(&staat)?, id)
}
