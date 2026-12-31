// One invoice: an editor for a concept, a read-only view with actions for a final invoice.

import type { Adres, ConceptInvoer, FactuurWeergave, Klant, Melding, RegelInvoer } from "../api";
import { api, isFoutData } from "../api";
import type { Optie } from "../autocomplete";
import { combobox } from "../autocomplete";
import { bevestig, formulierDialoog, toonFout } from "../dialoog";
import { el, knop } from "../dom";
import {
  alsBedrag,
  datumveld,
  foutRuimte,
  markeerVeldfouten,
  metToelichting,
  toonVeldfouten,
  waarde,
} from "../formulier";
import { klantDialoog, legeKlant } from "../klantformulier";
import type { Navigatie } from "../navigatie";
import { metLink, paginaLink } from "../pagina";

/** Delay before the totals are recalculated while typing. */
const REKEN_VERTRAGING_MS = 150;

/** Delay after the last keystroke before a concept is saved. */
const BEWAAR_VERTRAGING_MS = 500;

const REGELDELEN = ["omschrijving", "aantal", "stukprijs"] as const;
type Regeldeel = (typeof REGELDELEN)[number];

/**
 * Opens an invoice, or the editor for a new one when `id` is null. A final invoice
 * shows `melding` in its status line.
 */
export async function toonFactuur(
  inhoud: HTMLElement,
  nav: Navigatie,
  id: number | null,
  melding: string,
): Promise<void> {
  if (id === null) {
    await toonEditor(inhoud, nav, null);
    return;
  }
  const factuur = await api.factuurHaal(id);
  if (factuur.status === "concept") {
    await toonEditor(inhoud, nav, factuur);
  } else {
    toonDefinitief(inhoud, nav, factuur, melding);
  }
}

function adresBlok(adres: Adres | null): HTMLElement {
  const blok = el("div", { class: "adres" });
  if (adres !== null) {
    blok.append(el("div", {}, adres.naam));
    if (adres.tav !== "") {
      blok.append(el("div", {}, `t.a.v. ${adres.tav}`));
    }
    blok.append(el("div", {}, adres.adres), el("div", {}, `${adres.postcode}  ${adres.plaats}`));
  }
  return blok;
}

function terugKnop(nav: Navigatie): HTMLElement {
  return el("p", { class: "terug" }, knop("← Facturen", "link", () => nav.facturen()));
}

function editorTitel(factuur: FactuurWeergave | null): string {
  if (factuur === null) {
    return "Nieuwe factuur";
  }
  if (factuur.credit_van !== null) {
    return "Creditfactuur (concept)";
  }
  return "Factuur (concept)";
}

