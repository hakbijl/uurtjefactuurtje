// Resultaat: turnover, costs and result per calendar year, and their total.

import type { Jaarresultaat } from "../api";
import { api } from "../api";
import { el } from "../dom";

export async function toonResultaat(inhoud: HTMLElement): Promise<void> {
  const overzicht = await api.resultaatOverzicht();
  const rijen = overzicht.jaren.map(jaarRij);
  if (rijen.length === 0) {
    rijen.push(
      el(
        "tr",
        {},
        el(
          "td",
          { colspan: "4", class: "leeg" },
          "Nog geen verstuurde facturen of kosten.",
        ),
      ),
    );
  }

  inhoud.replaceChildren(
    el("header", { class: "kop" }, el("h1", {}, "Resultaat")),
    el(
      "section",
      { class: "jaartotaal", "aria-label": "Totaal resultaat" },
      el("p", { class: "jaarkop" }, overzicht.kop),
      el("p", { class: "jaarbedrag" }, overzicht.totaal),
      el("p", { class: "toelichting" }, "Resultaat is omzet min kosten."),
    ),
    el(
      "table",
      { class: "lijst" },
      el(
        "thead",
        {},
        el(
          "tr",
          {},
          el("th", { scope: "col" }, "Jaar"),
          el("th", { scope: "col", class: "bedrag" }, "Omzet"),
          el("th", { scope: "col", class: "bedrag" }, "Kosten"),
          el("th", { scope: "col", class: "bedrag" }, "Resultaat"),
        ),
      ),
      el("tbody", {}, ...rijen),
    ),
  );
}

function jaarRij(jaar: Jaarresultaat): HTMLTableRowElement {
  return el(
    "tr",
    {},
    el("th", { scope: "row" }, String(jaar.jaar)),
    el("td", { class: "bedrag" }, jaar.omzet),
    el("td", { class: "bedrag" }, jaar.kosten),
    el("td", { class: "bedrag" }, jaar.resultaat),
  );
}
