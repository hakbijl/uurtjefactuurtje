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
        Err(Fout::OntbrekendeGegevens { .. })
    ));
    let Err(Fout::OntbrekendeGegevens {
        factuur,
        instellingen,
    }) = facturen::maak_definitief(&mut conn, id, &[])
    else {
        panic!("expected missing details");
    };
    assert!(instellingen.contains(&"je KVK-nummer".to_string()));
    assert_eq!(factuur, ["minstens één factuurregel"]);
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
    assert_eq!(nummer, "2026-0002");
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

#[test]
fn voorbeeldtotaal_tijdens_typen() {
    let invoer = concept_invoer(
        1,
        "10-03-2026",
        &[("Les", "1,5", "40"), ("", "", ""), ("Uren", "1.5", "45")],
    );
    let berekening = facturen::bereken(&invoer.regels).unwrap();
    assert_eq!(berekening.regels[0].regeltotaal.as_deref(), Some("€ 60,00"));
    assert_eq!(berekening.regels[1].regeltotaal, None);
    assert_eq!(berekening.regels[1].fout, None);
    assert_eq!(
        berekening.regels[2].fout.as_deref(),
        Some("Geen geldig getal. Schrijf bijvoorbeeld 1,5.")
    );
    assert_eq!(berekening.totaal, "€ 60,00");
}

#[test]
fn concept_wijzigen_tot_het_definitief_is() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let id = concept(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);
    let nieuw = concept_invoer(
        klant_id,
        "11-03-2026",
        &[("Les", "1", "40"), ("Uren", "1,75", "45")],
    );
    bewaar(&mut conn, Some(id), &nieuw);
    assert_eq!(totaal_centen(&conn, id), 11_875);

    facturen::maak_definitief(&mut conn, id, &[]).unwrap();
    assert!(matches!(
        facturen::bewaar_concept(&mut conn, Some(id), &nieuw, vandaag()),
        Err(Fout::Onveranderlijk)
    ));
}

#[test]
fn onvolledig_concept_wordt_bewaard_maar_niet_definitief() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let mut invoer = concept_invoer(
        klant_id,
        "10-03-2026",
        &[("Les", "1", "40"), ("Uren", "", "45"), ("", "", "")],
    );
    let id = bewaar(&mut conn, None, &invoer);
    let regels = facturen::lees_regels(&conn, id).unwrap();
    assert_eq!(regels.len(), 2, "a blank line is not stored");
    assert_eq!(regels[1].aantal_duizendsten, None);
    assert_eq!(regels[1].stukprijs_centen, Some(4_500));
    assert_eq!(totaal_centen(&conn, id), 4_000);

    // Unreadable input is reported and left out; an unreadable date keeps the old one.
    invoer.factuurdatum = "31-02-2026".to_string();
    invoer.regels[1].aantal = "twee".to_string();
    let bewaard = facturen::bewaar_concept(&mut conn, Some(id), &invoer, vandaag()).unwrap();
    let velden: Vec<&str> = bewaard.fouten.iter().map(|f| f.veld.as_str()).collect();
    assert_eq!(velden, ["factuurdatum", "regels.1.aantal"]);
    assert_eq!(
        kern::weergave::haal(&conn, id).unwrap().factuurdatum,
        "10-03-2026"
    );

    let Err(Fout::OntbrekendeGegevens {
        factuur,
        instellingen,
    }) = facturen::controleer_definitief(&conn, id)
    else {
        panic!("expected missing details");
    };
    assert_eq!(factuur, ["het aantal op regel 2"]);
    assert!(instellingen.is_empty());
    assert!(
        conn.execute(
            "UPDATE facturen SET status = 'definitief', nummer = '2026-0001' WHERE id = ?1",
            [id],
        )
        .is_err(),
        "the database refuses an incomplete line too"
    );

    invoer.factuurdatum = "10-03-2026".to_string();
    invoer.regels[1].aantal = "2".to_string();
    bewaar(&mut conn, Some(id), &invoer);
    assert_eq!(totaal_centen(&conn, id), 13_000);
    assert_eq!(
        facturen::maak_definitief(&mut conn, id, &[]).unwrap(),
        "2026-0001"
    );
}

#[test]
fn factuur_met_creditfactuur_niet_verwijderen() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let (id, _) = definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);
    let credit =
        facturen::crediteer(&mut conn, id, kern::datum::parse("11-03-2026").unwrap()).unwrap();
    assert!(matches!(
        facturen::verwijder(&mut conn, id),
        Err(Fout::HeeftCreditfactuur)
    ));
    facturen::verwijder(&mut conn, credit).unwrap();
    facturen::verwijder(&mut conn, id).unwrap();
    let (_, nummer) = definitief(&mut conn, klant_id, "12-03-2026", &[("Les", "1", "40")]);
    assert_eq!(nummer, "2026-0001");
}

#[test]
fn klant_alleen_naam_verplicht() {
    let conn = database();
    let mut invoer = klant_invoer("Koor De Lijster", "");
    invoer.postcode = "onbekend".to_string();
    invoer.plaats = String::new();
    klanten::voeg_toe(&conn, &invoer).unwrap();
    invoer.naam = "  ".to_string();
    let Err(Fout::Validatie(fouten)) = klanten::voeg_toe(&conn, &invoer) else {
        panic!("expected a validation error");
    };
    assert_eq!(fouten[0].veld, "naam");
}
