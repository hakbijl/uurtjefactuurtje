//! The required tests from the specification (section 7), numbered as there.

mod common;

use common::*;
use kern::facturen::{self, Waarschuwing};
use kern::instellingen::{self, Veld};
use kern::{Fout, datum, geld, klanten, omzet, pdf, weergave};

#[test]
fn t01_factuurtotaal() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let (id, _) = definitief(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "3", "85,00"), ("Lesboek", "2", "12,50")],
    );
    assert_eq!(totaal_centen(&conn, id), 28_000);
    assert_eq!(
        geld::formatteer_bedrag(totaal_centen(&conn, id)),
        "€ 280,00"
    );
}

#[test]
fn t02_afronding() {
    let aantal = geld::parse_aantal("1,5").unwrap();
    let stukprijs = geld::parse_bedrag("0,33").unwrap();
    assert_eq!(geld::regeltotaal(aantal, stukprijs).unwrap(), 50);
}

#[test]
fn t03_jaaromzet_per_kalenderjaar() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let (oud, _) = definitief(&mut conn, klant, "31-12-2025", &[("Les", "1", "100")]);
    let (nieuw, _) = definitief(&mut conn, klant, "01-01-2026", &[("Les", "1", "200")]);
    assert_eq!(omzet::jaaromzet(&conn, 2025).unwrap(), 10_000);
    assert_eq!(omzet::jaaromzet(&conn, 2026).unwrap(), 20_000);

    facturen::markeer_betaald(&conn, oud, "15-01-2026").unwrap();
    facturen::markeer_betaald(&conn, nieuw, "15-01-2026").unwrap();
    assert_eq!(omzet::jaaromzet(&conn, 2025).unwrap(), 10_000);
    assert_eq!(omzet::jaaromzet(&conn, 2026).unwrap(), 20_000);
}

#[test]
fn t04_kor_grens() {
    // Exactly on the threshold: no confirmation needed.
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    definitief(
        &mut conn,
        klant_id,
        "01-06-2026",
        &[("Lessen", "1", "19.750,00")],
    );
    let op_grens = concept(&mut conn, klant_id, "02-06-2026", &[("Les", "1", "250,00")]);
    assert_eq!(
        facturen::maak_definitief(&mut conn, op_grens, &[]).unwrap(),
        "2026-0002"
    );
    assert_eq!(omzet::jaaromzet(&conn, 2026).unwrap(), 2_000_000);

    // One cent over: stop with the KOR message until confirmed.
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    definitief(
        &mut conn,
        klant_id,
        "01-06-2026",
        &[("Lessen", "1", "19.750,00")],
    );
    let boven_grens = concept(&mut conn, klant_id, "02-06-2026", &[("Les", "1", "250,01")]);
    let Err(Fout::BevestigingNodig(meldingen)) =
        facturen::maak_definitief(&mut conn, boven_grens, &[])
    else {
        panic!("expected a request for confirmation");
    };
    assert_eq!(meldingen.len(), 1);
    assert_eq!(meldingen[0].soort, Waarschuwing::KorGrens);
    assert_eq!(
        meldingen[0].tekst,
        "Met deze factuur kom je boven de KOR-grens. Meld je direct af voor de KOR. \
         Over deze hele factuur moet je dan btw rekenen, en dat kan dit programma niet."
    );
    assert_eq!(
        facturen::status(&conn, boven_grens).unwrap(),
        facturen::Status::Concept
    );
    assert_eq!(
        facturen::maak_definitief(&mut conn, boven_grens, &[Waarschuwing::KorGrens]).unwrap(),
        "2026-0002",
        "a refused attempt must not use up a number"
    );
}

#[test]
fn t05_nummering_zonder_gaten() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let regels = [("Les", "1", "50")];
    let (_, eerste) = definitief(&mut conn, klant_id, "05-01-2026", &regels);
    let verwijderd = concept(&mut conn, klant_id, "06-01-2026", &regels);
    let (_, tweede) = definitief(&mut conn, klant_id, "07-01-2026", &regels);
    facturen::verwijder(&mut conn, verwijderd).unwrap();
    let (_, derde) = definitief(&mut conn, klant_id, "08-01-2026", &regels);
    let (_, nieuw_jaar) = definitief(&mut conn, klant_id, "04-01-2027", &regels);
    let (_, daarna) = definitief(&mut conn, klant_id, "05-01-2027", &regels);
    assert_eq!(
        [eerste, tweede, derde, nieuw_jaar, daarna],
        [
            "2026-0001",
            "2026-0002",
            "2026-0003",
            "2027-0001",
            "2027-0002"
        ]
    );
}

