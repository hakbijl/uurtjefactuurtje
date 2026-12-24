//! Reads one yearly Moneybird export (a zip file ending in the year, such as
//! `..._2025.zip`) into the clients, invoices and costs this program keeps.
//!
//! Used from the export:
//! - `sales_invoices/*.xlsx`: one row per sales invoice
//! - `sales_invoices_details/*.xlsx`: one row per invoice line
//! - `contacts/*.xlsx`: the contacts, for the clients on those invoices
//! - `profit_loss/*.xlsx`: which ledger accounts are costs
//! - `ledger_accounts/*.xlsx`: the bookings per ledger account, for the costs

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use calamine::Data;
use chrono::{Datelike, NaiveDate};
use zip::ZipArchive;

use super::blad::{self, Blad, Tabel};
use crate::{datum, geld};

/// The parts of one yearly export this program takes over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jaarexport {
    pub jaar: i32,
    /// File name, used in messages.
    pub bestand: String,
    /// Only the clients that appear on `facturen`.
    pub klanten: Vec<Klant>,
    pub facturen: Vec<Factuur>,
    pub kosten: Vec<Kost>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Klant {
    pub moneybird_id: String,
    pub naam: String,
    pub tav: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub email: String,
    pub gearchiveerd: bool,
}

/// A sent sales invoice, with the client details as printed on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Factuur {
    pub moneybird_id: String,
    pub nummer: String,
    pub factuurdatum: NaiveDate,
    pub vervaldatum: NaiveDate,
    pub betaald_op: Option<NaiveDate>,
    /// Moneybird id of the client, see `Klant::moneybird_id`.
    pub klant: String,
    pub klant_naam: String,
    pub klant_adres: String,
    pub klant_postcode: String,
    pub klant_plaats: String,
    pub regels: Vec<Regel>,
    pub totaal_centen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    pub omschrijving: String,
    pub aantal_duizendsten: i64,
    pub stukprijs_centen: i64,
    pub regeltotaal_centen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kost {
    pub datum: NaiveDate,
    pub omschrijving: String,
    pub bedrag_centen: i64,
}

/// Largest sheet read from an export; real ones are a few hundred kB at most.
const MAX_BLAD_BYTES: u64 = 50 * 1024 * 1024;

/// Moneybird invoices that were never sent.
const NIET_VERSTUURD: &[&str] = &["draft", "scheduled"];

/// The first year taken over. The kleineondernemersregeling this program is made for
/// (exempt from btw, revenue limit) exists since 1 January 2020; before that, invoices
/// carried btw.
pub const EERSTE_JAAR: i32 = 2020;

/// Moneybird allows unit prices with more decimals than cents, such as € 27,375.
const PRIJSDECIMALEN: usize = 4;

/// The file name of `pad`, used in messages.
pub fn bestandsnaam(pad: &Path) -> String {
    pad.file_name()
        .map(|naam| naam.to_string_lossy().into_owned())
        .unwrap_or_else(|| pad.display().to_string())
}

