// Invoice template. Every invoice value comes from /factuur.json as data, so user
// text is shown literally and never interpreted as Typst markup.
#let f = json("/factuur.json")
#let eigen = f.eigen
#let klant = f.klant
#let concept = f.status == "concept"
#let titel = if f.credit_van != none { "Creditfactuur" } else { "Factuur" }
#let nummer = if f.nummer != none { f.nummer } else { "concept" }

#let inkt = rgb("#1f2328")
#let grijs = rgb("#5c6670")
#let lijn = rgb("#d0d5da")

// Non-empty values, one per line.
#let regels(..items) = items.pos().filter(x => x != none and x != "").join(linebreak())

// Label/value pairs in two columns.
#let paren(..items) = grid(
  columns: (auto, auto),
  column-gutter: 6mm,
  row-gutter: 2.2mm,
  ..items.pos().map(((label, waarde)) => (text(fill: grijs, label), waarde)).flatten(),
)

#set document(title: titel + " " + nummer)
#set text(font: "Inter", size: 9.5pt, lang: "nl", hyphenate: false, fill: inkt)
#set page(
  paper: "a4",
  margin: (x: 20mm, top: 18mm, bottom: 26mm),
  footer: context {
    set text(size: 8pt, fill: grijs)
    let pagina = counter(page).get().first()
    let paginas = counter(page).final().first()
    grid(
      columns: (1fr, auto),
      column-gutter: 8mm,
      f.voettekst, [Pagina #pagina van #paginas],
    )
  },
  foreground: if concept {
    place(center + horizon, rotate(-40deg, text(
      size: 100pt,
      weight: "bold",
      fill: rgb(190, 40, 40, 45),
      "CONCEPT",
    )))
  },
)

#grid(
  columns: (1fr, auto),
  column-gutter: 10mm,
  text(size: 15pt, weight: "bold", eigen.bedrijfsnaam),
  align(right, text(size: 8.5pt, fill: grijs, regels(
    eigen.adres,
    eigen.postcode + " " + eigen.plaats,
    "KVK " + eigen.kvk,
    if eigen.btw_id != "" { "Btw-id " + eigen.btw_id },
    eigen.email,
    eigen.telefoon,
  ))),
)

#v(14mm)
#block(below: 3mm, text(size: 20pt, weight: "bold", titel))
#if f.credit_van != none {
  text(fill: grijs, "Creditfactuur voor factuur " + f.credit_van)
}

#v(6mm)
#grid(
  columns: (1fr, auto),
  column-gutter: 10mm,
  {
    text(size: 8.5pt, fill: grijs, "Aan")
    v(1.5mm, weak: true)
    if klant == none {
      text(fill: grijs, "Nog geen klant gekozen")
    } else {
      regels(
        klant.naam,
        if klant.tav != "" { "t.a.v. " + klant.tav },
        klant.adres,
        klant.postcode + " " + klant.plaats,
      )
    }
  },
  paren(
    ("Factuurnummer", nummer),
    ("Factuurdatum", f.factuurdatum),
    ("Leverdatum", f.leverdatum),
    ("Vervaldatum", f.vervaldatum),
  ),
)

#v(10mm)
// Row index of the total row: header is 0, invoice lines follow.
#let totaalrij = f.regels.len() + 1
// The last line goes in the footer with the total, so the total never stands alone
// on a page.
#let splitsing = calc.max(0, f.regels.len() - 1)
#let cellen(rs) = rs.map(r => (r.omschrijving, r.aantal, r.stukprijs, r.regeltotaal)).flatten()
#table(
  columns: (1fr, auto, auto, auto),
  // Space between columns as cell padding, so row lines run unbroken.
  inset: (x, _) => (left: if x == 0 { 0pt } else { 6mm }, y: 2.2mm),
  align: (x, _) => if x == 0 { left } else { right },
  stroke: (_, y) => if y == 0 { (bottom: 0.8pt + grijs) } else if y < totaalrij - 1 {
    (bottom: 0.4pt + lijn)
  } else if y == totaalrij { (top: 0.8pt + grijs) },
  table.header(
    repeat: true,
    ..("Omschrijving", "Aantal", "Stukprijs", "Bedrag").map(kop => text(weight: "semibold", kop)),
  ),
  ..cellen(f.regels.slice(0, splitsing)),
  table.footer(
    repeat: false,
    ..cellen(f.regels.slice(splitsing)),
    table.cell(colspan: 3, align: right, text(weight: "bold", "Totaal")),
    text(weight: "bold", f.totaal),
  ),
)

#v(6mm)
#f.vrijstellingstekst

#v(8mm)
#block(breakable: false, {
  text(weight: "semibold", "Betaalgegevens")
  v(2mm, weak: true)
  paren(
    ("IBAN", eigen.iban),
    ("Ten name van", eigen.tenaamstelling),
  )
})