#[test]
fn t06_definitieve_factuur_onveranderlijk() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let (id, nummer) = definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "2", "40")]);
    let (laatste, laatste_nummer) =
        definitief(&mut conn, klant_id, "12-03-2026", &[("Les", "1", "40")]);

    let wijziging = concept_invoer(klant_id, "11-03-2026", &[("Les", "3", "40")]);
    assert!(matches!(
        facturen::bewaar_concept(&mut conn, Some(id), &wijziging, vandaag()),
        Err(Fout::Onveranderlijk)
    ));
    assert!(matches!(
        facturen::verwijder(&mut conn, id),
        Err(Fout::NietLaatsteFactuur)
    ));

    for sql in [
        "UPDATE facturen SET totaal_centen = 1 WHERE id = ?1",
        "UPDATE facturen SET factuurdatum = '2026-03-11' WHERE id = ?1",
        "UPDATE facturen SET klant_adres = 'Elders 9' WHERE id = ?1",
        "UPDATE facturen SET status = 'concept', nummer = NULL WHERE id = ?1",
        "DELETE FROM facturen WHERE id = ?1",
        "UPDATE factuurregels SET aantal_duizendsten = 1 WHERE factuur_id = ?1",
        "DELETE FROM factuurregels WHERE factuur_id = ?1",
        "INSERT INTO factuurregels (factuur_id, volgorde, omschrijving, aantal_duizendsten,
             stukprijs_centen, regeltotaal_centen)
         VALUES (?1, 2, 'Extra', 1000, 100, 100)",
    ] {
        assert!(conn.execute(sql, [id]).is_err(), "should be refused: {sql}");
    }
    let (nummer_na, totaal_na, regels_na): (String, i64, i64) = conn
        .query_row(
            "SELECT nummer, totaal_centen,
                    (SELECT count(*) FROM factuurregels WHERE factuur_id = facturen.id)
             FROM facturen WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!((nummer_na, totaal_na, regels_na), (nummer, 8_000, 1));

    facturen::markeer_betaald(&conn, id, "20-03-2026").unwrap();
    conn.execute(
        "UPDATE facturen SET betaald_op = '2026-03-21' WHERE id = ?1",
        [id],
    )
    .unwrap();
    facturen::maak_betaling_ongedaan(&conn, id).unwrap();

    // Only the last final invoice of the year can go; its number is used again.
    assert!(facturen::is_verwijderbaar(&conn, laatste).unwrap());
    assert!(!facturen::is_verwijderbaar(&conn, id).unwrap());
    facturen::verwijder(&mut conn, laatste).unwrap();
    let regels_over: i64 = conn
        .query_row(
            "SELECT count(*) FROM factuurregels WHERE factuur_id = ?1",
            [laatste],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(regels_over, 0);
    let (_, opnieuw) = definitief(&mut conn, klant_id, "13-03-2026", &[("Les", "1", "40")]);
    assert_eq!(opnieuw, laatste_nummer);
}

#[test]
fn t07_creditfactuur_heft_omzet_op() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let (origineel, nummer) = definitief(
        &mut conn,
        klant_id,
        "10-03-2026",
        &[("Pianoles", "3", "85,00"), ("Lesboek", "2", "12,50")],
    );
    let credit =
        facturen::crediteer(&mut conn, origineel, datum::parse("20-03-2026").unwrap()).unwrap();
    let regels = facturen::lees_regels(&conn, credit).unwrap();
    assert_eq!(regels[0].aantal_duizendsten, Some(-3000));
    assert_eq!(regels[1].regeltotaal_centen, Some(-2500));

    let creditnummer = facturen::maak_definitief(&mut conn, credit, &[]).unwrap();
    assert_eq!(
        (nummer.as_str(), creditnummer.as_str()),
        ("2026-0001", "2026-0002")
    );
    let credit_van: i64 = conn
        .query_row(
            "SELECT credit_van_id FROM facturen WHERE id = ?1",
            [credit],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(credit_van, origineel);
    assert_eq!(omzet::jaaromzet(&conn, 2026).unwrap(), 0);
}

#[test]
fn t08_momentopname() {
    let mut conn = database();
    let klant_id = klant(&conn, "Koor De Lijster");
    let (id, _) = definitief(&mut conn, klant_id, "10-03-2026", &[("Les", "1", "40")]);

    klanten::wijzig(
        &conn,
        klant_id,
        &klant_invoer("Koor De Lijster", "Nieuwe Weg 8"),
    )
    .unwrap();
    instellingen::bewaar_veld(&conn, Veld::Adres, "Verhuisd 2").unwrap();

    let (klant_adres, eigen_adres): (String, String) = conn
        .query_row(
            "SELECT klant_adres, eigen_adres FROM facturen WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(klant_adres, "Kerkstraat 5");
    assert_eq!(eigen_adres, "Dorpsstraat 1");

    let getoond = weergave::haal(&conn, id).unwrap();
    assert_eq!(getoond.klant.unwrap().adres, "Kerkstraat 5");
    assert_eq!(getoond.eigen.adres, "Dorpsstraat 1");
}

#[test]
fn t09_pdf_tekens() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let omschrijving = "Repetitie #1 *extra* $5 @zaal";
    let (id, _) = definitief(
        &mut conn,
        klant,
        "10-03-2026",
        &[(omschrijving, "1", "50,00")],
    );
    let tekst = pdf_tekst(&pdf::maak(&conn, id).unwrap());
    assert!(tekst.contains(omschrijving), "{tekst}");
}

#[test]
fn t10_pdf_vrijstelling() {
    let mut conn = database();
    let klant = klant(&conn, "Koor De Lijster");
    let (id, _) = definitief(
        &mut conn,
        klant,
        "10-03-2026",
        &[("Pianoles", "3", "85,00")],
    );
    let vrijstelling = instellingen::lees(&conn).unwrap().vrijstellingstekst;
    let tekst = pdf_tekst(&pdf::maak(&conn, id).unwrap());
    assert!(tekst.contains(&vrijstelling), "{tekst}");
    let rest = tekst.replace(&vrijstelling, "");
    assert!(!rest.to_lowercase().contains("btw"), "{rest}");
    assert!(!rest.contains('%'), "{rest}");
}
