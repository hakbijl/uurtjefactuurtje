// Text input with a suggestion list (ARIA combobox pattern): arrow keys move,
// Enter chooses, Esc closes. Options come from Rust via `bron`.

import { el, nieuwId } from "./dom";

export interface Optie {
  label: string;
  detail: string;
  kies: () => void;
}

/**
 * Wraps `invoer` with a suggestion list. The list opens while typing, with the
 * arrow-down key, and on focus when the input is empty.
 */
export function combobox(
  invoer: HTMLInputElement,
  bron: (tekst: string) => Promise<Optie[]>,
): HTMLDivElement {
  const lijst = el("ul", { role: "listbox", id: nieuwId("keuzelijst"), class: "keuzelijst" });
  lijst.hidden = true;
  invoer.setAttribute("role", "combobox");
  invoer.setAttribute("aria-autocomplete", "list");
  invoer.setAttribute("aria-expanded", "false");
  invoer.setAttribute("aria-controls", lijst.id);
  const omhulsel = el("div", { class: "combobox" }, invoer, lijst);

  let opties: Optie[] = [];
  let actief = -1;
  // Responses to older requests are ignored.
  let verzoek = 0;

  const sluit = (): void => {
    verzoek += 1;
    lijst.hidden = true;
    invoer.setAttribute("aria-expanded", "false");
    invoer.removeAttribute("aria-activedescendant");
    actief = -1;
  };

  const zetActief = (index: number): void => {
    actief = index;
    Array.from(lijst.children).forEach((optie, i) => {
      optie.setAttribute("aria-selected", String(i === index));
    });
    const gekozen = lijst.children[index];
    if (gekozen) {
      invoer.setAttribute("aria-activedescendant", gekozen.id);
      gekozen.scrollIntoView({ block: "nearest" });
    } else {
      invoer.removeAttribute("aria-activedescendant");
    }
  };

  const kies = (index: number): void => {
    const optie = opties[index];
    sluit();
    optie?.kies();
  };

  const toon = (nieuw: Optie[]): void => {
    opties = nieuw;
    lijst.replaceChildren(
      ...nieuw.map((optie, index) => {
        const item = el(
          "li",
          { role: "option", id: `${lijst.id}-${index}`, "aria-selected": "false" },
          el("span", {}, optie.label),
        );
        if (optie.detail !== "") {
          item.append(el("span", { class: "detail" }, optie.detail));
        }
        // mousedown instead of click, so the input keeps focus.
        item.addEventListener("mousedown", (gebeurtenis) => {
          gebeurtenis.preventDefault();
          kies(index);
        });
        return item;
      }),
    );
    if (nieuw.length === 0) {
      sluit();
      return;
    }
    lijst.hidden = false;
    invoer.setAttribute("aria-expanded", "true");
    zetActief(-1);
  };

  const zoek = async (): Promise<void> => {
    verzoek += 1;
    const nummer = verzoek;
    const nieuw = await bron(invoer.value);
    if (nummer === verzoek && document.activeElement === invoer) {
      toon(nieuw);
    }
  };

  invoer.addEventListener("input", () => void zoek());
  invoer.addEventListener("focus", () => {
    if (invoer.value.trim() === "") {
      void zoek();
    }
  });
  invoer.addEventListener("blur", sluit);
  invoer.addEventListener("keydown", (gebeurtenis) => {
    if (lijst.hidden) {
      if (gebeurtenis.key === "ArrowDown") {
        gebeurtenis.preventDefault();
        void zoek();
      }
      return;
    }
    switch (gebeurtenis.key) {
      case "ArrowDown":
        gebeurtenis.preventDefault();
        zetActief((actief + 1) % opties.length);
        break;
      case "ArrowUp":
        gebeurtenis.preventDefault();
        zetActief(actief <= 0 ? opties.length - 1 : actief - 1);
        break;
      case "Enter":
        if (actief >= 0) {
          gebeurtenis.preventDefault();
          gebeurtenis.stopPropagation();
          kies(actief);
        } else {
          sluit();
        }
        break;
      case "Escape":
        gebeurtenis.preventDefault();
        gebeurtenis.stopPropagation();
        sluit();
        break;
      case "Tab":
        sluit();
        break;
    }
  });
  return omhulsel;
}
