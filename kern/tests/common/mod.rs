//! Fixtures shared by the integration tests.
// Each test binary uses a different subset of these helpers.
#![allow(dead_code)]

use kern::facturen::{self, ConceptInvoer, RegelInvoer};
use kern::instellingen::{self, Veld};
use kern::klanten::{self, KlantInvoer};
use kern::{Connection, datum, db};

/// In-memory database with complete own details.
pub fn database() -> Connection {
    let conn = db::open_in_geheugen().unwrap();
    for (veld, waarde) in [
        (Veld::Bedrijfsnaam, "Muziekles Jansen"),
        (Veld::Naam, "Julia Jansen"),
        (Veld::Adres, "Dorpsstraat 1"),
        (Veld::Postcode, "1234 AB"),
        (Veld::Plaats, "Ergens"),
        (Veld::Kvk, "12345678"),
        (Veld::Iban, "NL91 ABNA 0417 1643 00"),
        (Veld::Tenaamstelling, "J. Jansen"),
    ] {
        instellingen::bewaar_veld(&conn, veld, waarde).unwrap();
    }
    conn
}

pub fn klant(conn: &Connection, naam: &str) -> i64 {
    klanten::voeg_toe(conn, &klant_invoer(naam, "Kerkstraat 5")).unwrap()
}

pub fn klant_invoer(naam: &str, adres: &str) -> KlantInvoer {
    KlantInvoer {
        naam: naam.to_string(),
        tav: String::new(),
        adres: adres.to_string(),
        postcode: "5678 CD".to_string(),
        plaats: "Elders".to_string(),
        email: String::new(),
    }
}

/// Concept input; `regels` are (description, quantity, unit price) as typed.
pub fn concept_invoer(klant_id: i64, datum: &str, regels: &[(&str, &str, &str)]) -> ConceptInvoer {
    ConceptInvoer {
        klant_id: Some(klant_id),
        factuurdatum: datum.to_string(),
        leverdatum: datum.to_string(),
        regels: regels
            .iter()
            .map(|(omschrijving, aantal, stukprijs)| RegelInvoer {
                omschrijving: omschrijving.to_string(),
                aantal: aantal.to_string(),
                stukprijs: stukprijs.to_string(),
            })
            .collect(),
    }
}

/// Date passed as "today" when a test saves a concept.
pub fn vandaag() -> chrono::NaiveDate {
    datum::parse("01-01-2026").unwrap()
}

/// Saves `invoer` as a concept (new when `id` is None) and asserts that all of it
/// was stored.
pub fn bewaar(conn: &mut Connection, id: Option<i64>, invoer: &ConceptInvoer) -> i64 {
    let bewaard = facturen::bewaar_concept(conn, id, invoer, vandaag()).unwrap();
    assert_eq!(bewaard.fouten, []);
    bewaard.id
}

pub fn concept(
    conn: &mut Connection,
    klant_id: i64,
    datum: &str,
    regels: &[(&str, &str, &str)],
) -> i64 {
    bewaar(conn, None, &concept_invoer(klant_id, datum, regels))
}

/// Final invoice without warnings; returns (id, number).
pub fn definitief(
    conn: &mut Connection,
    klant_id: i64,
    datum: &str,
    regels: &[(&str, &str, &str)],
) -> (i64, String) {
    let id = concept(conn, klant_id, datum, regels);
    let nummer = facturen::maak_definitief(conn, id, &[]).unwrap();
    (id, nummer)
}

pub fn totaal_centen(conn: &Connection, id: i64) -> i64 {
    conn.query_row(
        "SELECT totaal_centen FROM facturen WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .unwrap()
}

/// Text of a pdf per page, with runs of whitespace collapsed to one space.
pub fn pdf_paginas(pdf: &[u8]) -> Vec<String> {
    pdf_extract::extract_text_from_mem_by_pages(pdf)
        .unwrap()
        .iter()
        .map(|pagina| pagina.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

pub fn pdf_tekst(pdf: &[u8]) -> String {
    pdf_paginas(pdf).join(" ")
}
