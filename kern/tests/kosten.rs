//! Costs: yearly overview, validation and receipts.

use kern::kosten::{self, BonType, KostInvoer};
use kern::{Fout, db};

fn invoer(datum: &str, omschrijving: &str, bedrag: &str) -> KostInvoer {
    KostInvoer {
        datum: datum.to_string(),
        omschrijving: omschrijving.to_string(),
        bedrag: bedrag.to_string(),
    }
}

fn velden(fout: Fout) -> Vec<String> {
    let Fout::Validatie(velden) = fout else {
        panic!("expected a validation error, got {fout:?}");
    };
    velden.into_iter().map(|v| v.veld).collect()
}

#[test]
fn overzicht_per_jaar_met_totaal() {
    let conn = db::open_in_geheugen().unwrap();
    kosten::voeg_toe(&conn, &invoer("31-12-2025", "Snaren", "12,50")).unwrap();
    let id = kosten::voeg_toe(&conn, &invoer("01-01-2026", "Bladmuziek", "30")).unwrap();
    kosten::voeg_toe(&conn, &invoer("15-03-2026", "Treinkaartje", "1.234,56")).unwrap();

    let overzicht = kosten::overzicht(&conn, 2026).unwrap();
    assert_eq!(overzicht.totaal, "€ 1.264,56");
    let omschrijvingen: Vec<&str> = overzicht
        .kosten
        .iter()
        .map(|k| k.omschrijving.as_str())
        .collect();
    assert_eq!(omschrijvingen, ["Treinkaartje", "Bladmuziek"]);
    assert_eq!(overzicht.kosten[1].datum, "01-01-2026");
    assert_eq!(overzicht.kosten[1].bedrag_invoer, "30,00");
    assert_eq!(kosten::overzicht(&conn, 2025).unwrap().totaal, "€ 12,50");
    assert_eq!(kosten::jaren(&conn, 2027).unwrap(), [2027, 2026, 2025]);

    kosten::wijzig(&conn, id, &invoer("02-01-2026", "Bladmuziek", "-5")).unwrap();
    assert_eq!(kosten::overzicht(&conn, 2026).unwrap().totaal, "€ 1.229,56");
    assert_eq!(kosten::jaar(&conn, id).unwrap(), 2026);
    kosten::verwijder(&conn, id).unwrap();
    assert_eq!(kosten::overzicht(&conn, 2026).unwrap().kosten.len(), 1);
    assert!(matches!(
        kosten::verwijder(&conn, id),
        Err(Fout::NietGevonden { .. })
    ));
    assert!(matches!(
        kosten::jaar(&conn, id),
        Err(Fout::NietGevonden { .. })
    ));
}

#[test]
fn ongeldige_invoer_per_veld() {
    let conn = db::open_in_geheugen().unwrap();
    let fout = kosten::voeg_toe(&conn, &invoer("31-02-2026", " ", "12.50")).unwrap_err();
    assert_eq!(velden(fout), ["datum", "omschrijving", "bedrag"]);
    let fout = kosten::voeg_toe(&conn, &invoer("01-02-2026", "Niets", "0,00")).unwrap_err();
    assert_eq!(velden(fout), ["bedrag"]);
}

#[test]
fn bon_opslaan_openen_en_verwijderen() {
    let conn = db::open_in_geheugen().unwrap();
    let id = kosten::voeg_toe(&conn, &invoer("01-02-2026", "Snaren", "12,50")).unwrap();
    let map = tempfile::tempdir().unwrap();

    let onbekend = map.path().join("bon.exe");
    std::fs::write(&onbekend, b"MZ\x90\x00").unwrap();
    assert_eq!(
        velden(kosten::laad_bon(&conn, id, &onbekend).unwrap_err()),
        ["bon"]
    );

    let pdf = map.path().join("bon.pdf");
    std::fs::write(&pdf, b"%PDF-1.7 rest").unwrap();
    assert_eq!(kosten::laad_bon(&conn, id, &pdf).unwrap(), BonType::Pdf);
    assert_eq!(
        kosten::overzicht(&conn, 2026).unwrap().kosten[0].bon,
        Some(BonType::Pdf)
    );

    let uit = map.path().join("bonnen");
    let geschreven = kosten::schrijf_bon(&conn, id, &uit).unwrap();
    assert_eq!(geschreven, uit.join(format!("bon-{id}.pdf")));
    assert_eq!(std::fs::read(&geschreven).unwrap(), b"%PDF-1.7 rest");

    kosten::verwijder_bon(&conn, id).unwrap();
    assert_eq!(kosten::overzicht(&conn, 2026).unwrap().kosten[0].bon, None);
    assert!(matches!(
        kosten::schrijf_bon(&conn, id, &uit),
        Err(Fout::NietGevonden { .. })
    ));
}

#[test]
fn bonsoorten_herkennen() {
    assert_eq!(
        kosten::herken_bon(b"\xFF\xD8\xFF\xE0").unwrap(),
        BonType::Jpg
    );
    assert_eq!(
        kosten::herken_bon(b"\x89PNG\r\n\x1a\nrest").unwrap(),
        BonType::Png
    );
    assert!(kosten::herken_bon(&vec![b'%'; 10 * 1024 * 1024 + 1]).is_err());
}
