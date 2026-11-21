// Zones de la fenêtre Partie (notation, arbre d'ouvertures, référence, moteur) : où elles
// sont placées, groupées en onglets, leur taille, et celles qui sont fermées.
// Trois emplacements : à gauche et à droite de l'échiquier (groupes empilés de haut
// en bas ; avec les deux, l'échiquier est au milieu) et en bas de la fenêtre
// (groupes côte à côte). La disposition est mémorisée
// localement et partagée par toutes les fenêtres Partie.

import type { PlainKey } from "$lib/i18n/index.svelte";

export type ZoneId = "notation" | "tree" | "reference" | "engine";
export type Dock = "left" | "right" | "bottom";
export const docks: Dock[] = ["left", "right", "bottom"];
/** Emplacements où les groupes sont empilés de haut en bas. */
export const isColumn = (d: Dock) => d !== "bottom";

/** Titres des zones : clés de traduction, à traduire au moment d'afficher (`t(zoneTitles[id])`). */
export const zoneTitles: Record<ZoneId, PlainKey> = {
  notation: "engine.zone.notation",
  tree: "engine.zone.tree",
  reference: "engine.zone.reference",
  engine: "engine.zone.engine",
};
export const zoneIds = Object.keys(zoneTitles) as ZoneId[];

/** Un groupe de zones montrées en onglets ; `size` : hauteur (à droite) ou largeur (en bas), en px. */
export type ZoneGroup = { zones: ZoneId[]; active: ZoneId; size: number };

export type ZoneLayout = {
  left: ZoneGroup[];
  right: ZoneGroup[];
  bottom: ZoneGroup[];
  /** Hauteur de l'emplacement du bas, en px. */
  bottomHeight: number;
  /** Dernier emplacement de chaque zone, pour la rouvrir au même endroit. */
  last: Record<ZoneId, Dock>;
};

/** Où déposer une zone qu'on fait glisser : en onglet d'un groupe, ou en nouveau groupe. */
export type DropTarget = { kind: "join"; zone: ZoneId } | { kind: "place"; dock: Dock; index: number };

/** Zone en cours de glissement (par son onglet), position du pointeur et cible visée. */
export type ZoneDrag = { id: ZoneId; x: number; y: number; target: DropTarget | null };

export const MIN_GROUP = 90;
// Clé changée à l'étape 24 (disposition façon lichess) : l'ancienne disposition n'est pas reprise.
const KEY = "chess-db.layout.game-zones.v2";

export const defaultZones = (): ZoneLayout => ({
  // Comme lichess : la référence (liste des parties) à gauche, l'échiquier au
  // milieu, puis à droite le moteur (interrupteur coupé au départ), les coups
  // dessous et l'arbre d'ouvertures.
  left: [{ zones: ["reference"], active: "reference", size: 300 }],
  right: [
    { zones: ["engine"], active: "engine", size: 150 },
    { zones: ["notation"], active: "notation", size: 380 },
    { zones: ["tree"], active: "tree", size: 300 },
  ],
  bottom: [],
  bottomHeight: 260,
  last: { notation: "right", tree: "right", reference: "left", engine: "right" },
});

/** Disposition lue, contrôlée : chaque zone au plus une fois, groupes non vides. */
function parse(raw: unknown): ZoneLayout {
  const d = defaultZones();
  if (!raw || typeof raw !== "object") return d;
  const r = raw as Record<string, unknown>;
  const seen = new Set<ZoneId>();
  const groups = (v: unknown): ZoneGroup[] =>
    (Array.isArray(v) ? v : []).flatMap((g): ZoneGroup[] => {
      if (!g || typeof g !== "object") return [];
      const zones = (Array.isArray(g.zones) ? g.zones : []).filter(
        (z: unknown): z is ZoneId => zoneIds.includes(z as ZoneId) && !seen.has(z as ZoneId) && !!seen.add(z as ZoneId),
      );
      if (!zones.length) return [];
      const size = typeof g.size === "number" && Number.isFinite(g.size) ? Math.max(MIN_GROUP, g.size) : 300;
      return [{ zones, active: zones.includes(g.active) ? g.active : zones[0], size }];
    });
  const last = { ...d.last };
  if (r.last && typeof r.last === "object") {
    for (const z of zoneIds) {
      const v = (r.last as Record<string, unknown>)[z];
      if (docks.includes(v as Dock)) last[z] = v as Dock;
    }
  }
  const h = r.bottomHeight;
  return {
    left: groups(r.left),
    right: groups(r.right),
    bottom: groups(r.bottom),
    bottomHeight: typeof h === "number" && Number.isFinite(h) && h > 0 ? h : d.bottomHeight,
    last,
  };
}

