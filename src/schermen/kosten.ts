// Kosten: costs per calendar year with their total, and a receipt per cost entry.

import type { Kost, KostInvoer } from "../api";
import { api, foutMelding } from "../api";
import { bevestig, formulierDialoog, toonFout } from "../dialoog";
import { el, knop } from "../dom";
import { bedragveld, datumveld, metToelichting, toonVeldfouten, veld, waarde } from "../formulier";

// Kept while the program runs, so returning to the screen keeps the year. After saving
// it becomes the year of the saved entry, so that entry is in view.
let gekozenJaar: number | null = null;

export async function toonKosten(inhoud: HTMLElement): Promise<void> {
  const [jaren, ditJaar] = await Promise.all([api.kostenJaren(), api.ditJaar()]);
  const jaar = gekozenJaar ?? ditJaar;
  const overzicht = await api.kostenOverzicht(jaar);
  const opnieuw = (): Promise<void> => toonKosten(inhoud);

  const nieuw = knop("Nieuwe kosten…", "primair", async () => {
    const begin: KostInvoer = { datum: await api.vandaag(), omschrijving: "", bedrag: "" };
    const opgeslagen = await kostDialoog("Nieuwe kosten", begin, async (invoer) => {
      gekozenJaar = await api.kostToevoegen(invoer);
    });
    if (opgeslagen) {
      await opnieuw();
    }
  });

  const keuze = el("select", { id: "kostenjaar" });
  for (const optie of jaren) {
    const element = el("option", { value: String(optie) }, String(optie));
    element.selected = optie === jaar;
    keuze.append(element);
  }
  keuze.addEventListener("change", () => {
    gekozenJaar = Number(keuze.value);
    void opnieuw();
  });

  const rijen = overzicht.kosten.map((kost) => kostRij(kost, opnieuw));
  if (rijen.length === 0) {
    rijen.push(
      el(
        "tr",
        {},
        el(
          "td",
          { colspan: "5", class: "leeg" },
          `Geen kosten in ${jaar}. Kies Nieuwe kosten om kosten toe te voegen.`,
        ),
      ),
    );
  }

  inhoud.replaceChildren(
    el("header", { class: "kop" }, el("h1", {}, "Kosten"), nieuw),
    el(
      "section",
      { class: "jaartotaal", "aria-label": "Totaal kosten" },
      el("label", { for: keuze.id }, "Kosten in "),
      keuze,
      el("p", { class: "jaarbedrag" }, overzicht.totaal),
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
          el("th", { scope: "col" }, "Datum"),
          el("th", { scope: "col" }, "Omschrijving"),
          el("th", { scope: "col", class: "bedrag" }, "Bedrag"),
          el("th", { scope: "col" }, "Bon"),
          el("th", { scope: "col" }, el("span", { class: "verborgen" }, "Acties")),
        ),
      ),
      el("tbody", {}, ...rijen),
    ),
  );
}

function kostRij(kost: Kost, opnieuw: () => Promise<void>): HTMLTableRowElement {
  const bon = el("td", { class: "bon" });
  if (kost.bon === null) {
    bon.append(
      knop("Bon toevoegen…", "klein", async () => {
        try {
          if ((await api.bonKiezen(kost.id)) === null) {
            return;
          }
        } catch (fout) {
          await toonFout("Bon niet toegevoegd", fout);
          return;
        }
        await opnieuw();
      }),
    );
  } else {
    bon.append(
      knop("Bekijken", "klein", () =>
        api.bonBekijken(kost.id).catch((fout: unknown) => toonFout("Bon niet geopend", fout)),
      ),
      knop("Bon verwijderen", "klein", async () => {
        const zeker = await bevestig(
          "Bon verwijderen?",
          [`De bon bij ${kost.omschrijving} wordt verwijderd.`],
          "Verwijderen",
        );
        if (zeker) {
          await api.bonVerwijderen(kost.id);
          await opnieuw();
        }
      }),
    );
  }
  const acties = el(
    "td",
    { class: "acties" },
    knop("Wijzigen…", "klein", async () => {
      const begin: KostInvoer = {
        datum: kost.datum,
        omschrijving: kost.omschrijving,
        bedrag: kost.bedrag_invoer,
      };
      const opgeslagen = await kostDialoog("Kosten wijzigen", begin, async (invoer) => {
        gekozenJaar = await api.kostWijzigen(kost.id, invoer);
      });
      if (opgeslagen) {
        await opnieuw();
      }
    }),
    knop("Verwijderen", "klein gevaar", async () => {
      const zeker = await bevestig(
        "Kosten verwijderen?",
        [
          `${kost.omschrijving} (${kost.bedrag}) wordt verwijderd${kost.bon === null ? "" : ", met de bon"}. Dit kun je niet ongedaan maken.`,
        ],
        "Verwijderen",
      );
      if (zeker) {
        await api.kostVerwijderen(kost.id);
        await opnieuw();
      }
    }),
  );
  return el(
    "tr",
    {},
    el("td", { class: "datum" }, kost.datum),
    el("td", {}, kost.omschrijving),
    el("td", { class: "bedrag" }, kost.bedrag),
    bon,
    acties,
  );
}

/** Opens the cost form; `opslaan` stores the input. Resolves with true when saved. */
function kostDialoog(
  titel: string,
  begin: KostInvoer,
  opslaan: (invoer: KostInvoer) => Promise<void>,
): Promise<boolean> {
  const algemeneFout = el("p", { class: "fout", role: "alert" });
  algemeneFout.hidden = true;
  const velden = [
    datumveld("datum", "Datum", begin.datum),
    veld("omschrijving", "Omschrijving", begin.omschrijving),
    metToelichting(
      bedragveld("bedrag", "Bedrag", begin.bedrag),
      "Het hele bedrag dat je betaalde, met btw. Met de KOR krijg je btw niet terug.",
    ),
    algemeneFout,
  ];
  return formulierDialoog(titel, velden, "Opslaan", async (formulier) => {
    algemeneFout.hidden = true;
    const invoer: KostInvoer = {
      datum: waarde(formulier, "datum"),
      omschrijving: waarde(formulier, "omschrijving"),
      bedrag: waarde(formulier, "bedrag"),
    };
    try {
      await opslaan(invoer);
      return true;
    } catch (fout) {
      if (!toonVeldfouten(formulier, fout)) {
        algemeneFout.textContent = foutMelding(fout);
        algemeneFout.hidden = false;
      }
      return false;
    }
  });
}