/// Reads the export at `pad`. Fails with every problem found, so the user sees them
/// all at once.
pub fn lees(pad: &Path) -> Result<Jaarexport, Vec<String>> {
    let bestand = bestandsnaam(pad);
    let jaar = jaar_uit_naam(&bestand).ok_or_else(|| {
        vec![
            "De naam eindigt niet op een jaartal, zoals bij een jaarexport van Moneybird \
             (..._2025.zip)."
                .to_string(),
        ]
    })?;
    if jaar < EERSTE_JAAR {
        return Err(vec![format!(
            "Jaren vóór {EERSTE_JAAR} worden niet overgenomen: de kleineondernemersregeling \
             (KOR) zonder btw bestaat pas sinds {EERSTE_JAAR}."
        )]);
    }
    let bestand_open = File::open(pad)
        .map_err(|fout| vec![format!("Het bestand kan niet worden geopend ({fout}).")])?;
    let mut zip =
        ZipArchive::new(bestand_open).map_err(|_| vec!["Dit is geen zip-bestand.".to_string()])?;
    let mut lees_blad = |map: &str| lees_blad(&mut zip, map);
    let bladen = (|| {
        Ok::<_, String>((
            lees_blad("sales_invoices")?,
            lees_blad("sales_invoices_details")?,
            lees_blad("contacts")?,
            lees_blad("profit_loss")?,
            lees_blad("ledger_accounts")?,
        ))
    })();
    let (facturenblad, regelblad, contactenblad, resultatenblad, grootboekblad) =
        bladen.map_err(|melding| vec![melding])?;

    let contacten = lees_contacten(&contactenblad).map_err(|m| vec![m]);
    let facturen = lees_facturen(&facturenblad, &regelblad, jaar);
    let kosten = lees_kosten(&resultatenblad, &grootboekblad).map_err(|m| vec![m]);
    let (contacten, facturen, kosten) = match (contacten, facturen, kosten) {
        (Ok(c), Ok(f), Ok(k)) => (c, f, k),
        (c, f, k) => {
            return Err([c.err(), f.err(), k.err()]
                .into_iter()
                .flatten()
                .flatten()
                .collect());
        }
    };

    let mut problemen = Vec::new();
    let mut klanten = Vec::new();
    let mut gezien = HashSet::new();
    let mut gekoppeld = Vec::with_capacity(facturen.len());
    for (klantnummer, mut factuur) in facturen {
        // A contact deleted in Moneybird is missing from the export; the invoice still
        // has the name and address it was sent to.
        let contact = match contacten.get(&klantnummer) {
            Some(contact) => contact.clone(),
            None if factuur.klant_naam.is_empty() => {
                problemen.push(format!(
                    "Factuur {} heeft geen klant: klantnummer {klantnummer} staat niet bij \
                     de contacten.",
                    factuur.nummer
                ));
                continue;
            }
            None => Klant {
                moneybird_id: format!("klantnummer {klantnummer}"),
                naam: factuur.klant_naam.clone(),
                tav: String::new(),
                adres: factuur.klant_adres.clone(),
                postcode: factuur.klant_postcode.clone(),
                plaats: factuur.klant_plaats.clone(),
                email: String::new(),
                gearchiveerd: false,
            },
        };
        factuur.klant = contact.moneybird_id.clone();
        if factuur.klant_naam.is_empty() {
            factuur.klant_naam = contact.naam.clone();
        }
        if gezien.insert(contact.moneybird_id.clone()) {
            let mut klant = contact;
            if klant.naam.is_empty() {
                klant.naam = factuur.klant_naam.clone();
            }
            klanten.push(klant);
        }
        gekoppeld.push(factuur);
    }
    if !problemen.is_empty() {
        return Err(problemen);
    }
    Ok(Jaarexport {
        jaar,
        bestand,
        klanten,
        facturen: gekoppeld,
        kosten,
    })
}

/// The year at the end of a file name such as "naam_2025.zip".
pub fn jaar_uit_naam(bestand: &str) -> Option<i32> {
    let zonder = bestand
        .strip_suffix(".zip")
        .or_else(|| bestand.strip_suffix(".ZIP"))?;
    let jaar = zonder.get(zonder.len().checked_sub(4)?..)?;
    if !jaar.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    jaar.parse()
        .ok()
        .filter(|jaar| (1900..=2999).contains(jaar))
}

/// Reads the first xlsx file in folder `map` of the export.
fn lees_blad<R: Read + std::io::Seek>(zip: &mut ZipArchive<R>, map: &str) -> Result<Blad, String> {
    let naam = zip
        .file_names()
        .filter_map(Result::ok)
        .filter(|naam| {
            naam.ends_with(".xlsx")
                && naam
                    .rsplit_once('/')
                    .is_some_and(|(pad, _)| pad == map || pad.ends_with(&format!("/{map}")))
        })
        .min()
        .map(|naam| naam.into_owned())
        .ok_or_else(|| format!("De map {map} ontbreekt. Is dit een jaarexport van Moneybird?"))?;
    let bestand = zip
        .by_name(&naam)
        .map_err(|fout| format!("{naam} kan niet worden gelezen ({fout})."))?;
    if bestand.size() > MAX_BLAD_BYTES {
        return Err(format!("{naam} is te groot."));
    }
    let mut inhoud = Vec::new();
    bestand
        .take(MAX_BLAD_BYTES + 1)
        .read_to_end(&mut inhoud)
        .map_err(|fout| format!("{naam} kan niet worden gelezen ({fout})."))?;
    if inhoud.len() as u64 > MAX_BLAD_BYTES {
        return Err(format!("{naam} is te groot."));
    }
    Blad::lees(&naam, inhoud)
}

