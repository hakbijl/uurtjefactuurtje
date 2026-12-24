// Klanten: list with full details, add, change, archive and delete (only when not on
// any invoice).

import type { Klant } from "../api";
import { api } from "../api";
import { bevestig } from "../dialoog";
import { el, knop } from "../dom";
import { klantDialoog, legeKlant } from "../klantformulier";

let toonGearchiveerd = false;

export async function toonKlanten(inhoud: HTMLElement): Promise<void> {
  const klanten = await api.klantenLijst();
  const opnieuw = (): Promise<void> => toonKlanten(inhoud);

  const nieuw = knop("Nieuwe klant…", "primair", async () => {
    const opgeslagen = await klantDialoog("Nieuwe klant", legeKlant(""), async (invoer) => {
      await api.klantToevoegen(invoer);
    });
    if (opgeslagen) {
      await opnieuw();
    }
  });

  const archiefKeuze = el("input", { type: "checkbox", id: "toon-gearchiveerd" });
  archiefKeuze.checked = toonGearchiveerd;
  archiefKeuze.addEventListener("change", () => {
    toonGearchiveerd = archiefKeuze.checked;
    void opnieuw();
  });

  const zichtbaar = klanten.filter((klant) => toonGearchiveerd || !klant.gearchiveerd);
  const rijen = zichtbaar.map((klant) => klantRij(klant, opnieuw));
  if (rijen.length === 0) {
    rijen.push(
      el(
        "tr",
        {},
        el(
          "td",
          { colspan: "4", class: "leeg" },
          klanten.length === 0
            ? "Nog geen klanten. Voeg een klant toe met Nieuwe klant, of direct bij het maken van een factuur."
            : "Geen klanten om te tonen.",
        ),
      ),
    );
  }

  inhoud.replaceChildren(
    el("header", { class: "kop" }, el("h1", {}, "Klanten"), nieuw),
    el(
      "p",
      { class: "keuze" },
      archiefKeuze,
      el("label", { for: archiefKeuze.id }, "Gearchiveerde klanten tonen"),
    ),
    el(
      "table",
      { class: "lijst klanten" },
      el(
        "thead",
        {},
        el(
          "tr",
          {},
          el("th", { scope: "col" }, "Naam"),
          el("th", { scope: "col" }, "Adres"),
          el("th", { scope: "col" }, "E-mail"),
          el("th", { scope: "col" }, el("span", { class: "verborgen" }, "Acties")),
        ),
      ),
      el("tbody", {}, ...rijen),
    ),
  );
}

function klantRij(klant: Klant, opnieuw: () => Promise<void>): HTMLTableRowElement {
  const naam = el("td", {}, klant.naam);
  if (klant.gearchiveerd) {
    naam.append(" ", el("span", { class: "label" }, "gearchiveerd"));
  }
  if (klant.tav !== "") {
    naam.append(el("span", { class: "regel zacht" }, `t.a.v. ${klant.tav}`));
  }
  const adres = el(
    "td",
    {},
    ...[klant.adres, `${klant.postcode} ${klant.plaats}`.trim()]
      .filter((regel) => regel !== "")
      .map((regel) => el("span", { class: "regel" }, regel)),
  );
  const acties = el(
    "td",
    { class: "acties" },
    knop("Wijzigen…", "klein", async () => {
      const opgeslagen = await klantDialoog("Klant wijzigen", klant, (invoer) =>
        api.klantWijzigen(klant.id, invoer),
      );
      if (opgeslagen) {
        await opnieuw();
      }
    }),
    klant.gearchiveerd
      ? knop("Uit archief halen", "klein", async () => {
          await api.klantUitArchief(klant.id);
          await opnieuw();
        })
      : knop("Archiveren", "klein", async () => {
          await api.klantArchiveren(klant.id);
          await opnieuw();
        }),
  );
  if (!klant.in_gebruik) {
    acties.append(
      knop("Verwijderen", "klein gevaar", async () => {
        const zeker = await bevestig(
          "Klant verwijderen?",
          [`${klant.naam} wordt verwijderd. Dit kun je niet ongedaan maken.`],
          "Verwijderen",
        );
        if (zeker) {
          await api.klantVerwijderen(klant.id);
          await opnieuw();
        }
      }),
    );
  }
  return el("tr", {}, naam, adres, el("td", {}, klant.email), acties);
}
