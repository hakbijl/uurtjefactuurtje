//! Taking over yearly Moneybird exports. The exports are built here with made-up data,
//! with the sheets and columns of a real Moneybird export.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};

use common::{database, definitief, klant};
use kern::moneybird::{self, Overgenomen};
use kern::weergave::{self, Filter};
use kern::{Connection, Fout, klanten, kosten, omzet, pdf};

const FACTUURKOLOMMEN: &[&str] = &[
    "id",
    "factuurnummer",
    "status",
    "factuurdatum",
    "vervaldatum",
    "contact",
    "klantnummer",
    "e-mailadres",
    "btw-identificatienummer",
    "KVK-nummer",
    "referentie",
    "valuta",
    "totale korting",
    "totaalprijs exclusief btw",
    "btw",
    "totaalprijs inclusief btw",
    "totaal onbetaald",
    "totaalprijs exclusief btw (EUR)",
    "totaalprijs inclusief btw (EUR)",
    "Adres",
    "2e Adresregel",
    "Postcode",
    "Plaats",
    "Land",
    "Telefoonnummer",
    "e-mailadres",
    "betaald op",
];

const REGELKOLOMMEN: &[&str] = &[
    "id",
    "factuurnummer",
    "status",
    "factuurdatum",
    "vervaldatum",
    "contact",
    "klantnummer",
    "btw-identificatienummer",
    "KVK-nummer",
    "referentie",
    "valuta",
    "totale korting",
    "aantal",
    "aantal (decimaal)",
    "omschrijving",
    "periode van",
    "periode tot",
    "categorie id",
    "prijs",
    "totaalprijs exclusief btw",
    "btw",
    "totaalprijs inclusief btw",
    "totaalprijs exclusief btw (EUR)",
    "totaalprijs inclusief btw (EUR)",
    "Btw-tarief",
    "Adres",
    "2e Adresregel",
    "Postcode",
    "Plaats",
    "Land",
    "Telefoonnummer",
    "e-mailadres",
    "categorie",
    "betaald op",
    "Project",
];

const CONTACTKOLOMMEN: &[&str] = &[
    "id",
    "customer_id",
    "company_name",
    "firstname",
    "lastname",
    "email",
    "send_estimates_to_email",
    "phone",
    "address1",
    "address2",
    "zipcode",
    "city",
    "country",
    "delivery_method",
    "tax_number",
    "tax_number_valid",
    "chamber_of_commerce",
    "bank_account",
    "attention",
    "sepa_iban",
    "sepa_iban_account_name",
    "sepa_bic",
    "sepa_sequence_type",
    "invoice_workflow",
    "estimate_workflow",
    "archived",
];

const BOEKINGKOLOMMEN: &[&str] = &[
    "Boekdatum",
    "Factuurdatum",
    "Kenmerk",
    "Omschrijving",
    "Btw",
    "Bedrag",
];

type Rijen = Vec<Vec<String>>;

/// A row under `kolommen` with the given values; other cells stay empty.
fn rij(kolommen: &[&str], waarden: &[(&str, &str)]) -> Vec<String> {
    let mut uit = vec![String::new(); kolommen.len()];
    for (kolom, waarde) in waarden {
        let index = kolommen.iter().position(|k| k == kolom).unwrap();
        uit[index] = waarde.to_string();
    }
    uit
}

fn tabel(kolommen: &[&str], rijen: Vec<Vec<String>>) -> Rijen {
    let mut uit = vec![kolommen.iter().map(|k| k.to_string()).collect()];
    uit.extend(rijen);
    uit
}

fn losse(cellen: &[&str]) -> Vec<String> {
    cellen.iter().map(|c| c.to_string()).collect()
}