/// Contacts by customer number ("klantnummer" on the invoices).
fn lees_contacten(blad: &Blad) -> Result<HashMap<String, Klant>, String> {
    let tabel = Tabel::nieuw(
        blad,
        &[
            "id",
            "customer_id",
            "company_name",
            "firstname",
            "lastname",
            "email",
            "address1",
            "address2",
            "zipcode",
            "city",
            "attention",
            "archived",
        ],
    )?;
    let mut contacten = HashMap::new();
    for rij in tabel.rijen() {
        let persoon = [rij.tekst("firstname"), rij.tekst("lastname")]
            .into_iter()
            .filter(|deel| !deel.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let bedrijf = rij.tekst("company_name");
        contacten.insert(
            rij.tekst("customer_id"),
            Klant {
                moneybird_id: rij.tekst("id"),
                naam: if bedrijf.is_empty() { persoon } else { bedrijf },
                tav: rij.tekst("attention"),
                adres: adres(&rij.tekst("address1"), &rij.tekst("address2")),
                postcode: rij.tekst("zipcode"),
                plaats: rij.tekst("city"),
                email: rij.tekst("email"),
                gearchiveerd: rij.tekst("archived") == "true",
            },
        );
    }
    Ok(contacten)
}

fn adres(regel1: &str, regel2: &str) -> String {
    [regel1, regel2]
        .into_iter()
        .filter(|deel| !deel.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sent invoices of `jaar`, each with the customer number of its client.
fn lees_facturen(
    facturenblad: &Blad,
    regelblad: &Blad,
    jaar: i32,
) -> Result<Vec<(String, Factuur)>, Vec<String>> {
    let facturentabel = Tabel::nieuw(
        facturenblad,
        &[
            "id",
            "factuurnummer",
            "status",
            "factuurdatum",
            "vervaldatum",
            "contact",
            "klantnummer",
            "totale korting",
            "btw",
            "totaalprijs inclusief btw",
            "Adres",
            "2e Adresregel",
            "Postcode",
            "Plaats",
            "betaald op",
        ],
    )
    .map_err(|m| vec![m])?;
    let regeltabel = Tabel::nieuw(
        regelblad,
        &[
            "id",
            "aantal (decimaal)",
            "omschrijving",
            "prijs",
            "totaalprijs exclusief btw",
            "btw",
        ],
    )
    .map_err(|m| vec![m])?;
    let mut regels_per_factuur: HashMap<String, Vec<_>> = HashMap::new();
    for rij in regeltabel.rijen() {
        regels_per_factuur
            .entry(rij.tekst("id"))
            .or_default()
            .push(rij);
    }

    let mut problemen = Vec::new();
    let mut met_btw = Vec::new();
    let mut facturen = Vec::new();
    for rij in facturentabel.rijen() {
        if NIET_VERSTUURD.contains(&rij.tekst("status").as_str()) {
            continue;
        }
        let nummer = rij.tekst("factuurnummer");
        let regels = regels_per_factuur
            .get(&rij.tekst("id"))
            .map(Vec::as_slice)
            .unwrap_or_default();
        // An invoice with btw is reported for that alone: without btw, its other
        // amounts do not add up anyway.
        if !is_nul(rij.cel("btw")) || regels.iter().any(|regel| !is_nul(regel.cel("btw"))) {
            met_btw.push(nummer);
            continue;
        }
        let mut fouten = Vec::new();
        let datumveld = |kolom: &str, fouten: &mut Vec<String>| {
            blad::datum(rij.cel(kolom)).unwrap_or_else(|()| {
                fouten.push(format!("Factuur {nummer} heeft een onleesbare {kolom}."));
                None
            })
        };
        let factuurdatum = datumveld("factuurdatum", &mut fouten);
        let vervaldatum = datumveld("vervaldatum", &mut fouten);
        let betaald_op = datumveld("betaald op", &mut fouten);
        let Some(factuurdatum) = factuurdatum else {
            if fouten.is_empty() {
                fouten.push(format!("Factuur {nummer} heeft geen factuurdatum."));
            }
            problemen.extend(fouten);
            continue;
        };
        if factuurdatum.year() != jaar {
            fouten.push(format!(
                "Factuur {nummer} is van {}, niet uit {jaar}.",
                datum::toon(factuurdatum)
            ));
        }
        if !nummer_past(&nummer, factuurdatum.year()) {
            fouten.push(format!(
                "Factuur {nummer:?} heeft een nummer dat dit programma niet kent. \
                 Het verwacht nummers als {jaar}-0001."
            ));
        }
        if facturentabel.heeft("valuta") && !matches!(rij.tekst("valuta").as_str(), "" | "EUR") {
            fouten.push(format!("Factuur {nummer} is niet in euro."));
        }
        let met_korting = !is_nul(rij.cel("totale korting"));
        let totaal = bedrag(
            rij.cel("totaalprijs inclusief btw"),
            2,
            &nummer,
            "het totaal",
            &mut fouten,
        );
        let regels = lees_regels(regels, &nummer, met_korting, &mut fouten);
        let som = geld::som(regels.iter().map(|r| r.regeltotaal_centen)).ok();
        if let (Some(totaal), Some(som)) = (totaal, som)
            && fouten.is_empty()
            && totaal != som
        {
            fouten.push(format!(
                "De regels van factuur {nummer} tellen op tot {}, maar het totaal is {}.",
                geld::formatteer_bedrag(som),
                geld::formatteer_bedrag(totaal)
            ));
        }
        if !fouten.is_empty() {
            problemen.extend(fouten);
            continue;
        }
        facturen.push((
            rij.tekst("klantnummer"),
            Factuur {
                moneybird_id: rij.tekst("id"),
                nummer,
                factuurdatum,
                vervaldatum: vervaldatum.unwrap_or(factuurdatum),
                betaald_op,
                klant: String::new(),
                klant_naam: rij.tekst("contact"),
                klant_adres: adres(&rij.tekst("Adres"), &rij.tekst("2e Adresregel")),
                klant_postcode: rij.tekst("Postcode"),
                klant_plaats: rij.tekst("Plaats"),
                regels,
                totaal_centen: totaal.unwrap_or_default(),
            },
        ));
    }
    if !met_btw.is_empty() {
        problemen.push(format!(
            "Op factuur {} staat btw, en dit programma kent geen btw.",
            met_btw.join(", ")
        ));
    }
    if problemen.is_empty() {
        Ok(facturen)
    } else {
        Err(problemen)
    }
}

/// The lines of invoice `nummer`. With a discount, Moneybird's line totals are lower
/// than quantity times price: the lines keep their own price and one extra line
/// "Korting" holds the difference, so the invoice total stays the same.
fn lees_regels(
    rijen: &[blad::Rij<'_>],
    nummer: &str,
    met_korting: bool,
    fouten: &mut Vec<String>,
) -> Vec<Regel> {
    if rijen.is_empty() {
        fouten.push(format!("Factuur {nummer} heeft geen regels."));
        return Vec::new();
    }
    let mut regels = Vec::new();
    let mut korting = 0_i64;
    for (index, rij) in rijen.iter().enumerate() {
        let waar = format!("regel {} van factuur {nummer}", index + 1);
        let aantal = blad::decimaal(rij.cel("aantal (decimaal)"), 3)
            .ok()
            .flatten();
        let prijs = bedrag(rij.cel("prijs"), PRIJSDECIMALEN, &waar, "de prijs", fouten);
        let moneybird_totaal = bedrag(
            rij.cel("totaalprijs exclusief btw"),
            2,
            &waar,
            "het totaal",
            fouten,
        );
        let Some(aantal) = aantal else {
            fouten.push(format!(
                "Het aantal op {waar} is leeg of heeft meer dan 3 decimalen."
            ));
            continue;
        };
        let (Some(prijs), Some(moneybird_totaal)) = (prijs, moneybird_totaal) else {
            continue;
        };
        // The price has PRIJSDECIMALEN decimals; the line keeps it rounded to cents.
        let schaal = 10_i128.pow(PRIJSDECIMALEN as u32 - 2);
        let product = i128::from(aantal) * i128::from(prijs);
        let (Some(regeltotaal), Some(prijs)) = (
            afgerond(product, 1_000 * schaal),
            afgerond(i128::from(prijs), schaal),
        ) else {
            fouten.push(format!("Het bedrag op {waar} is te groot."));
            continue;
        };
        if met_korting {
            korting += moneybird_totaal - regeltotaal;
        } else if regeltotaal != moneybird_totaal {
            fouten.push(format!(
                "Op {waar} is {} × {} niet {}.",
                geld::formatteer_aantal(aantal),
                geld::formatteer_bedrag(prijs),
                geld::formatteer_bedrag(moneybird_totaal)
            ));
            continue;
        }
        let omschrijving = rij
            .tekst("omschrijving")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        regels.push(Regel {
            omschrijving: if omschrijving.is_empty() {
                "(geen omschrijving)".to_string()
            } else {
                omschrijving
            },
            aantal_duizendsten: aantal,
            stukprijs_centen: prijs,
            regeltotaal_centen: regeltotaal,
        });
    }
    if korting != 0 {
        regels.push(Regel {
            omschrijving: "Korting".to_string(),
            aantal_duizendsten: 1_000,
            stukprijs_centen: korting,
            regeltotaal_centen: korting,
        });
    }
    regels
}

/// `teller / noemer` rounded half away from zero, as `geld::regeltotaal` rounds;
/// `None` when it does not fit.
fn afgerond(teller: i128, noemer: i128) -> Option<i64> {
    let mut uitkomst = teller / noemer;
    if (teller % noemer).abs() * 2 >= noemer {
        uitkomst += teller.signum();
    }
    i64::try_from(uitkomst).ok()
}

/// An amount in units of 10^-`decimalen` euro; reports an empty or unreadable cell as
/// a problem.
fn bedrag(
    cel: &Data,
    decimalen: usize,
    waar: &str,
    wat: &str,
    fouten: &mut Vec<String>,
) -> Option<i64> {
    match blad::decimaal(cel, decimalen) {
        Ok(Some(centen)) => Some(centen),
        Ok(None) => {
            fouten.push(format!("Bij {waar} ontbreekt {wat}."));
            None
        }
        Err(()) => {
            fouten.push(format!(
                "Bij {waar} is {wat} geen geldig bedrag: {}.",
                blad::tekst(cel)
            ));
            None
        }
    }
}

/// Empty, 0, or 0.00: no btw or no discount. Anything else, also text, counts as set.
fn is_nul(cel: &Data) -> bool {
    matches!(blad::decimaal(cel, 0), Ok(None) | Ok(Some(0)))
}

/// Whether `nummer` has the form "JJJJ-N", with year `jaar` and one or more digits:
/// Moneybird numbers can be "2020-01" as well as "2025-0001".
fn nummer_past(nummer: &str, jaar: i32) -> bool {
    nummer.split_once('-').is_some_and(|(j, n)| {
        j == jaar.to_string() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The costs of the year. The profit and loss sheet lists the cost accounts
/// ("-- Naam [4100]") between "Kosten" and "Totaal kosten"; the ledger sheet has the
/// bookings per account. Bookings with the same reference (one purchase invoice) become
/// one cost entry, with the btw booked on "Te vorderen btw" for that reference added,
/// because the program keeps amounts including btw.
fn lees_kosten(resultaten: &Blad, grootboek: &Blad) -> Result<Vec<Kost>, String> {
    let kostenrekeningen = kostenrekeningen(resultaten);
    let mut kosten: Vec<(String, Vec<Boeking>)> = Vec::new();
    let mut btw: HashMap<String, i64> = HashMap::new();
    for (rekening, boeking) in boekingen(grootboek)? {
        if rekening.naam.to_lowercase().starts_with("te vorderen btw") {
            if !boeking.kenmerk.is_empty() {
                *btw.entry(boeking.kenmerk.clone()).or_default() += boeking.bedrag_centen;
            }
        } else if kostenrekeningen.contains(&rekening.code) {
            match kosten
                .iter_mut()
                .find(|(kenmerk, _)| !kenmerk.is_empty() && *kenmerk == boeking.kenmerk)
            {
                Some((_, groep)) => groep.push(boeking),
                None => kosten.push((boeking.kenmerk.clone(), vec![boeking])),
            }
        }
    }
    Ok(kosten
        .into_iter()
        .filter_map(|(kenmerk, groep)| {
            let bedrag = groep.iter().map(|b| b.bedrag_centen).sum::<i64>()
                + btw.get(&kenmerk).copied().unwrap_or_default();
            let omschrijving = match groep.as_slice() {
                [enige] if !enige.omschrijving.is_empty() => enige.omschrijving.clone(),
                _ if !kenmerk.is_empty() => kenmerk.clone(),
                _ => "Kosten uit Moneybird".to_string(),
            };
            (bedrag != 0).then(|| Kost {
                datum: groep[0].datum,
                omschrijving,
                bedrag_centen: bedrag,
            })
        })
        .collect())
}

/// Codes of the cost accounts in the profit and loss sheet.
fn kostenrekeningen(blad: &Blad) -> HashSet<String> {
    let mut codes = HashSet::new();
    let mut in_kosten = false;
    for rij in &blad.rijen {
        let eerste = rij.first().map(blad::tekst).unwrap_or_default();
        match eerste.as_str() {
            "Kosten" => in_kosten = true,
            tekst if tekst.starts_with("Totaal kosten") => in_kosten = false,
            tekst if in_kosten => {
                if let Some(code) = tussen(tekst, '[', ']') {
                    codes.insert(code);
                }
            }
            _ => {}
        }
    }
    codes
}

struct Rekening {
    naam: String,
    code: String,
}

struct Boeking {
    datum: NaiveDate,
    kenmerk: String,
    omschrijving: String,
    bedrag_centen: i64,
}

/// All bookings in the ledger sheet, with their account. The sheet has one section
/// per account: a title row "Naam (code)", a row of column names, the bookings and a
/// row "Totaal".
fn boekingen(blad: &Blad) -> Result<Vec<(std::rc::Rc<Rekening>, Boeking)>, String> {
    let mut uit = Vec::new();
    let mut rekening: Option<std::rc::Rc<Rekening>> = None;
    let mut kolommen: HashMap<String, usize> = HashMap::new();
    for rij in &blad.rijen {
        let teksten: Vec<String> = rij.iter().map(blad::tekst).collect();
        let eerste = teksten.first().cloned().unwrap_or_default();
        if teksten.iter().skip(1).all(String::is_empty) {
            if let Some(code) = tussen(&eerste, '(', ')') {
                let naam = eerste[..eerste.rfind('(').unwrap_or(0)].trim().to_string();
                rekening = Some(std::rc::Rc::new(Rekening { naam, code }));
                kolommen.clear();
            }
            continue;
        }
        if eerste == "Boekdatum" {
            kolommen = teksten
                .iter()
                .enumerate()
                .map(|(index, naam)| (naam.clone(), index))
                .collect();
            continue;
        }
        if eerste == "Totaal" {
            rekening = None;
            continue;
        }
        let Some(huidig) = &rekening else { continue };
        let cel = |naam: &str| {
            kolommen
                .get(naam)
                .and_then(|&index| rij.get(index))
                .unwrap_or(&Data::Empty)
        };
        let tekst = |naam: &str| blad::tekst(cel(naam));
        let waar = format!("{} ({}), {}", huidig.naam, huidig.code, tekst("Kenmerk"));
        let datum = blad::datum(cel("Factuurdatum"))
            .ok()
            .flatten()
            .or_else(|| blad::datum(cel("Boekdatum")).ok().flatten())
            .ok_or_else(|| format!("In {} heeft een boeking bij {waar} geen datum.", blad.naam))?;
        let bedrag = blad::decimaal(cel("Bedrag"), 2)
            .ok()
            .flatten()
            .ok_or_else(|| format!("In {} heeft een boeking bij {waar} geen bedrag.", blad.naam))?;
        uit.push((
            std::rc::Rc::clone(huidig),
            Boeking {
                datum,
                kenmerk: tekst("Kenmerk"),
                omschrijving: tekst("Omschrijving"),
                bedrag_centen: bedrag,
            },
        ));
    }
    Ok(uit)
}

/// The text between the last `open` and the `sluit` after it: "Kosten [4100]" gives 4100.
fn tussen(tekst: &str, open: char, sluit: char) -> Option<String> {
    let begin = tekst.rfind(open)? + open.len_utf8();
    let lengte = tekst[begin..].find(sluit)?;
    let binnen = tekst[begin..begin + lengte].trim();
    (!binnen.is_empty()).then(|| binnen.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaar_uit_bestandsnaam() {
        assert_eq!(jaar_uit_naam("muziek_2025.zip"), Some(2025));
        assert_eq!(jaar_uit_naam("2024.ZIP"), Some(2024));
        assert_eq!(jaar_uit_naam("muziek.zip"), None);
        assert_eq!(jaar_uit_naam("muziek_2025.xlsx"), None);
    }

    #[test]
    fn nummers() {
        assert!(nummer_past("2025-0001", 2025));
        assert!(nummer_past("2025-001", 2025));
        assert!(!nummer_past("2024-0001", 2025));
        assert!(!nummer_past("F2025-0001", 2025));
        assert!(nummer_past("2025-01", 2025));
        assert!(!nummer_past("2025-", 2025));
    }

    #[test]
    fn code_tussen_haken() {
        assert_eq!(
            tussen("-- Kantoorkosten [4100]", '[', ']'),
            Some("4100".into())
        );
        assert_eq!(tussen("Debiteuren (1300)", '(', ')'), Some("1300".into()));
        assert_eq!(tussen("Kosten", '[', ']'), None);
    }
}