function load(): ZoneLayout {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? parse(JSON.parse(raw)) : defaultZones();
  } catch {
    return defaultZones();
  }
}

export class Zones {
  layout = $state<ZoneLayout>(typeof window === "undefined" ? defaultZones() : load());
  drag = $state<ZoneDrag | null>(null);

  constructor() {
    $effect.root(() => {
      $effect(() => {
        const json = JSON.stringify(this.layout);
        try {
          localStorage.setItem(KEY, json);
        } catch {
          /* stockage indisponible */
        }
      });
    });
    if (typeof window !== "undefined") {
      // Une autre fenêtre Partie a changé la disposition : celle-ci la reprend.
      window.addEventListener("storage", (e) => {
        if (e.key === KEY && e.newValue) {
          try {
            this.layout = parse(JSON.parse(e.newValue));
          } catch {
            /* illisible : on garde la disposition actuelle */
          }
        }
      });
    }
  }

  /** Emplacement et groupe d'une zone affichée, sinon `null`. */
  find(id: ZoneId): { dock: Dock; index: number } | null {
    for (const dock of docks) {
      const index = this.layout[dock].findIndex((g) => g.zones.includes(id));
      if (index >= 0) return { dock, index };
    }
    return null;
  }

  visible = (id: ZoneId) => this.find(id) !== null;

  /** La zone est affichée et c'est l'onglet ouvert de son groupe. */
  shown = (id: ZoneId) => {
    const at = this.find(id);
    return !!at && this.layout[at.dock][at.index].active === id;
  };

  /** Retire la zone de son groupe (le groupe disparaît s'il devient vide). */
  private detach(id: ZoneId) {
    const at = this.find(id);
    if (!at) return;
    const groups = this.layout[at.dock];
    const g = groups[at.index];
    const zones = g.zones.filter((z) => z !== id);
    if (zones.length) groups[at.index] = { ...g, zones, active: g.active === id ? zones[0] : g.active };
    else groups.splice(at.index, 1);
  }

  activate = (id: ZoneId) => {
    const at = this.find(id);
    if (at) this.layout[at.dock][at.index].active = id;
  };

  close = (id: ZoneId) => {
    const at = this.find(id);
    if (at) this.layout.last[id] = at.dock;
    this.detach(id);
  };

  /**
   * Rouvre la zone à son dernier emplacement (nouveau groupe), ou ouvre son onglet.
   * Le moteur se rouvre au-dessus des autres zones de droite, comme sur lichess.
   */
  open = (id: ZoneId) => {
    if (this.visible(id)) return this.activate(id);
    const dock = this.layout.last[id];
    this.place(id, dock, id === "engine" && dock === "right" ? 0 : undefined);
  };

  toggle = (id: ZoneId) => (this.visible(id) ? this.close(id) : this.open(id));

  /** Place la zone dans son propre groupe, à l'emplacement `dock`, à la position `at` (fin par défaut). */
  place(id: ZoneId, dock: Dock, at?: number) {
    const from = this.find(id);
    const size = from ? this.layout[from.dock][from.index].size : id === "engine" ? 150 : 300;
    let index = at ?? this.layout[dock].length;
    if (from && this.layout[from.dock][from.index].zones.length === 1) {
      // Seule dans son groupe : le groupe disparaît, les suivants remontent d'un rang.
      this.layout[from.dock].splice(from.index, 1);
      if (from.dock === dock && from.index < index) index--;
    } else {
      this.detach(id);
    }
    index = Math.max(0, Math.min(index, this.layout[dock].length));
    this.layout[dock].splice(index, 0, { zones: [id], active: id, size: Math.max(MIN_GROUP, size) });
    this.layout.last[id] = dock;
  }

  /** Ajoute la zone en onglet au groupe qui contient `target`. */
  join(id: ZoneId, target: ZoneId) {
    if (id === target) return;
    this.detach(id);
    const at = this.find(target);
    if (!at) return this.open(id);
    const g = this.layout[at.dock][at.index];
    this.layout[at.dock][at.index] = { ...g, zones: [...g.zones, id], active: id };
    this.layout.last[id] = at.dock;
  }

  /** Dépose la zone glissée sur la cible visée (sans cible : rien ne change). */
  drop() {
    const d = this.drag;
    this.drag = null;
    if (!d?.target) return;
    if (d.target.kind === "join") this.join(d.id, d.target.zone);
    else this.place(d.id, d.target.dock, d.target.index);
  }

  reset = () => {
    this.layout = defaultZones();
  };
}