/// A minimal xlsx file with one sheet. Text that reads as a number becomes a number
/// cell, as in Moneybird's files (dates as Excel serial numbers, amounts as floats).
fn xlsx(rijen: &Rijen) -> Vec<u8> {
    let mut blad = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r, cellen) in rijen.iter().enumerate() {
        blad.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (k, waarde) in cellen.iter().enumerate() {
            if waarde.is_empty() {
                continue;
            }
            let plek = format!("{}{}", (b'A' + k as u8 % 26) as char, r + 1);
            let plek = if k >= 26 {
                format!("{}{plek}", (b'A' + (k / 26 - 1) as u8) as char)
            } else {
                plek
            };
            let getal = waarde.starts_with(|c: char| c.is_ascii_digit() || c == '-')
                && waarde.parse::<f64>().is_ok();
            if getal {
                blad.push_str(&format!(r#"<c r="{plek}"><v>{waarde}</v></c>"#));
            } else {
                let tekst = waarde
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                blad.push_str(&format!(
                    r#"<c r="{plek}" t="inlineStr"><is><t xml:space="preserve">{tekst}</t></is></c>"#
                ));
            }
        }
        blad.push_str("</row>");
    }
    blad.push_str("</sheetData></worksheet>");
    let delen = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_string(),
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string(),
        ),
        (
            "xl/workbook.xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Blad1" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string(),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_string(),
        ),
        ("xl/worksheets/sheet1.xml", blad),
    ];
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (naam, inhoud) in delen {
        zip.start_file(naam, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(inhoud.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The sheets of one yearly export.
struct Export {
    facturen: Rijen,
    regels: Rijen,
    contacten: Rijen,
    resultaten: Rijen,
    grootboek: Rijen,
}

impl Export {
    fn schrijf(&self, map: &Path, naam: &str) -> PathBuf {
        let pad = map.join(naam);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pad).unwrap());
        for (naam, rijen) in [
            ("sales_invoices/verkoopfacturen_export.xlsx", &self.facturen),
            (
                "sales_invoices_details/verkoopfacturen_regels_export.xlsx",
                &self.regels,
            ),
            ("contacts/bedrijf_contacts.xlsx", &self.contacten),
            (
                "profit_loss/bedrijf_resultatenrekening_voor_2025_per_maand.xlsx",
                &self.resultaten,
            ),
            (
                "ledger_accounts/bedrijf_export_202501..202512.xlsx",
                &self.grootboek,
            ),
        ] {
            zip.start_file(naam, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&xlsx(rijen)).unwrap();
        }
        zip.start_file("LEESMIJ.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.finish().unwrap();
        pad
    }
}

fn contacten() -> Rijen {
    tabel(
        CONTACTKOLOMMEN,
        vec![
            rij(
                CONTACTKOLOMMEN,
                &[
                    ("id", "9001"),
                    ("customer_id", "1"),
                    ("company_name", "Koor De Lijster"),
                    ("attention", "Penningmeester"),
                    ("address1", "Kerkstraat 5"),
                    ("zipcode", "1234 AB"),
                    ("city", "Utrecht"),
                    ("email", "koor@example.org"),
                    ("archived", "false"),
                ],
            ),
            rij(
                CONTACTKOLOMMEN,
                &[
                    ("id", "9002"),
                    ("customer_id", "2"),
                    ("firstname", "Anna"),
                    ("lastname", "Bakker"),
                    ("archived", "true"),
                ],
            ),
            rij(
                CONTACTKOLOMMEN,
                &[
                    ("id", "9003"),
                    ("customer_id", "3"),
                    ("company_name", "Kantoorhuis"),
                    ("archived", "false"),
                ],
            ),
        ],
    )
}

fn factuur(id: &str, nummer: &str, datum: &str, klantnummer: &str, totaal: &str) -> Vec<String> {
    rij(
        FACTUURKOLOMMEN,
        &[
            ("id", id),
            ("factuurnummer", nummer),
            ("status", "open"),
            ("factuurdatum", datum),
            ("vervaldatum", datum),
            ("klantnummer", klantnummer),
            ("valuta", "EUR"),
            ("totale korting", "0"),
            ("btw", "0"),
            ("totaalprijs inclusief btw", totaal),
        ],
    )
}

fn regel(id: &str, aantal: &str, omschrijving: &str, prijs: &str, totaal: &str) -> Vec<String> {
    rij(
        REGELKOLOMMEN,
        &[
            ("id", id),
            ("aantal", &format!("{aantal} x")),
            ("aantal (decimaal)", aantal),
            ("omschrijving", omschrijving),
            ("prijs", prijs),
            ("totaalprijs exclusief btw", totaal),
            ("btw", "0"),
            ("Btw-tarief", "Btw vrijgesteld"),
        ],
    )
}

/// 2025: a paid invoice of 3 × € 85,00 and 2 × € 12,50; an invoice with 50% discount
/// for a client without address; a draft. Costs: one purchase invoice of two lines
/// plus btw, a receipt without invoice date and a train ticket.
fn export_2025() -> Export {
    let mut betaald = factuur("501", "2025-0001", "45687", "1", "280");
    for (kolom, waarde) in [
        ("status", "paid"),
        ("contact", "Koor De Lijster"),
        ("Adres", "Kerkstraat 5"),
        ("Postcode", "1234 AB"),
        ("Plaats", "Utrecht"),
        ("vervaldatum", "45701"),
        ("betaald op", "45700"),
    ] {
        let index = FACTUURKOLOMMEN.iter().position(|k| *k == kolom).unwrap();
        betaald[index] = waarde.to_string();
    }
    let mut korting = factuur("502", "2025-0002", "46018", "2", "350");
    korting[12] = "0.5".to_string();
    korting[5] = "Anna Bakker".to_string();
    let mut concept = factuur("503", "", "46019", "1", "10");
    concept[2] = "draft".to_string();
    Export {
        facturen: tabel(FACTUURKOLOMMEN, vec![betaald, korting, concept]),
        regels: tabel(
            REGELKOLOMMEN,
            vec![
                regel("501", "3", "Pianoles", "85", "255"),
                regel("501", "2", "Bladmuziek\nextra  boek", "12.5", "25"),
                regel("502", "4", "Repetities", "150", "300"),
                regel("502", "1", "Kerstconcert", "100", "50"),
                regel("503", "1", "Nog niet verstuurd", "10", "10"),
            ],
        ),
        contacten: contacten(),
        resultaten: vec![
            losse(&["", "jan 2025"]),
            losse(&["Omzet"]),
            losse(&["-- Ongecategoriseerde inkomsten [8000]", "630"]),
            losse(&["Totaal omzet", "630"]),
            losse(&["Kosten"]),
            losse(&["-- Kantoorkosten [4100]", "104.95"]),
            losse(&["-- Reiskosten [4200]", "12.4"]),
            losse(&["Totaal kosten", "117.35"]),
            losse(&["Nettoresultaat", "512.65"]),
        ],
        grootboek: vec![
            losse(&["Debiteuren (1300)", "", "", "", "", ""]),
            losse(BOEKINGKOLOMMEN),
            losse(&[
                "30-01-2025",
                "30-01-2025",
                "FAC 2025-0001 - Koor De Lijster",
                "2025-0001",
                "",
                "280",
            ]),
            losse(&["Totaal", "", "", "", "", "0"]),
            losse(&["Te vorderen btw (1510)", "", "", "", "", ""]),
            losse(BOEKINGKOLOMMEN),
            losse(&[
                "10-03-2025",
                "08-03-2025",
                "INK 17 - Kantoorhuis",
                "",
                "21% btw",
                "21",
            ]),
            losse(&["Totaal", "", "", "", "", "21"]),
            losse(&["Kantoorkosten (4100)", "", "", "", "", ""]),
            losse(BOEKINGKOLOMMEN),
            losse(&[
                "10-03-2025",
                "08-03-2025",
                "INK 17 - Kantoorhuis",
                "Printerpapier",
                "21% btw",
                "60",
            ]),
            losse(&[
                "10-03-2025",
                "08-03-2025",
                "INK 17 - Kantoorhuis",
                "Inktpatronen",
                "21% btw",
                "40",
            ]),
            losse(&["05-06-2025", "", "BON 3 - ", "Pennen", "Geen btw", "4.95"]),
            losse(&["Totaal", "", "", "", "", "104.95"]),
            losse(&["Reiskosten (4200)", "", "", "", "", ""]),
            losse(BOEKINGKOLOMMEN),
            losse(&[
                "01-04-2025",
                "01-04-2025",
                "",
                "Treinkaartje Utrecht",
                "Geen btw",
                "12.4",
            ]),
            losse(&["Totaal", "", "", "", "", "12.4"]),
            losse(&["Ongecategoriseerde inkomsten (8000)", "", "", "", "", ""]),
            losse(BOEKINGKOLOMMEN),
            losse(&[
                "30-01-2025",
                "30-01-2025",
                "FAC 2025-0001 - Koor De Lijster",
                "Pianoles",
                "Btw vrijgesteld",
                "255",
            ]),
            losse(&["Totaal", "", "", "", "", "630"]),
        ],
    }
}

/// 2024: one invoice for Koor De Lijster, no costs.
fn export_2024() -> Export {
    let mut export = export_2025();
    let mut eerste = factuur("401", "2024-0007", "45306", "1", "85");
    eerste[5] = "Koor De Lijster".to_string();
    export.facturen = tabel(FACTUURKOLOMMEN, vec![eerste]);
    export.regels = tabel(
        REGELKOLOMMEN,
        vec![regel("401", "1", "Pianoles", "85", "85")],
    );
    export.resultaten = vec![losse(&["Kosten"]), losse(&["Totaal kosten", "0"])];
    export.grootboek = Vec::new();
    export
}

fn neem_over(conn: &mut Connection, map: &Path, paden: &[PathBuf]) -> Result<Overgenomen, Fout> {
    let exports = moneybird::lees(paden)?;
    moneybird::voorbeeld(conn, &exports)?;
    moneybird::neem_over(conn, &map.join("kopieen"), &exports)
}

fn problemen(fout: Fout) -> String {
    match fout {
        Fout::Moneybird(problemen) => problemen.join(" | "),
        anders => panic!("expected a Moneybird error, got {anders}"),
    }
}

#[test]
fn neemt_klanten_facturen_en_kosten_over() {
    let map = tempfile::tempdir().unwrap();
    let pad = export_2025().schrijf(map.path(), "bedrijf_2025.zip");
    let mut conn = database();

    let exports = moneybird::lees(std::slice::from_ref(&pad)).unwrap();
    let voorbeeld = moneybird::voorbeeld(&conn, &exports).unwrap();
    assert_eq!(
        voorbeeld.nieuwe_klanten, 2,
        "the supplier without invoice stays out"
    );
    assert_eq!(voorbeeld.jaren[0].facturen, 2, "the draft stays out");
    assert_eq!(voorbeeld.jaren[0].omzet, "€ 630,00");
    assert_eq!(voorbeeld.jaren[0].kostenbedrag, "€ 138,35");

    let uitkomst = moneybird::neem_over(&mut conn, &map.path().join("kopieen"), &exports).unwrap();
    assert_eq!(
        uitkomst,
        Overgenomen {
            klanten: 2,
            facturen: 2,
            kosten: 3
        }
    );
    assert_eq!(
        std::fs::read_dir(map.path().join("kopieen"))
            .unwrap()
            .count(),
        1,
        "a copy of the database is made first"
    );
    assert_eq!(omzet::jaaromzet(&conn, 2025).unwrap(), 63_000);

    let lijst = weergave::lijst(&conn, Filter::Alle).unwrap();
    let betaald = lijst
        .iter()
        .find(|f| f.nummer.as_deref() == Some("2025-0001"))
        .unwrap();
    assert_eq!(betaald.status_tekst, "Betaald op 12-02-2025");
    let factuur = weergave::haal(&conn, betaald.id).unwrap();
    assert!(factuur.overgenomen);
    assert_eq!(factuur.factuurdatum, "30-01-2025");
    assert_eq!(factuur.vervaldatum, "13-02-2025");
    assert_eq!(factuur.totaal, "€ 280,00");
    assert_eq!(factuur.regels[1].omschrijving, "Bladmuziek extra boek");
    assert_eq!(factuur.klant.unwrap().adres, "Kerkstraat 5");
    assert!(matches!(
        pdf::maak(&conn, betaald.id),
        Err(Fout::UitMoneybird)
    ));

    let korting = lijst
        .iter()
        .find(|f| f.nummer.as_deref() == Some("2025-0002"))
        .unwrap();
    let korting = weergave::haal(&conn, korting.id).unwrap();
    let regels: Vec<_> = korting
        .regels
        .iter()
        .map(|r| {
            (
                r.omschrijving.as_str(),
                r.aantal.as_str(),
                r.regeltotaal.as_str(),
            )
        })
        .collect();
    assert_eq!(
        regels,
        [
            ("Repetities", "4", "€ 600,00"),
            ("Kerstconcert", "1", "€ 100,00"),
            ("Korting", "1", "€ -350,00"),
        ]
    );
    assert_eq!(korting.totaal, "€ 350,00");

    let klanten = klanten::lijst(&conn).unwrap();
    let namen: Vec<_> = klanten
        .iter()
        .map(|k| (k.naam.as_str(), k.gearchiveerd))
        .collect();
    assert_eq!(namen, [("Anna Bakker", true), ("Koor De Lijster", false)]);
    let koor = klanten
        .iter()
        .find(|k| k.naam == "Koor De Lijster")
        .unwrap();
    assert_eq!(
        (koor.tav.as_str(), koor.plaats.as_str()),
        ("Penningmeester", "Utrecht")
    );

    let kosten = kosten::overzicht(&conn, 2025).unwrap();
    let kosten: Vec<_> = kosten
        .kosten
        .iter()
        .map(|k| (k.datum.as_str(), k.omschrijving.as_str(), k.bedrag.as_str()))
        .collect();
    assert_eq!(
        kosten,
        [
            ("05-06-2025", "Pennen", "€ 4,95"),
            ("01-04-2025", "Treinkaartje Utrecht", "€ 12,40"),
            ("08-03-2025", "INK 17 - Kantoorhuis", "€ 121,00"),
        ]
    );

    let (_, nummer) = definitief(&mut conn, koor.id, "28-12-2025", &[("Les", "1", "40")]);
    assert_eq!(
        nummer, "2025-0003",
        "the numbering continues after Moneybird"
    );
}

#[test]
fn neemt_meerdere_jaren_tegelijk_over_met_klanten_een_keer() {
    let map = tempfile::tempdir().unwrap();
    let paden = [
        export_2025().schrijf(map.path(), "bedrijf_2025.zip"),
        export_2024().schrijf(map.path(), "bedrijf_2024.zip"),
    ];
    let mut conn = database();
    let eigen = klant(&conn, "koor de lijster");

    let uitkomst = neem_over(&mut conn, map.path(), &paden).unwrap();
    assert_eq!(
        uitkomst.klanten, 1,
        "the existing client with the same name is reused"
    );
    assert_eq!(uitkomst.facturen, 3);
    assert_eq!(omzet::jaaromzet(&conn, 2024).unwrap(), 8_500);
    let factuur_2024 = weergave::lijst(&conn, Filter::Alle)
        .unwrap()
        .into_iter()
        .find(|f| f.nummer.as_deref() == Some("2024-0007"))
        .unwrap();
    assert_eq!(
        weergave::haal(&conn, factuur_2024.id).unwrap().klant_id,
        Some(eigen)
    );
    assert_eq!(klanten::lijst(&conn).unwrap().len(), 2);
}

#[test]
fn weigert_een_jaar_dat_al_facturen_of_kosten_heeft() {
    let map = tempfile::tempdir().unwrap();
    let pad = export_2025().schrijf(map.path(), "bedrijf_2025.zip");
    let mut conn = database();
    neem_over(&mut conn, map.path(), std::slice::from_ref(&pad)).unwrap();

    let tweede =
        problemen(neem_over(&mut conn, map.path(), std::slice::from_ref(&pad)).unwrap_err());
    assert!(
        tweede.contains("In 2025 staan al verstuurde facturen"),
        "{tweede}"
    );
    assert!(tweede.contains("In 2025 staan al kosten"), "{tweede}");
    assert_eq!(weergave::lijst(&conn, Filter::Alle).unwrap().len(), 2);

    let mut eigen = database();
    let klant_id = klant(&eigen, "Koor De Lijster");
    definitief(&mut eigen, klant_id, "05-01-2025", &[("Les", "1", "40")]);
    let fout = problemen(neem_over(&mut eigen, map.path(), &[pad]).unwrap_err());
    assert!(
        fout.contains("In 2025 staan al verstuurde facturen"),
        "{fout}"
    );
}

#[test]
fn weigert_btw_en_neemt_dan_niets_over() {
    let map = tempfile::tempdir().unwrap();
    let mut export = export_2025();
    export.facturen[1][14] = "58.8".to_string();
    let paden = [
        export.schrijf(map.path(), "bedrijf_2025.zip"),
        export_2024().schrijf(map.path(), "bedrijf_2024.zip"),
    ];
    let mut conn = database();
    let fout = problemen(neem_over(&mut conn, map.path(), &paden).unwrap_err());
    assert!(
        fout.contains("bedrijf_2025.zip: Op factuur 2025-0001 staat btw."),
        "{fout}"
    );
    assert!(weergave::lijst(&conn, Filter::Alle).unwrap().is_empty());
    assert!(klanten::lijst(&conn).unwrap().is_empty());
}

#[test]
fn weigert_wat_niet_klopt_met_de_reden() {
    let map = tempfile::tempdir().unwrap();
    let mut export = export_2025();
    export.regels[1][19] = "250".to_string();
    let fout_regel = export.schrijf(map.path(), "regel_2025.zip");
    let tweemaal = export_2025().schrijf(map.path(), "ander_2025.zip");
    let geen_jaar = export_2025().schrijf(map.path(), "bedrijf.zip");

    let fout = problemen(moneybird::lees(&[fout_regel]).unwrap_err());
    assert!(
        fout.contains(
            "regel_2025.zip: Op regel 1 van factuur 2025-0001 is 3 × € 85,00 niet € 250,00."
        ),
        "{fout}"
    );
    let fout = problemen(
        moneybird::lees(&[tweemaal, export_2025().schrijf(map.path(), "x_2025.zip")]).unwrap_err(),
    );
    assert!(fout.contains("zijn allebei van 2025"), "{fout}");
    let fout = problemen(moneybird::lees(&[geen_jaar]).unwrap_err());
    assert!(fout.contains("eindigt niet op een jaartal"), "{fout}");
}
