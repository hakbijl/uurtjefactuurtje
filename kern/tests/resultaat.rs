//! Result per year: turnover minus costs.

mod common;

use common::*;
use kern::kosten::{self, KostInvoer};
use kern::{facturen, omzet, resultaat};

fn kost(conn: &kern::Connection, datum: &str, bedrag: &str) {
    let invoer = KostInvoer {
        datum: datum.to_string(),
        omschrijving: "Bladmuziek".to_string(),
        bedrag: bedrag.to_string(),
    };
    kosten::voeg_toe(conn, &invoer).unwrap();
}

#[test]
fn resultaat_per_jaar_en_samen() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");

    let leeg = resultaat::overzicht(&conn).unwrap();
    assert_eq!(leeg.kop, "Resultaat");
    assert_eq!(leeg.totaal, "€ 0,00");
    assert!(leeg.jaren.is_empty());

    // 2024: costs only. 2025: an invoice and a credit invoice for part of another one.
    kost(&conn, "15-03-2024", "40,00");
    definitief(&mut conn, klant_id, "10-02-2025", &[("Les", "2", "100,00")]);
    let (id, _) = definitief(&mut conn, klant_id, "11-02-2025", &[("Les", "1", "50,00")]);
    let credit = facturen::crediteer(&mut conn, id, vandaag()).unwrap();
    facturen::maak_definitief(&mut conn, credit, &[]).unwrap();
    kost(&conn, "01-06-2025", "12,50");
    // A concept is no turnover.
    concept(&mut conn, klant_id, "12-02-2025", &[("Les", "1", "999,00")]);

    let overzicht = resultaat::overzicht(&conn).unwrap();
    assert_eq!(overzicht.kop, "Resultaat van 2024 tot en met 2026");
    let rijen: Vec<_> = overzicht
        .jaren
        .iter()
        .map(|j| {
            (
                j.jaar,
                j.omzet.as_str(),
                j.kosten.as_str(),
                j.resultaat.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rijen,
        [
            (2026, "€ -50,00", "€ 0,00", "€ -50,00"),
            (2025, "€ 250,00", "€ 12,50", "€ 237,50"),
            (2024, "€ 0,00", "€ 40,00", "€ -40,00"),
        ]
    );
    assert_eq!(overzicht.totaal, "€ 147,50");
    assert_eq!(omzet::jaaromzet(&conn, 2025).unwrap(), 25_000);
}
