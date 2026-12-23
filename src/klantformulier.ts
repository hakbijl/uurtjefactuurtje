// Dialog to add or change a client, used by the Klanten screen and the invoice editor.

import type { KlantInvoer } from "./api";
import { foutMelding } from "./api";
import { formulierDialoog } from "./dialoog";
import { el } from "./dom";
import { toonVeldfouten, veld, waarde } from "./formulier";

/** Opens the client form; `opslaan` stores the input. Resolves with true when saved. */
export function klantDialoog(
  titel: string,
  begin: KlantInvoer,
  opslaan: (invoer: KlantInvoer) => Promise<void>,
): Promise<boolean> {
  const algemeneFout = el("p", { class: "fout", role: "alert" });
  algemeneFout.hidden = true;
  const velden = [
    veld("naam", "Naam", begin.naam),
    veld("tav", "T.a.v. (optioneel)", begin.tav),
    veld("adres", "Adres", begin.adres),
    el(
      "div",
      { class: "naast" },
      veld("postcode", "Postcode", begin.postcode),
      veld("plaats", "Plaats", begin.plaats),
    ),
    veld("email", "E-mail (optioneel)", begin.email),
    algemeneFout,
  ];
  return formulierDialoog(titel, velden, "Opslaan", async (formulier) => {
    algemeneFout.hidden = true;
    const invoer: KlantInvoer = {
      naam: waarde(formulier, "naam"),
      tav: waarde(formulier, "tav"),
      adres: waarde(formulier, "adres"),
      postcode: waarde(formulier, "postcode"),
      plaats: waarde(formulier, "plaats"),
      email: waarde(formulier, "email"),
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

export function legeKlant(naam: string): KlantInvoer {
  return { naam, tav: "", adres: "", postcode: "", plaats: "", email: "" };
}
