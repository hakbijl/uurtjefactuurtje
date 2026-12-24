// Form fields and display of validation errors from Rust next to their fields.

import type { Veldfout } from "./api";
import { isFoutData } from "./api";
import { el, nieuwId } from "./dom";

type Invoerveld = HTMLInputElement | HTMLTextAreaElement;

/** Text input with label and room for an error message. Its `name` is the Rust field name. */
export function veld(naam: string, label: string, waarde: string): HTMLDivElement {
  const invoer = el("input", { name: naam, type: "text", autocomplete: "off" });
  invoer.value = waarde;
  return veldMet(label, invoer);
}

/** Multi-line variant of `veld`. */
export function tekstvak(naam: string, label: string, waarde: string): HTMLDivElement {
  const invoer = el("textarea", { name: naam, rows: "2" });
  invoer.value = waarde;
  return veldMet(label, invoer);
}

function veldMet(label: string, invoer: Invoerveld): HTMLDivElement {
  invoer.id = nieuwId(invoer.name);
  return el(
    "div",
    { class: "veld" },
    el("label", { for: invoer.id }, label),
    invoer,
    foutRuimte(invoer),
  );
}

/**
 * Adds a short explanation under the input of `veldDiv` (made with `veld` or
 * `tekstvak`), read out with the field. Returns `veldDiv`.
 */
export function metToelichting(veldDiv: HTMLDivElement, tekst: string): HTMLDivElement {
  const invoer = veldDiv.querySelector("input, textarea");
  if (invoer === null) {
    throw new Error("Veld zonder invoer");
  }
  const toelichting = el("p", { class: "toelichting", id: `${invoer.id}-uitleg` }, tekst);
  invoer.after(toelichting);
  const eerder = invoer.getAttribute("aria-describedby") ?? "";
  invoer.setAttribute("aria-describedby", `${toelichting.id} ${eerder}`.trim());
  return veldDiv;
}

/** Hidden paragraph that shows the error message of `invoer`. */
export function foutRuimte(invoer: Invoerveld): HTMLParagraphElement {
  if (!invoer.id) {
    invoer.id = nieuwId("invoer");
  }
  const ruimte = el("p", { class: "veldfout", id: `${invoer.id}-fout`, hidden: "" });
  invoer.setAttribute("aria-describedby", ruimte.id);
  return ruimte;
}

export function invoerveld(container: ParentNode, naam: string): Invoerveld {
  const gevonden = container.querySelector(`[name="${CSS.escape(naam)}"]`);
  if (!(gevonden instanceof HTMLInputElement || gevonden instanceof HTMLTextAreaElement)) {
    throw new Error(`Veld ${naam} ontbreekt`);
  }
  return gevonden;
}

export function waarde(container: ParentNode, naam: string): string {
  return invoerveld(container, naam).value;
}

export function wisVeldfouten(container: ParentNode): void {
  for (const invoer of container.querySelectorAll("[aria-invalid]")) {
    invoer.removeAttribute("aria-invalid");
  }
  for (const ruimte of container.querySelectorAll<HTMLElement>(".veldfout")) {
    ruimte.textContent = "";
    ruimte.hidden = true;
  }
}

/**
 * Shows the messages of a validation error next to their fields and focuses the
 * first one. Returns false when `fout` is not a validation error or names a field
 * outside `container`; the caller then shows the whole message.
 */
export function toonVeldfouten(container: ParentNode, fout: unknown): boolean {
  wisVeldfouten(container);
  if (!isFoutData(fout) || fout.soort !== "validatie") {
    return false;
  }
  const allesGetoond = markeerVeldfouten(container, fout.velden);
  container.querySelector<Invoerveld>("[aria-invalid]")?.focus();
  return allesGetoond;
}

/**
 * Replaces the shown field errors in `container` by `velden`, without moving focus.
 * Returns false when a field is not in `container`.
 */
export function markeerVeldfouten(container: ParentNode, velden: Veldfout[]): boolean {
  wisVeldfouten(container);
  let allesGetoond = true;
  for (const { veld: naam, melding } of velden) {
    const invoer = container.querySelector(`[name="${CSS.escape(naam)}"]`);
    if (
      !(invoer instanceof HTMLInputElement || invoer instanceof HTMLTextAreaElement) ||
      document.getElementById(`${invoer.id}-fout`) === null
    ) {
      allesGetoond = false;
      continue;
    }
    zetVeldfout(invoer, melding);
  }
  return allesGetoond;
}

/** Shows `melding` at `invoer` (made with `veld`, `tekstvak` or `foutRuimte`), or clears it when null. */
export function zetVeldfout(invoer: Invoerveld, melding: string | null): void {
  const ruimte = document.getElementById(`${invoer.id}-fout`);
  if (ruimte === null) {
    throw new Error(`Foutruimte voor ${invoer.name} ontbreekt`);
  }
  if (melding === null) {
    invoer.removeAttribute("aria-invalid");
  } else {
    invoer.setAttribute("aria-invalid", "true");
  }
  ruimte.textContent = melding ?? "";
  ruimte.hidden = melding === null;
}
