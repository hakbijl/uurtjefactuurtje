// Instellingen: own details, invoice settings, data file. Each field saves itself
// when it changes.

import type {
  Afgewezen,
  InstellingenInvoer,
  InstellingVeld,
  JaarVoorbeeld,
  Voorbeeld,
} from "../api";
import { api, isFoutData } from "../api";
import { bevestig, meld, toonFout } from "../dialoog";
import { el, knop } from "../dom";
import { metToelichting, tekstvak, veld, zetVeldfout } from "../formulier";
import type { Navigatie } from "../navigatie";
import { paginaLink } from "../pagina";

export async function toonInstellingen(inhoud: HTMLElement, nav: Navigatie): Promise<void> {
  const [invoer, pad, versie] = await Promise.all([
    api.instellingenLezen(),
    api.databasePad(),
    api.appVersie(),
  ]);
  const hint = el("p", { class: "toelichting bewaard", role: "status" });
  const { formulier, bewaren } = gegevensFormulier(invoer, hint);
  nav.bewaakVerlaten(async () => {
    await bewaren();
    return true;
  });
  inhoud.replaceChildren(
    el(
      "header",
      { class: "kop" },
      el("h1", {}, "Instellingen"),
      hint,
    ),
    formulier,
    el(
      "section",
      { class: "blok" },
      el("h2", {}, "Gegevens"),
      el("p", {}, "Al je gegevens staan in dit bestand:"),
      el("p", {}, el("code", {}, pad)),
    ),
    moneybirdBlok(),
    overBlok(versie),
  );
}

/** Takes over clients, sent invoices and costs from yearly Moneybird exports. */
function moneybirdBlok(): HTMLElement {
  const status = el("p", { class: "status", role: "status" });
  return el(
    "section",
    { class: "blok" },
    el("h2", {}, "Overnemen uit Moneybird"),
    el(
      "p",
      {},
      "Kom je van Moneybird? Exporteer daar je administratie, één zipbestand per jaar. Kies die bestanden hier. Meerdere jaren tegelijk mag.",
    ),
    el(
      "p",
      { class: "toelichting" },
      "Je klanten, verstuurde facturen en kosten vanaf 2020 komen dan hier te staan. Vul eerst hierboven je eigen gegevens in, want die komen op de pdf van elke overgenomen factuur. Een jaar waarvan hier al facturen of kosten staan, kun je niet overnemen.",
    ),
    el(
      "p",
      {},
      knop("Moneybird-export kiezen…", "", async () => {
        status.textContent = "";
        try {
          const voorbeeld = await api.moneybirdKiezen();
          if (voorbeeld === null) {
            return;
          }
          if (voorbeeld.jaren.length === 0) {
            await meld("Niets over te nemen uit Moneybird", [
              "Je kunt geen van de gekozen jaren overnemen.",
              ...voorbeeld.afgewezen.map(afwijzingTekst),
            ]);
            return;
          }
          const zeker = await bevestig(
            "Overnemen uit Moneybird?",
            voorbeeldTeksten(voorbeeld),
            "Overnemen",
          );
          if (!zeker) {
            return;
          }
          const uitkomst = await api.moneybirdOvernemen();
          status.textContent = `Overgenomen: ${aantal(uitkomst.klanten, "klant", "klanten")}, ${aantal(uitkomst.facturen, "factuur", "facturen")}, ${aantal(uitkomst.kosten, "kostenpost", "kostenposten")}.`;
        } catch (fout) {
          await toonFout("Niets overgenomen uit Moneybird", fout);
        }
      }),
    ),
    status,
  );
}

function voorbeeldTeksten(voorbeeld: Voorbeeld): string[] {
  const niet =
    voorbeeld.afgewezen.length === 0
      ? []
      : ["Dit kun je niet overnemen:", ...voorbeeld.afgewezen.map(afwijzingTekst)];
  return [
    "Dit kun je overnemen:",
    ...voorbeeld.jaren.map(jaarTekst),
    `${aantal(voorbeeld.nieuwe_klanten, "nieuwe klant", "nieuwe klanten")}.`,
    ...niet,
    "Het programma maakt eerst een kopie van je gegevens.",
  ];
}

/** Most reasons shown per file; the rest is counted. */
const MAX_REDENEN = 3;

function afwijzingTekst(afgewezen: Afgewezen): string {
  const getoond = afgewezen.redenen.slice(0, MAX_REDENEN).join(" ");
  const rest = afgewezen.redenen.length - MAX_REDENEN;
  const meer = rest > 0 ? ` En nog ${aantal(rest, "probleem", "problemen")}.` : "";
  return `${afgewezen.jaar ?? afgewezen.bestand}: ${getoond}${meer}`;
}

