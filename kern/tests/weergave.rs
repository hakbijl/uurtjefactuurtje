//! Invoice list and invoice view as shown in the interface.

mod common;

use common::*;
use kern::facturen::{self, Status};
use kern::weergave::{self, Filter};
use kern::{Fout, datum, omzet};

#[test]
fn lijst_filtert_en_toont_status() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let (betaald, _) = definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);
    facturen::markeer_betaald(&conn, betaald, "12-03-2026").unwrap();
    let (open, _) = definitief(&mut conn, klant_id, "11-03-2026", &[("Les", "2", "40")]);
    let concept = concept(&mut conn, klant_id, "12-03-2026", &[("Les", "1", "40")]);

    let ids = |filter| -> Vec<i64> {
        weergave::lijst(&conn, filter)
            .unwrap()
            .iter()
            .map(|f| f.id)
            .collect()
    };
    assert_eq!(ids(Filter::Alle), [concept, open, betaald]);
    assert_eq!(ids(Filter::Concept), [concept]);
    assert_eq!(ids(Filter::Openstaand), [open]);
    assert_eq!(ids(Filter::Betaald), [betaald]);

    let alle = weergave::lijst(&conn, Filter::Alle).unwrap();
    let teksten: Vec<&str> = alle.iter().map(|f| f.status_tekst.as_str()).collect();
    assert_eq!(
        teksten,
        ["Concept", "Niet betaald", "Betaald op 12-03-2026"]
    );
    assert_eq!(alle[1].nummer.as_deref(), Some("2026-0002"));
    assert_eq!(alle[1].totaal, "€ 80,00");
    assert_eq!(alle[1].klant, "Koor De Lijster");
}

#[test]
fn weergave_van_concept_en_creditfactuur() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let id = concept(&mut conn, klant_id, "10-03-2026", &[("Les", "1,5", "40")]);

    let concept = weergave::haal(&conn, id).unwrap();
    assert_eq!(concept.status, Status::Concept);
    assert_eq!(concept.nummer, None);
    assert_eq!(concept.vervaldatum, "09-04-2026");
    assert_eq!(concept.regels[0].aantal, "1,5");
    assert_eq!(concept.regels[0].stukprijs_invoer, "40,00");
    assert_eq!(concept.regels[0].regeltotaal, "€ 60,00");
    assert_eq!(concept.eigen.kvk, "12345678");

    facturen::maak_definitief(&mut conn, id, &[]).unwrap();
    let credit_id =
        facturen::crediteer(&mut conn, id, datum::parse("20-03-2026").unwrap()).unwrap();
    let credit = weergave::haal(&conn, credit_id).unwrap();
    assert_eq!(credit.credit_van.as_deref(), Some("2026-0001"));
    assert_eq!(credit.regels[0].aantal, "-1,5");
    assert_eq!(credit.totaal, "€ -60,00");

    assert!(matches!(
        weergave::haal(&conn, 999),
        Err(Fout::NietGevonden { .. })
    ));
}

#[test]
fn omzetregel_en_jaren() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    definitief(
        &mut conn,
        klant_id,
        "10-03-2026",
        &[("Les", "1", "15.999,99")],
    );
    concept(&mut conn, klant_id, "10-03-2025", &[("Les", "1", "40")]);

    let overzicht = omzet::overzicht(&conn, 2026).unwrap();
    assert_eq!(overzicht.tekst, "€ 15.999,99 van € 20.000,00");
    assert!(!overzicht.waarschuwing);
    definitief(&mut conn, klant_id, "11-03-2026", &[("Les", "1", "0,01")]);
    assert!(omzet::overzicht(&conn, 2026).unwrap().waarschuwing);

    assert_eq!(omzet::jaren(&conn, 2027).unwrap(), [2027, 2026]);
}
