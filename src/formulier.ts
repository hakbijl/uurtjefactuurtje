// Form fields and display of validation errors from Rust next to their fields.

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
  let allesGetoond = true;
  let eerste: Invoerveld | null = null;
  for (const { veld: naam, melding } of fout.velden) {
    const invoer = container.querySelector(`[name="${CSS.escape(naam)}"]`);
    const ruimte = invoer ? document.getElementById(`${invoer.id}-fout`) : null;
    if (
      !(invoer instanceof HTMLInputElement || invoer instanceof HTMLTextAreaElement) ||
      ruimte === null
    ) {
      allesGetoond = false;
      continue;
    }
    invoer.setAttribute("aria-invalid", "true");
    ruimte.textContent = melding;
    ruimte.hidden = false;
    eerste ??= invoer;
  }
  eerste?.focus();
  return allesGetoond;
}