function jaarTekst(jaar: JaarVoorbeeld): string {
  const facturen =
    jaar.facturen === 0
      ? "geen facturen"
      : `${aantal(jaar.facturen, "factuur", "facturen")}, samen ${jaar.omzet}`;
  const kosten =
    jaar.kosten === 0
      ? "geen kosten"
      : `${aantal(jaar.kosten, "kostenpost", "kostenposten")}, samen ${jaar.kostenbedrag}`;
  return `${jaar.jaar}: ${facturen}; ${kosten}.`;
}

function aantal(n: number, enkel: string, meer: string): string {
  return `${n} ${n === 1 ? enkel : meer}`;
}

/** Version, licences and a link to the source code. */
function overBlok(versie: string): HTMLElement {
  return el(
    "section",
    { class: "blok over" },
    el("h2", {}, "Over Uurtje Factuurtje"),
    el("p", {}, `Versie ${versie}`),
    el("p", {}, "Vrije software, MIT-licentie. Lettertypen Inter en Geist, SIL Open Font License."),
    el(
      "p",
      {},
      paginaLink("Broncode op GitHub", "broncode"),
    ),
  );
}

/**
 * The settings form; `bewaren` resolves once every change so far is saved. `hint`
 * says when a change was saved.
 */
function gegevensFormulier(
  invoer: InstellingenInvoer,
  hint: HTMLElement,
): {
  formulier: HTMLFormElement;
  bewaren: () => Promise<void>;
} {
  const formulier = el(
    "form",
    { class: "blok" },
    el(
      "fieldset",
      {},
      el("legend", {}, "Eigen gegevens"),
      veld("bedrijfsnaam", "Bedrijfsnaam", invoer.bedrijfsnaam),
      veld("naam", "Je naam", invoer.naam),
      veld("adres", "Adres", invoer.adres),
      el(
        "div",
        { class: "naast" },
        veld("postcode", "Postcode", invoer.postcode),
        veld("plaats", "Plaats", invoer.plaats),
      ),
      veld("kvk", "KVK-nummer", invoer.kvk),
      el(
        "div",
        { class: "naast" },
        veld("iban", "IBAN", invoer.iban),
        veld("tenaamstelling", "Naam bij je rekening", invoer.tenaamstelling),
      ),
      el(
        "div",
        { class: "naast" },
        veld("email", "E-mail", invoer.email),
        veld("telefoon", "Telefoon", invoer.telefoon),
      ),
    ),
    el(
      "fieldset",
      {},
      el("legend", {}, "Factuur"),
      el(
        "div",
        { class: "naast" },
        veld("betaaltermijn_dagen", "Betaaltermijn in dagen", invoer.betaaltermijn_dagen),
        veld("kor_grens", "Omzetgrens kleineondernemersregeling (KOR)", invoer.kor_grens),
      ),
      metToelichting(
        tekstvak("vrijstellingstekst", "Vrijstellingstekst", invoer.vrijstellingstekst),
        "Staat op elke factuur, omdat je geen btw rekent.",
      ),
      tekstvak("voettekst", "Voettekst", invoer.voettekst),
    ),
  );
  formulier.addEventListener("submit", (gebeurtenis) => gebeurtenis.preventDefault());

  // Saves run one after the other, in the order the fields changed.
  let rij: Promise<void> = Promise.resolve();
  formulier.addEventListener("change", (gebeurtenis) => {
    const invoerveld = gebeurtenis.target;
    if (!(invoerveld instanceof HTMLInputElement || invoerveld instanceof HTMLTextAreaElement)) {
      return;
    }
    const naam = invoerveld.name as InstellingVeld;
    const tekst = invoerveld.value;
    rij = rij.then(async () => {
      try {
        const bewaard = await api.instellingBewaren(naam, tekst);
        // Show the stored form, unless the field was edited again meanwhile.
        if (invoerveld.value === tekst) {
          invoerveld.value = bewaard;
        }
        zetVeldfout(invoerveld, null);
        hint.textContent = "Bijgewerkt";
      } catch (fout) {
        hint.textContent = "";
        if (isFoutData(fout) && fout.soort === "validatie") {
          zetVeldfout(invoerveld, fout.velden[0]?.melding ?? fout.melding);
        } else {
          await toonFout("Instelling niet bewaard", fout);
        }
      }
    });
  });
  const bewaren = (): Promise<void> => {
    // A field that still has focus has not sent its change event yet.
    if (document.activeElement instanceof HTMLElement && formulier.contains(document.activeElement)) {
      document.activeElement.blur();
    }
    return rij;
  };
  return { formulier, bewaren };
}
