// One invoice: an editor for a concept, a read-only view with actions for a final invoice.

import type { Adres, ConceptInvoer, FactuurWeergave, Klant, Melding, RegelInvoer } from "../api";
import { api } from "../api";
import type { Optie } from "../autocomplete";
import { combobox } from "../autocomplete";
import { bevestig, formulierDialoog, toonFout } from "../dialoog";
import { el, knop } from "../dom";
import { foutRuimte, toonVeldfouten, veld, waarde, wisVeldfouten } from "../formulier";
import { klantDialoog, legeKlant } from "../klantformulier";
import type { Navigatie } from "../navigatie";

/** Delay before the totals are recalculated while typing. */
const REKEN_VERTRAGING_MS = 150;

const REGELDELEN = ["omschrijving", "aantal", "stukprijs"] as const;
type Regeldeel = (typeof REGELDELEN)[number];

/** Opens an invoice, or the editor for a new one when `id` is null. */
export async function toonFactuur(
  inhoud: HTMLElement,
  nav: Navigatie,
  id: number | null,
): Promise<void> {
  if (id === null) {
    await toonEditor(inhoud, nav, null);
    return;
  }
  const factuur = await api.factuurHaal(id);
  if (factuur.status === "concept") {
    await toonEditor(inhoud, nav, factuur);
  } else {
    toonDefinitief(inhoud, nav, factuur);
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
    return `Creditfactuur voor ${factuur.credit_van} (concept)`;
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
  let gewijzigd = false;
  const vandaag = factuur === null ? await api.vandaag() : "";
  nav.bewaakVerlaten(
    async () =>
      !gewijzigd ||
      bevestig(
        "Wijzigingen niet opgeslagen",
        ["Je wijzigingen zijn nog niet opgeslagen. Wil je deze factuur verlaten zonder op te slaan?"],
        "Verlaten zonder opslaan",
      ),
  );

  const titel = el("h1", {}, editorTitel(factuur));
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
  klantInvoer.addEventListener("input", () => {
    klantId = null;
    toonAdres(null);
  });
  klantInvoer.addEventListener("blur", () => {
    const zonderKeuze = klantId === null && klantInvoer.value.trim() !== "";
    klantMelding.textContent = zonderKeuze
      ? "Kies een klant uit de lijst, of kies daar Nieuwe klant toevoegen."
      : "";
    klantMelding.hidden = !zonderKeuze;
  });

  // Dates; the delivery date follows the invoice date until it is changed.
  const factuurdatumVeld = veld("factuurdatum", "Factuurdatum", factuur?.factuurdatum ?? vandaag);
  const leverdatumVeld = veld("leverdatum", "Leverdatum", factuur?.leverdatum ?? vandaag);
  const factuurdatum = factuurdatumVeld.querySelector("input");
  const leverdatum = leverdatumVeld.querySelector("input");
  if (factuurdatum === null || leverdatum === null) {
    throw new Error("Datumvelden ontbreken");
  }
  for (const invoer of [factuurdatum, leverdatum]) {
    invoer.placeholder = "dd-mm-jjjj";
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
  const totaal = el("output", { class: "bedrag", "aria-live": "polite" });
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
    stukprijs.inputMode = "decimal";
    const suggesties = combobox(omschrijving, async (tekst) =>
      (await api.regelSuggesties(tekst)).map((suggestie) => ({
        label: suggestie.omschrijving,
        detail: suggestie.stukprijs_tekst,
        kies: () => {
          omschrijving.value = suggestie.omschrijving;
          stukprijs.value = suggestie.stukprijs;
          gewijzigd = true;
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
    gewijzigd = true;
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
        klantKeuze,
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
    el("div", { class: "onder" }, toevoegen, el("p", { class: "totaal" }, "Totaal ", totaal)),
  );
  formulier.addEventListener("input", (gebeurtenis) => {
    gewijzigd = true;
    status.textContent = "";
    if (regels.contains(gebeurtenis.target as Node)) {
      herbereken();
    }
  });

  /** Saves the concept; shows problems and returns false when that fails. */
  const opslaan = async (): Promise<boolean> => {
    wisVeldfouten(formulier);
    try {
      if (id === null) {
        id = await api.conceptMaken(verzamel());
        titel.textContent = "Factuur (concept)";
        verwijderen.hidden = false;
      } else {
        await api.conceptWijzigen(id, verzamel());
      }
      gewijzigd = false;
      return true;
    } catch (fout) {
      if (!toonVeldfouten(formulier, fout)) {
        await toonFout("Factuur niet opgeslagen", fout);
      }
      return false;
    }
  };

  const maakDefinitief = async (): Promise<void> => {
    if (!(await opslaan()) || id === null) {
      return;
    }
    const factuurId = id;
    // Missing details are reported before anything is asked.
    let meldingen: Melding[];
    try {
      meldingen = await api.definitiefControleren(factuurId);
    } catch (fout) {
      await toonFout("Nog niet definitief", fout);
      return;
    }
    const zeker = await bevestig(
      meldingen.length === 0 ? "Factuur definitief maken?" : "Let op",
      [
        ...meldingen.map((melding) => melding.tekst),
        "De factuur krijgt een factuurnummer. Daarna kun je hem niet meer wijzigen of verwijderen.",
      ],
      meldingen.length === 0 ? "Definitief maken" : "Toch definitief maken",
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
      await toonFout("Nog niet definitief", fout);
      return;
    }
    nav.factuur(factuurId);
  };

  const verwijderen = knop("Concept verwijderen", "gevaar apart", async () => {
    if (id === null) {
      return;
    }
    const zeker = await bevestig(
      "Concept verwijderen?",
      ["Dit concept wordt verwijderd. Dit kun je niet ongedaan maken."],
      "Verwijderen",
    );
    if (zeker) {
      await api.conceptVerwijderen(id);
      gewijzigd = false;
      nav.facturen();
    }
  });
  verwijderen.hidden = id === null;

  inhoud.replaceChildren(
    terugKnop(nav),
    el("header", { class: "kop" }, titel),
    formulier,
    el(
      "div",
      { class: "knoppen acties" },
      verwijderen,
      knop("Pdf opslaan…", "", async () => {
        if ((await opslaan()) && id !== null) {
          await pdfOpslaan(id, status);
        }
      }),
      knop("Concept opslaan", "", async () => {
        if (await opslaan()) {
          status.textContent = "Concept opgeslagen.";
        }
      }),
      knop("Definitief maken", "primair", maakDefinitief),
    ),
    status,
  );
  await bereken();
  if (factuur === null) {
    klantInvoer.focus();
  }
}

/** Saves invoice `id` as a pdf through the save dialog and reports it in `status`. */
async function pdfOpslaan(id: number, status: HTMLElement): Promise<void> {
  try {
    const pad = await api.pdfOpslaan(id);
    if (pad !== null) {
      status.textContent = `Pdf opgeslagen: ${pad}`;
    }
  } catch (fout) {
    await toonFout("Pdf niet opgeslagen", fout);
  }
}

function legeRegel(): RegelInvoer {
  return { omschrijving: "", aantal: "", stukprijs: "" };
}

function toonDefinitief(inhoud: HTMLElement, nav: Navigatie, factuur: FactuurWeergave): void {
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

  const status = el("p", { class: "status", role: "status" });
  // Payment action last: it is the primary one while the invoice is unpaid.
  const acties = el("div", { class: "knoppen acties" });
  if (factuur.betaald_op === null) {
    acties.append(
      knop("Markeren als betaald…", "primair", async () => {
        const opgeslagen = await formulierDialoog(
          `Factuur ${nummer} betaald`,
          [veld("betaald_op", "Betaaldatum", await api.vandaag())],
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
          [`De betaaldatum ${factuur.betaald_op ?? ""} wordt verwijderd.`],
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
    knop("Crediteren", "", async () => {
      const zeker = await bevestig(
        "Factuur crediteren?",
        [
          `Er komt een creditfactuur voor ${nummer} met dezelfde regels en negatieve aantallen. Die is eerst een concept, zodat je hem kunt nakijken.`,
        ],
        "Creditfactuur maken",
      );
      if (zeker) {
        nav.factuur(await api.crediteren(factuur.id));
      }
    }),
    knop("Pdf opslaan…", "", () => pdfOpslaan(factuur.id, status)),
  );

  inhoud.replaceChildren(
    terugKnop(nav),
    el(
      "header",
      { class: "kop" },
      el("h1", {}, factuur.credit_van === null ? `Factuur ${nummer}` : `Creditfactuur ${nummer}`),
    ),
    el(
      "p",
      { class: factuur.betaald_op === null ? "status-regel" : "status-regel betaald" },
      factuur.betaald_op === null
        ? `Openstaand, vervalt op ${factuur.vervaldatum}`
        : `Betaald op ${factuur.betaald_op}`,
    ),
    el(
      "div",
      { class: "naast" },
      el("div", {}, el("h2", {}, "Klant"), adresBlok(factuur.klant)),
      el(
        "dl",
        { class: "datums" },
        ...(factuur.credit_van === null
          ? []
          : [el("dt", {}, "Crediteert"), el("dd", {}, factuur.credit_van)]),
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
