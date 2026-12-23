// DOM helpers. User text is only ever inserted as text nodes, never as HTML.

export type Kind = Node | string;

/** Creates an element with attributes; string children become text nodes. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attributen: Record<string, string>,
  ...kinderen: Kind[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [naam, waarde] of Object.entries(attributen)) {
    element.setAttribute(naam, waarde);
  }
  element.append(...kinderen);
  return element;
}

/** Returns the element with this id, or throws if the page lacks it. */
export function vind<T extends HTMLElement>(id: string, soort: new () => T): T {
  const element = document.getElementById(id);
  if (!(element instanceof soort)) {
    throw new Error(`Element #${id} ontbreekt of heeft een onverwacht type`);
  }
  return element;
}
