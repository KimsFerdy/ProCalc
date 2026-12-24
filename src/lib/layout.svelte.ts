// Panel sizes the user has dragged, kept between runs. Each workspace reads its own size from
// here; the Paper's graph split is older and lives in the Paper's own store.

const STORE_KEY = "procalc.layout";

export const LAYOUT_DEFAULTS = {
  /** Geometry: width of the Inspector, in px. */
  geoInspector: 340,
  /** Unit circle: width of the side panel (values and table), in px. */
  ucSide: 360,
  /** Width of the History drawer, in px. */
  history: 440,
  /** Physics: width of the Library, in px. */
  phyLibrary: 280,
  /** Physics: width of the Inspector, in px. */
  phyInspector: 320,
  /** Physics: share of the centre column the World takes (the Paper has the rest), in percent. */
  phyWorld: 62,
};

type Layout = typeof LAYOUT_DEFAULTS;

function load(): Layout {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE_KEY) ?? "null");
    if (saved && typeof saved === "object") {
      const out = { ...LAYOUT_DEFAULTS };
      for (const k of Object.keys(out) as (keyof Layout)[]) {
        if (typeof saved[k] === "number" && Number.isFinite(saved[k])) out[k] = saved[k];
      }
      return out;
    }
  } catch {
    // No storage (private window, blocked site data): use the defaults.
  }
  return { ...LAYOUT_DEFAULTS };
}

export const layout = $state<Layout>(load());

export function saveLayout() {
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(layout));
  } catch {
    // Not saved; the sizes still hold for this run.
  }
}

/** Keeps a size between a floor and a ceiling (the ceiling wins if the window is tiny). */
export function clampSize(v: number, min: number, max: number) {
  return Math.round(Math.max(Math.min(min, max), Math.min(max, v)));
}