async function toonEditor(
  inhoud: HTMLElement,
  nav: Navigatie,
  factuur: FactuurWeergave | null,
): Promise<void> {
  let id = factuur?.id ?? null;
  let klantId = factuur?.klant_id ?? null;
  const vandaag = factuur === null ? await api.vandaag() : "";

  // The concept saves itself: right away on a change, 500 ms after typing stops. A
  // new invoice is stored at its first change. Saves run one after the other.
  let gewijzigd = false;
  let mislukt = false;
  let bewaarTimer: number | undefined;
  let bewaren: Promise<void> = Promise.resolve();
  const bewaarNu = (): Promise<void> => {
    window.clearTimeout(bewaarTimer);
    if (gewijzigd) {
      gewijzigd = false;
      bewaren = bewaren.then(bewaarEenmaal);
    }
    return bewaren;
  };
  const bewaarStraks = (): void => {
    gewijzigd = true;
    window.clearTimeout(bewaarTimer);
    bewaarTimer = window.setTimeout(() => void bewaarNu(), BEWAAR_VERTRAGING_MS);
  };
  nav.bewaakVerlaten(async () => {
    await bewaarNu();
    return (
      !mislukt ||
      bevestig(
        "Factuur niet bewaard",
        ["Je laatste wijzigingen zijn niet bewaard. Wil je deze factuur toch verlaten?"],
        "Toch verlaten",
      )
    );
  });

  const titel = el("h1", {}, editorTitel(factuur));
  // Says that a change was saved: "Bewaard" when the concept is first stored.
  const bewaardHint = el("p", { class: "toelichting bewaard", role: "status" });
  const status = el("p", { class: "status", role: "status" });

  // Client with autocomplete; choosing fills in the address.
  const klantInvoer = el("input", {
    id: "klant",
    type: "text",
    autocomplete: "off",
    placeholder: "Typ een deel van de naam",
  });
  klantInvoer.value = factuur?.klant?.naam ?? "";
  const klantMelding = foutRuimte(klantInvoer);
  let adres = adresBlok(factuur?.klant ?? null);
  const toonAdres = (nieuw: Adres | null): void => {
    const blok = adresBlok(nieuw);
    adres.replaceWith(blok);
    adres = blok;
  };
  const kiesKlant = (klant: Klant): void => {
    klantId = klant.id;
    klantInvoer.value = klant.naam;
    klantMelding.hidden = true;
    toonAdres(klant);
    gewijzigd = true;
    void bewaarNu();
  };
  const nieuweKlant = async (naam: string): Promise<void> => {
    await klantDialoog("Nieuwe klant", legeKlant(naam), async (invoer) => {
      kiesKlant(await api.klantToevoegen(invoer));
    });
  };
  const klantKeuze = combobox(klantInvoer, async (tekst) => {
    const gezocht = tekst.trim();
    const klanten = await api.klantenZoeken(gezocht);
    const opties: Optie[] = klanten.map((klant) => ({
      label: klant.naam,
      detail: klant.plaats,
      kies: () => kiesKlant(klant),
    }));
    if (gezocht !== "") {
      opties.push({
        label: `Nieuwe klant „${gezocht}” toevoegen`,
        detail: "",
        kies: () => void nieuweKlant(gezocht),
      });
    }
    return opties;
  });
  const nieuweKlantKnop = knop("Nieuwe klant…", "", () =>
    nieuweKlant(klantId === null ? klantInvoer.value.trim() : ""),
  );
  klantInvoer.addEventListener("input", () => {
    klantId = null;
    toonAdres(null);
  });
  klantInvoer.addEventListener("blur", (gebeurtenis) => {
    // Moving to "Nieuwe klant…" is the way to add the typed name, not a mistake.
    const zonderKeuze =
      klantId === null &&
      klantInvoer.value.trim() !== "" &&
      gebeurtenis.relatedTarget !== nieuweKlantKnop;
    klantMelding.textContent = zonderKeuze
      ? "Kies een klant uit de lijst, of kies Nieuwe klant…"
      : "";
    klantMelding.hidden = !zonderKeuze;
  });

  // Dates; the delivery date follows the invoice date until it is changed.
  const factuurdatumVeld = datumveld(
    "factuurdatum",
    "Factuurdatum",
    factuur?.factuurdatum ?? vandaag,
  );
  const leverdatumVeld = metToelichting(
    datumveld("leverdatum", "Leverdatum", factuur?.leverdatum ?? vandaag),
    "Wanneer je het werk deed of leverde.",
  );
  const factuurdatum = factuurdatumVeld.querySelector("input");
  const leverdatum = leverdatumVeld.querySelector("input");
  if (factuurdatum === null || leverdatum === null) {
    throw new Error("Datumvelden ontbreken");
  }
  let leverdatumVolgt = factuurdatum.value === leverdatum.value;
  factuurdatum.addEventListener("input", () => {
    if (leverdatumVolgt) {
      leverdatum.value = factuurdatum.value;
    }
  });
  leverdatum.addEventListener("input", () => {
    leverdatumVolgt = leverdatum.value === factuurdatum.value;
  });

  // Invoice lines.
  const regels = el("tbody", {});
  const totaal = el("output", {
    class: "bedrag",
    "aria-live": "polite",
    "aria-describedby": "totaal-uitleg",
  });
  const toevoegen = knop("+ Regel toevoegen", "", () => {
    voegRegelToe(legeRegel()).querySelector("input")?.focus();
  });

  const deel = (rij: HTMLTableRowElement, naam: Regeldeel): HTMLInputElement => {
    const invoer = rij.querySelector(`input[data-deel="${naam}"]`);
    if (!(invoer instanceof HTMLInputElement)) {
      throw new Error(`Regelveld ${naam} ontbreekt`);
    }
    return invoer;
  };
  const leesRegels = (): RegelInvoer[] =>
    Array.from(regels.rows, (rij) => ({
      omschrijving: deel(rij, "omschrijving").value,
      aantal: deel(rij, "aantal").value,
      stukprijs: deel(rij, "stukprijs").value,
    }));
  // Field names match the Rust validation errors, e.g. "regels.2.aantal".
  const hernummer = (): void => {
    Array.from(regels.rows).forEach((rij, index) => {
      for (const naam of REGELDELEN) {
        deel(rij, naam).name = `regels.${index}.${naam}`;
      }
    });
  };

  let rekenTimer: number | undefined;
  let rekenVerzoek = 0;
  const bereken = async (): Promise<void> => {
    rekenVerzoek += 1;
    const nummer = rekenVerzoek;
    const rijen = Array.from(regels.rows);
    const uitkomst = await api.bereken(leesRegels());
    if (nummer !== rekenVerzoek) {
      return;
    }
    uitkomst.regels.forEach((regel, index) => {
      const rij = rijen[index];
      const cel = rij?.cells.item(3);
      if (rij && cel) {
        // No error while the row is still being filled in.
        const ingevuld =
          deel(rij, "aantal").value.trim() !== "" && deel(rij, "stukprijs").value.trim() !== "";
        const fout = ingevuld ? regel.fout : null;
        cel.textContent = regel.regeltotaal ?? fout ?? "";
        cel.classList.toggle("fout", fout !== null);
      }
    });
    totaal.textContent = uitkomst.totaal;
  };
  const herbereken = (): void => {
    window.clearTimeout(rekenTimer);
    rekenTimer = window.setTimeout(() => void bereken(), REKEN_VERTRAGING_MS);
  };

  function regelInvoer(naam: Regeldeel, label: string, tekst: string): HTMLInputElement {
    const invoer = el("input", {
      type: "text",
      autocomplete: "off",
      "data-deel": naam,
      "aria-label": label,
    });
    invoer.value = tekst;
    return invoer;
  }

  function voegRegelToe(regel: RegelInvoer): HTMLTableRowElement {
    const omschrijving = regelInvoer("omschrijving", "Omschrijving", regel.omschrijving);
    const aantal = regelInvoer("aantal", "Aantal", regel.aantal);
    const stukprijs = regelInvoer("stukprijs", "Stukprijs", regel.stukprijs);
    aantal.inputMode = "decimal";
    alsBedrag(stukprijs);
    const suggesties = combobox(omschrijving, async (tekst) =>
      (await api.regelSuggesties(tekst)).map((suggestie) => ({
        label: suggestie.omschrijving,
        detail: suggestie.stukprijs_tekst,
        kies: () => {
          omschrijving.value = suggestie.omschrijving;
          stukprijs.value = suggestie.stukprijs;
          bewaarStraks();
          herbereken();
        },
      })),
    );
    const verwijder = knop("×", "verwijder", () => verwijderRegel(rij));
    verwijder.setAttribute("aria-label", "Regel verwijderen");
    verwijder.title = "Regel verwijderen";
    const rij = el(
      "tr",
      {},
      el("td", {}, suggesties, foutRuimte(omschrijving)),
      el("td", { class: "getal" }, aantal, foutRuimte(aantal)),
      el("td", { class: "getal" }, stukprijs, foutRuimte(stukprijs)),
      el("td", { class: "bedrag" }),
      el("td", {}, verwijder),
    );
    regels.append(rij);
    hernummer();
    return rij;
  }

  function verwijderRegel(rij: HTMLTableRowElement): void {
    const index = Array.from(regels.rows).indexOf(rij);
    rij.remove();
    if (regels.rows.length === 0) {
      voegRegelToe(legeRegel());
    }
    hernummer();
    bewaarStraks();
    herbereken();
    const volgende = regels.rows.item(index);
    (volgende?.querySelector("input") ?? toevoegen).focus();
  }

  // Enter moves to the next field; on the last field it adds a line.
  regels.addEventListener("keydown", (gebeurtenis) => {
    if (gebeurtenis.key !== "Enter" || !(gebeurtenis.target instanceof HTMLInputElement)) {
      return;
    }
    gebeurtenis.preventDefault();
    const velden = Array.from(regels.querySelectorAll("input"));
    const volgende = velden[velden.indexOf(gebeurtenis.target) + 1];
    (volgende ?? voegRegelToe(legeRegel()).querySelector("input"))?.focus();
  });

  for (const regel of factuur?.regels ?? []) {
    voegRegelToe({
      omschrijving: regel.omschrijving,
      aantal: regel.aantal,
      stukprijs: regel.stukprijs_invoer,
    });
  }
  if (regels.rows.length === 0) {
    voegRegelToe(legeRegel());
  }

  const verzamel = (): ConceptInvoer => ({
    klant_id: klantId,
    factuurdatum: factuurdatum.value,
    leverdatum: leverdatum.value,
    regels: leesRegels(),
  });

  const formulier = el(
    "div",
    { class: "factuur" },
    el(
      "div",
      { class: "naast" },
      el(
        "div",
        { class: "veld" },
        el("label", { for: klantInvoer.id }, "Klant"),
        el("div", { class: "klantkeuze" }, klantKeuze, nieuweKlantKnop),
        klantMelding,
        adres,
      ),
      el("div", { class: "datums" }, factuurdatumVeld, leverdatumVeld),
    ),
    el(
      "table",
      { class: "regels" },
      el(
        "thead",
        {},
        el(
          "tr",
          {},
          el("th", { scope: "col" }, "Omschrijving"),
          el("th", { scope: "col", class: "getal" }, "Aantal"),
          el("th", { scope: "col", class: "getal" }, "Stukprijs"),
          el("th", { scope: "col", class: "bedrag" }, "Totaal"),
          el("th", { scope: "col", class: "knopkolom" }, el("span", { class: "verborgen" }, "Verwijderen")),
        ),
      ),
      regels,
    ),
    el(
      "div",
      { class: "onder" },
      toevoegen,
      el(
        "div",
        { class: "totaalblok" },
        el("p", { class: "totaal" }, "Totaal ", totaal),
        el(
          "p",
          { class: "toelichting", id: "totaal-uitleg" },
          "Zonder btw: je valt onder de ",
          paginaLink("kleineondernemersregeling", "kor"),
          ". Dit is het hele bedrag.",
        ),
      ),
    ),
  );
  formulier.addEventListener("input", (gebeurtenis) => {
    status.textContent = "";
    bewaarStraks();
    if (regels.contains(gebeurtenis.target as Node)) {
      herbereken();
    }
  });
  formulier.addEventListener("change", () => void bewaarNu());

  /** Saves the current input once. Input that cannot be read is marked at its field. */
  async function bewaarEenmaal(): Promise<void> {
    try {
      const bewaard = await api.conceptBewaren(id, verzamel());
      bewaardHint.textContent = id === null ? "Bewaard" : "Bijgewerkt";
      if (id === null) {
        id = bewaard.id;
        titel.textContent = "Factuur (concept)";
        verwijderen.hidden = false;
      }
      markeerVeldfouten(formulier, bewaard.fouten);
      mislukt = false;
    } catch (fout) {
      mislukt = true;
      bewaardHint.textContent = "";
      await toonFout("Factuur niet bewaard", fout);
    }
  }

  /** Saves pending input and returns the invoice id, creating the concept if needed. */
  const bewaardId = async (): Promise<number | null> => {
    gewijzigd ||= id === null;
    await bewaarNu();
    return mislukt ? null : id;
  };

  // Marking as sent gives the invoice its number; the save dialog for the pdf to
  // send then opens straight away.
  const markeerVerstuurd = async (): Promise<void> => {
    const factuurId = await bewaardId();
    if (factuurId === null) {
      return;
    }
    // Missing details are reported before anything is asked.
    let meldingen: Melding[];
    try {
      meldingen = await api.definitiefControleren(factuurId);
    } catch (fout) {
      if (isFoutData(fout) && fout.instellingen_ontbreken) {
        if (await bevestig("Nog niet als verstuurd gemarkeerd", [fout.melding], "Naar Instellingen")) {
          nav.instellingen();
        }
      } else {
        await toonFout("Nog niet als verstuurd gemarkeerd", fout);
      }
      return;
    }
    const zeker = await bevestig(
      meldingen.length === 0 ? "Factuur als verstuurd markeren?" : "Let op",
      [
        ...meldingen.map((melding) => metLink(melding.tekst, melding.link)),
        "De factuur krijgt een nummer en je kunt hem daarna niet meer wijzigen. Je kiest nog wel waar je de pdf opslaat.",
      ],
      meldingen.length === 0 ? "Markeren als verstuurd" : "Toch markeren als verstuurd",
    );
    if (!zeker) {
      return;
    }
    try {
      await api.definitiefMaken(
        factuurId,
        meldingen.map((melding) => melding.soort),
      );
    } catch (fout) {
      await toonFout("Niet als verstuurd gemarkeerd", fout);
      return;
    }
    nav.factuur(factuurId, await pdfMelding(factuurId));
  };

  const verwijderen = knop("Concept verwijderen", "gevaar apart", async () => {
    const factuurId = await bewaardId();
    if (factuurId === null) {
      return;
    }
    const zeker = await bevestig(
      "Concept verwijderen?",
      ["Een verwijderd concept krijg je niet terug."],
      "Verwijderen",
    );
    if (!zeker) {
      return;
    }
    try {
      await api.factuurVerwijderen(factuurId);
      nav.facturen();
    } catch (fout) {
      await toonFout("Concept niet verwijderd", fout);
    }
  });
  verwijderen.hidden = id === null;

  inhoud.replaceChildren(
    terugKnop(nav),
    el(
      "header",
      { class: "kop" },
      titel,
      bewaardHint,
    ),
    ...(factuur?.credit_van == null ? [] : [creditRegel(factuur.credit_van)]),
    formulier,
    el(
      "div",
      { class: "knoppen acties" },
      verwijderen,
      knop("Voorbeeld-pdf…", "", async () => {
        const factuurId = await bewaardId();
        if (factuurId !== null) {
          status.textContent = await pdfMelding(factuurId);
        }
      }),
      knop("Markeren als verstuurd…", "primair", markeerVerstuurd),
    ),
    status,
  );
  await bereken();
  if (factuur === null) {
    klantInvoer.focus();
  }
}

