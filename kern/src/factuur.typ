// Invoice template. Every invoice value comes from /factuur.json as data, so user
// text is shown literally and never interpreted as Typst markup.
#let f = json("/factuur.json")
#let eigen = f.eigen
#let klant = f.klant
#let concept = f.status == "concept"
#let credit = f.credit_van != none
#let titel = if credit { "Creditfactuur" } else { "Factuur" }
#let kop = if f.nummer != none { titel + " " + f.nummer } else { titel }

#let inkt = rgb("#16191d")
#let grijs = rgb("#646c75")
#let dik = 0.9pt + inkt
#let dun = 0.4pt + rgb("#cfd4d9")

// Everything on the right (sender, dates) starts on one vertical axis.
#let rechts = 58mm

#let label(tekst) = text(size: 8pt, fill: grijs, tekst)

// Non-empty values, one per line.
#let regels(..items) = items.pos().filter(x => x != none and x != "").join(linebreak())

#set document(title: kop)
#set text(
  font: "Geist",
  size: 9.5pt,
  lang: "nl",
  hyphenate: false,
  fill: inkt,
  number-type: "lining",
  number-width: "tabular",
)
#set par(leading: 0.62em, spacing: 0.62em)
#set page(
  paper: "a4",
  margin: (x: 22mm, top: 20mm, bottom: 24mm),
  // Only a longer invoice needs page numbers.
  footer: context {
    let paginas = counter(page).final().first()
    if paginas > 1 {
      let pagina = counter(page).get().first()
      grid(
        columns: (1fr, auto),
        label(kop), label[Pagina #pagina van #paginas],
      )
    }
  },
  foreground: if concept {
    place(center + horizon, rotate(-40deg, text(
      size: 110pt,
      weight: "semibold",
      fill: inkt.transparentize(90%),
      "CONCEPT",
    )))
  },
)

#grid(
  columns: (1fr, rechts),
  column-gutter: 8mm,
  {
    // Fixed height: the client address lands in the window of a DL envelope.
    block(height: 32mm, below: 0mm, text(size: 16pt, weight: "semibold", eigen.bedrijfsnaam))
    if klant == none {
      text(fill: grijs, "Nog geen klant gekozen")
    } else {
      regels(
        klant.naam,
        if klant.tav != "" { "T.a.v. " + klant.tav },
        klant.adres,
        klant.postcode + " " + klant.plaats,
      )
    }
  },
  {
    set text(size: 8.5pt)
    let groepen = (
      regels(eigen.adres, eigen.postcode + " " + eigen.plaats),
      regels(eigen.email, eigen.telefoon),
      regels(
        if eigen.kvk != "" { "KVK " + eigen.kvk },
        if eigen.btw_id != "" { "Btw-id " + eigen.btw_id },
      ),
    )
    // A one-person business: name the person, unless the business name already does.
    if eigen.naam != "" and eigen.naam != eigen.bedrijfsnaam {
      groepen.first() = text(weight: "semibold", eigen.naam) + linebreak() + groepen.first()
    }
    stack(spacing: 3.6mm, ..groepen.filter(groep => groep != none))
  },
)

#v(22mm)
#grid(
  columns: (1fr, rechts),
  column-gutter: 8mm,
  align: bottom,
  {
    text(size: 22pt, weight: "semibold", kop)
    if credit {
      v(3mm, weak: true)
      text(fill: grijs, "Creditfactuur voor factuur " + f.credit_van)
    }
  },
  grid(
    columns: (1fr, auto),
    row-gutter: 2mm,
    ..(
      ("Factuurdatum", f.factuurdatum),
      ("Leverdatum", f.leverdatum),
      ("Vervaldatum", f.vervaldatum),
    ).map(((naam, waarde)) => (text(fill: grijs, naam), waarde)).flatten(),
  ),
)

#v(9mm)
// Row index of the total row: header is 0, invoice lines follow.
#let totaalrij = f.regels.len() + 1
// The last line goes in the footer with the total, so the total never stands alone
// on a page.
#let splitsing = calc.max(0, f.regels.len() - 1)
#let cellen(rs) = rs.map(r => (r.aantal, r.omschrijving, r.stukprijs, r.regeltotaal)).flatten()
#table(
  columns: (auto, 1fr, auto, auto),
  // Space between columns as cell padding, so row lines run unbroken.
  inset: (x, _) => (left: if x == 0 { 0mm } else { 7mm }, right: 0mm, y: 2.7mm),
  align: (x, _) => if x < 2 { left } else { right },
  stroke: (_, y) => if y == 0 { (bottom: dik) } else if y < totaalrij - 1 {
    (bottom: dun)
  } else if y == totaalrij { (top: dik) },
  table.header(
    repeat: true,
    ..("Aantal", "Omschrijving", "Stukprijs", "Bedrag").map(naam => text(weight: "semibold", naam)),
  ),
  ..cellen(f.regels.slice(0, splitsing)),
  table.footer(
    repeat: false,
    ..cellen(f.regels.slice(splitsing)),
    table.cell(colspan: 3, align: right, text(size: 12pt, weight: "semibold", "Totaal")),
    text(size: 12pt, weight: "semibold", f.totaal),
  ),
)

#v(4mm)
#text(fill: grijs, f.vrijstellingstekst)

// Payment details close the last page.
#v(1fr)
#let veld(naam, waarde) = {
  label(naam)
  v(1.8mm, weak: true)
  text(weight: "medium", waarde)
}
#block(breakable: false, width: 100%, above: 10mm, stroke: (top: dik), inset: (top: 4mm), {
  grid(
    columns: (auto, 1fr, rechts),
    column-gutter: 8mm,
    veld("IBAN", eigen.iban),
    veld("Ten name van", eigen.tenaamstelling),
    // A credit note asks for no payment.
    if not credit {
      grid(
        columns: (1fr, auto),
        veld("Uiterlijk betalen op", f.vervaldatum),
        if f.nummer != none { veld("Onder vermelding van", f.nummer) },
      )
    },
  )
  if f.voettekst != "" {
    v(5mm, weak: true)
    text(size: 8.5pt, fill: grijs, f.voettekst)
  }
})
