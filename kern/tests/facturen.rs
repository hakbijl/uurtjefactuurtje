//! Invoice rules from the specification that have no numbered test of their own.

mod common;

use common::*;
use kern::facturen::{self, Waarschuwing};
use kern::{Fout, db, klanten};

#[test]
fn ontbrekende_gegevens_blokkeren_definitief_maken() {
    let mut conn = db::open_in_geheugen().unwrap();
    let klant_id = klant(&conn, "Koor De Lijster");
    let id = concept(&mut conn, klant_id, "10-03-2026", &[]);
    assert!(matches!(
        facturen::controleer_definitief(&conn, id),
        Err(Fout::OntbrekendeGegevens(_))
    ));
    let Err(Fout::OntbrekendeGegevens(ontbrekend)) = facturen::maak_definitief(&mut conn, id, &[])
    else {
        panic!("expected missing details");
    };
    assert!(ontbrekend.contains(&"je KVK-nummer (Instellingen)".to_string()));
    assert!(ontbrekend.contains(&"minstens één factuurregel".to_string()));
}

#[test]
fn eerdere_datum_vraagt_bevestiging() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);
    let id = concept(&mut conn, klant_id, "05-03-2026", &[("Les", "1", "40")]);
    let gecontroleerd = facturen::controleer_definitief(&conn, id).unwrap();
    assert_eq!(gecontroleerd[0].soort, Waarschuwing::EerdereDatum);
    assert_eq!(
        facturen::status(&conn, id).unwrap(),
        facturen::Status::Concept
    );
    let Err(Fout::BevestigingNodig(meldingen)) = facturen::maak_definitief(&mut conn, id, &[])
    else {
        panic!("expected a request for confirmation");
    };
    assert_eq!(meldingen[0].soort, Waarschuwing::EerdereDatum);
    let nummer = facturen::maak_definitief(&mut conn, id, &[Waarschuwing::EerdereDatum]).unwrap();
    assert_eq!(nummer, "2026-002");
}

#[test]
fn volgend_nummer_instelbaar_tot_eerste_definitieve_factuur() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    facturen::stel_volgend_nummer_in(&conn, 2026, "42").unwrap();
    let (_, nummer) = definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);
    assert_eq!(nummer, "2026-042");
    assert!(matches!(
        facturen::stel_volgend_nummer_in(&conn, 2026, "50"),
        Err(Fout::NummerreeksVast { jaar: 2026 })
    ));
    facturen::stel_volgend_nummer_in(&conn, 2027, "7").unwrap();
}

#[test]
fn suggesties_met_laatst_gebruikte_prijs() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    concept(
        &mut conn,
        klant_id,
        "01-03-2026",
        &[("Pianoles 45 min", "1", "40")],
    );
    concept(
        &mut conn,
        klant_id,
        "08-03-2026",
        &[("Pianoles 45 min", "1", "45"), ("Lesboek", "1", "12,50")],
    );
    let suggesties = facturen::regel_suggesties(&conn, "piano").unwrap();
    assert_eq!(suggesties.len(), 1);
    assert_eq!(suggesties[0].omschrijving, "Pianoles 45 min");
    assert_eq!(suggesties[0].stukprijs, "45,00");
}

#[test]
fn gebruikte_klant_alleen_archiveren() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    concept(&mut conn, klant_id, "01-03-2026", &[("Les", "1", "40")]);
    assert!(matches!(
        klanten::verwijder(&conn, klant_id),
        Err(Fout::KlantInGebruik)
    ));
    assert!(
        conn.execute("DELETE FROM klanten WHERE id = ?1", [klant_id])
            .is_err()
    );
    klanten::archiveer(&conn, klant_id).unwrap();
    assert!(klanten::zoek(&conn, "lijster").unwrap().is_empty());
}