/**
 * Saves invoice `id` as a pdf through the save dialog and opens it; returns the line
 * for the status.
 */
async function pdfMelding(id: number): Promise<string> {
  try {
    const opgeslagen = await api.pdfOpslaan(id);
    if (opgeslagen !== null) {
      return opgeslagen.geopend
        ? `Pdf opgeslagen: ${opgeslagen.pad}`
        : `Pdf opgeslagen: ${opgeslagen.pad}. Openen lukte niet, dus open hem zelf.`;
    }
  } catch (fout) {
    await toonFout("Pdf niet opgeslagen", fout);
  }
  return "Pdf niet opgeslagen. Kies Pdf opslaan… om hem alsnog op te slaan.";
}

/** Line under the title of a credit invoice, naming the invoice it reverses. */
function creditRegel(origineel: string): HTMLElement {
  return el("p", { class: "credit-regel" }, `Draait factuur ${origineel} terug.`);
}

function legeRegel(): RegelInvoer {
  return { omschrijving: "", aantal: "", stukprijs: "" };
}

function toonDefinitief(
  inhoud: HTMLElement,
  nav: Navigatie,
  factuur: FactuurWeergave,
  melding: string,
): void {
  const nummer = factuur.nummer ?? "";
  const opnieuw = (): void => nav.factuur(factuur.id);

  const regels = factuur.regels.map((regel) =>
    el(
      "tr",
      {},
      el("td", {}, regel.omschrijving),
      el("td", { class: "getal" }, regel.aantal),
      el("td", { class: "getal" }, regel.stukprijs),
      el("td", { class: "bedrag" }, regel.regeltotaal),
    ),
  );

  const status = el("p", { class: "status", role: "status" }, melding);
  // Payment action last: it is the primary one while the invoice is unpaid.
  const acties = el("div", { class: "knoppen acties" });
  if (factuur.betaald_op === null) {
    acties.append(
      knop("Markeren als betaald…", "primair", async () => {
        const opgeslagen = await formulierDialoog(
          `Factuur ${nummer} betaald`,
          [datumveld("betaald_op", "Betaaldatum", await api.vandaag())],
          "Opslaan",
          async (formulier) => {
            try {
              await api.betaaldMarkeren(factuur.id, waarde(formulier, "betaald_op"));
              return true;
            } catch (fout) {
              if (!toonVeldfouten(formulier, fout)) {
                await toonFout("Betaaldatum niet opgeslagen", fout);
              }
              return false;
            }
          },
        );
        if (opgeslagen) {
          opnieuw();
        }
      }),
    );
  } else {
    acties.append(
      knop("Betaling ongedaan maken", "", async () => {
        const zeker = await bevestig(
          "Betaling ongedaan maken?",
          [`De betaaldatum ${factuur.betaald_op ?? ""} verdwijnt en de factuur staat weer op niet betaald.`],
          "Ongedaan maken",
        );
        if (zeker) {
          await api.betalingOngedaan(factuur.id);
          opnieuw();
        }
      }),
    );
  }
  acties.prepend(
    knop("Terugdraaien…", "", async () => {
      const zeker = await bevestig(
        `Factuur ${nummer} terugdraaien?`,
        [
          `Je maakt een creditfactuur: een factuur met min-bedragen die factuur ${nummer} ongedaan maakt. Stuur die ook naar je klant.`,
          "De creditfactuur begint als concept, zodat je hem kunt nakijken.",
        ],
        "Creditfactuur maken",
      );
      if (zeker) {
        nav.factuur(await api.crediteren(factuur.id));
      }
    }),
    knop("Pdf opslaan…", "", async () => {
      status.textContent = await pdfMelding(factuur.id);
    }),
  );
  // Only the last invoice of its year can go, so the numbering keeps no gaps.
  if (factuur.verwijderbaar) {
    acties.prepend(
      knop("Verwijderen…", "gevaar apart", async () => {
        const zeker = await bevestig(
          `Factuur ${nummer} verwijderen?`,
          [
            "Al naar je klant gestuurd? Kies dan liever Terugdraaien. Zo maak je een creditfactuur.",
            `Je volgende factuur krijgt dan weer nummer ${nummer}.`,
          ],
          "Verwijderen",
        );
        if (!zeker) {
          return;
        }
        try {
          await api.factuurVerwijderen(factuur.id);
          nav.facturen();
        } catch (fout) {
          await toonFout("Factuur niet verwijderd", fout);
        }
      }),
    );
  }

  inhoud.replaceChildren(
    terugKnop(nav),
    el(
      "header",
      { class: "kop" },
      el("h1", {}, factuur.credit_van === null ? `Factuur ${nummer}` : `Creditfactuur ${nummer}`),
    ),
    ...(factuur.credit_van === null ? [] : [creditRegel(factuur.credit_van)]),
    el(
      "p",
      { class: factuur.betaald_op === null ? "status-regel" : "status-regel betaald" },
      factuur.betaald_op === null
        ? `Niet betaald, vervalt op ${factuur.vervaldatum}`
        : `Betaald op ${factuur.betaald_op}`,
    ),
    el(
      "div",
      { class: "naast" },
      el("div", {}, el("h2", {}, "Klant"), adresBlok(factuur.klant)),
      el(
        "dl",
        { class: "datums" },
        el("dt", {}, "Factuurdatum"),
        el("dd", {}, factuur.factuurdatum),
        el("dt", {}, "Leverdatum"),
        el("dd", {}, factuur.leverdatum),
        el("dt", {}, "Vervaldatum"),
        el("dd", {}, factuur.vervaldatum),
      ),
    ),
    el(
      "table",
      { class: "regels" },
      el(
        "thead",
        {},
        el(
          "tr",
          {},
          el("th", { scope: "col" }, "Omschrijving"),
          el("th", { scope: "col", class: "getal" }, "Aantal"),
          el("th", { scope: "col", class: "getal" }, "Stukprijs"),
          el("th", { scope: "col", class: "bedrag" }, "Totaal"),
        ),
      ),
      el("tbody", {}, ...regels),
    ),
    el("p", { class: "totaal" }, "Totaal ", el("strong", { class: "bedrag" }, factuur.totaal)),
    acties,
    status,
  );
}
