// Facturen: turnover against the KOR threshold, status filter and the invoice list.

import type { FactuurSamenvatting, Filter } from "../api";
import { api } from "../api";
import { el, knop } from "../dom";
import type { Navigatie } from "../navigatie";
import { paginaLink } from "../pagina";

const FILTERS: { filter: Filter; tekst: string }[] = [
  { filter: "alle", tekst: "Alle" },
  { filter: "concept", tekst: "Concept" },
  { filter: "openstaand", tekst: "Niet betaald" },
  { filter: "betaald", tekst: "Betaald" },
];

// Kept while the program runs, so returning to the list keeps the choices.
let gekozenJaar: number | null = null;
let gekozenFilter: Filter = "alle";

export async function toonFacturen(inhoud: HTMLElement, nav: Navigatie): Promise<void> {
  const [jaren, ditJaar, facturen] = await Promise.all([
    api.jaren(),
    api.ditJaar(),
    api.facturenLijst(gekozenFilter),
  ]);
  const jaar = gekozenJaar ?? ditJaar;
  const opnieuw = (): Promise<void> => toonFacturen(inhoud, nav);

  const filterKnoppen = FILTERS.map(({ filter, tekst }) => {
    const element = knop(tekst, "filter", async () => {
      gekozenFilter = filter;
      await opnieuw();
    });
    element.setAttribute("aria-pressed", String(filter === gekozenFilter));
    return element;
  });

  inhoud.replaceChildren(
    el(
      "header",
      { class: "kop" },
      el("h1", {}, "Facturen"),
      knop("Nieuwe factuur", "primair", () => nav.factuur(null)),
    ),
    await omzetBlok(jaren, jaar, opnieuw),
    el("div", { class: "filters", role: "group", "aria-label": "Toon facturen" }, ...filterKnoppen),
    factuurTabel(facturen, nav),
  );
}

async function omzetBlok(
  jaren: number[],
  jaar: number,
  opnieuw: () => Promise<void>,
): Promise<HTMLElement> {
  const overzicht = await api.korOverzicht(jaar);
  const keuze = el("select", { id: "omzetjaar" });
  for (const optie of jaren) {
    const element = el("option", { value: String(optie) }, String(optie));
    element.selected = optie === jaar;
    keuze.append(element);
  }
  keuze.addEventListener("change", () => {
    gekozenJaar = Number(keuze.value);
    void opnieuw();
  });
  const blok = el(
    "section",
    { class: overzicht.waarschuwing ? "omzet let-op" : "omzet", "aria-label": "Omzet" },
    el("label", { for: keuze.id }, "Omzet in "),
    keuze,
    el("p", { class: "omzetbedrag" }, overzicht.tekst),
    el(
      "p",
      { class: "toelichting" },
      "De grens is die van de ",
      paginaLink("kleineondernemersregeling", "kor"),
      " (KOR). Blijf je eronder, dan reken je geen btw.",
    ),
  );
  if (overzicht.waarschuwing) {
    blok.append(
      el(
        "p",
        { class: "waarschuwing", role: "status" },
        "Let op: je zit op 80% of meer van de grens. Kom je erboven, dan moet je je ",
        paginaLink("afmelden voor de KOR", "kor_afmelden"),
        " en btw rekenen. Dat kan dit programma niet.",
      ),
    );
  }
  blok.append(
    el(
      "p",
      { class: "toelichting" },
      "Kreeg je geld zonder factuur, zoals een aanbetaling? Dat staat hier niet bij, dus tel het zelf mee.",
    ),
  );
  return blok;
}

function factuurTabel(facturen: FactuurSamenvatting[], nav: Navigatie): HTMLTableElement {
  const rijen = facturen.map((factuur) => {
    const open = knop(factuur.nummer ?? "Concept", "link", () => nav.factuur(factuur.id));
    const nummer = el("td", {}, open);
    if (factuur.credit) {
      nummer.append(" ", el("span", { class: "label" }, "credit"));
    }
    const rij = el(
      "tr",
      { class: "klikbaar" },
      nummer,
      el("td", { class: "datum" }, factuur.datum),
      el("td", {}, factuur.klant),
      el("td", { class: "bedrag" }, factuur.totaal),
      el("td", { class: `status ${factuur.status}` }, factuur.status_tekst),
    );
    rij.addEventListener("click", (gebeurtenis) => {
      if (gebeurtenis.target !== open) {
        nav.factuur(factuur.id);
      }
    });
    return rij;
  });
  if (rijen.length === 0) {
    rijen.push(
      el(
        "tr",
        {},
        el(
          "td",
          { colspan: "5", class: "leeg" },
          gekozenFilter === "alle"
            ? "Nog geen facturen. Kies Nieuwe factuur om te beginnen. Kom je van Moneybird? Neem je facturen over via Instellingen."
            : "Geen facturen met deze status.",
        ),
      ),
    );
  }
  return el(
    "table",
    { class: "lijst" },
    el(
      "thead",
      {},
      el(
        "tr",
        {},
        el("th", { scope: "col" }, "Nummer"),
        el("th", { scope: "col" }, "Datum"),
        el("th", { scope: "col" }, "Klant"),
        el("th", { scope: "col", class: "bedrag" }, "Totaal"),
        el("th", { scope: "col" }, "Status"),
      ),
    ),
    el("tbody", {}, ...rijen),
  );
}
