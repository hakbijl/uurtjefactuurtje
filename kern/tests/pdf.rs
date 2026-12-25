//! Invoice pdf: layout over pages, concept marking, credit note and file name.

mod common;

use common::*;
use kern::{datum, facturen, pdf, weergave};

#[test]
fn lange_factuur_loopt_over_paginas_met_kop_en_paginanummer() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let omschrijvingen: Vec<String> = (1..=60).map(|n| format!("Repetitie {n}")).collect();
    let regels: Vec<(&str, &str, &str)> = omschrijvingen
        .iter()
        .map(|omschrijving| (omschrijving.as_str(), "1", "10,00"))
        .collect();
    let (id, _) = definitief(&mut conn, klant, "10-03-2026", &regels);

    let paginas = pdf_paginas(&pdf::maak(&conn, id).unwrap());
    let aantal = paginas.len();
    assert!(aantal >= 2, "{aantal} pagina('s)");
    for (index, pagina) in paginas.iter().enumerate() {
        assert!(
            pagina.contains("Omschrijving"),
            "pagina {}: {pagina}",
            index + 1
        );
        assert!(
            pagina.contains(&format!("Pagina {} van {aantal}", index + 1)),
            "pagina {}: {pagina}",
            index + 1
        );
    }
    let laatste = &paginas[aantal - 1];
    assert!(laatste.contains("Repetitie 60"), "{laatste}");
    assert!(laatste.contains("€ 600,00"), "{laatste}");
}

#[test]
fn alleen_een_concept_draagt_het_woord_concept() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let id = concept(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "1", "85,00")],
    );
    assert!(pdf_tekst(&pdf::maak(&conn, id).unwrap()).contains("CONCEPT"));

    facturen::maak_definitief(&mut conn, id, &[]).unwrap();
    assert!(!pdf_tekst(&pdf::maak(&conn, id).unwrap()).contains("CONCEPT"));
}

#[test]
fn creditfactuur_noemt_het_oorspronkelijke_nummer() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let (id, nummer) = definitief(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "1", "85,00")],
    );
    let datum = datum::parse("11-03-2026").unwrap();
    let credit = facturen::crediteer(&mut conn, id, datum).unwrap();
    facturen::maak_definitief(&mut conn, credit, &[]).unwrap();

    let tekst = pdf_tekst(&pdf::maak(&conn, credit).unwrap());
    assert!(
        tekst.contains(&format!("Creditfactuur voor factuur {nummer}")),
        "{tekst}"
    );
    assert!(tekst.contains("-1"), "{tekst}");
    assert!(!tekst.contains("Uiterlijk betalen op"), "{tekst}");
}

#[test]
fn factuur_noemt_afzender_en_betaalgegevens() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let (id, nummer) = definitief(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "1", "85,00")],
    );
    let vervaldatum = weergave::haal(&conn, id).unwrap().vervaldatum;

    let tekst = pdf_tekst(&pdf::maak(&conn, id).unwrap());
    for deel in [
        "Muziekles Jansen",
        "Julia Jansen",
        "NL91 ABNA 0417 1643 00",
        "J. Jansen",
        "Uiterlijk betalen op",
        &vervaldatum,
        &format!("Factuur {nummer}"),
    ] {
        assert!(tekst.contains(deel), "{deel}: {tekst}");
    }
}

#[test]
fn bestandsnaam_zonder_tekens_die_windows_weigert() {
    let mut conn = database();
    let klant = klant(&conn, "Koor \"De/Lijster\": a?b* <c>|d\\ B.V.");
    let id = concept(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "1", "85,00")],
    );
    let getoond = weergave::haal(&conn, id).unwrap();
    assert_eq!(
        pdf::bestandsnaam(&getoond),
        "Factuur CONCEPT Koor DeLijster ab cd B.V.pdf"
    );

    let nummer = facturen::maak_definitief(&mut conn, id, &[]).unwrap();
    let getoond = weergave::haal(&conn, id).unwrap();
    assert_eq!(
        pdf::bestandsnaam(&getoond),
        format!("Factuur {nummer} Koor DeLijster ab cd B.V.pdf")
    );
}
