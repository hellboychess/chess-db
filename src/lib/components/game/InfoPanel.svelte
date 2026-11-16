<script lang="ts">
  // Panneau Informations : en-tête complet de la partie affichée, tags
  // supplémentaires du PGN compris (Annotator, TimeControl, FideId…).
  import type { Game } from "$lib/chess/types";

  let { game }: { game: Game | null } = $props();

  const known = (s: string) => (s && s !== "?" && !/^\?{4}/.test(s) ? s : "");
  const date = (d: string) => known(d.replace(/\.\?\?/g, ""));
  const elo = (n: number) => (n > 0 ? ` (${n})` : "");
  const result = (r: string) => (r === "*" ? "" : r.replace("1/2-1/2", "½-½"));

  /** Noms français des tags les plus courants ; les autres gardent leur nom PGN. */
  const tagNames: Record<string, string> = {
    Annotator: "Commentateur",
    TimeControl: "Cadence",
    WhiteFideId: "FIDE Blancs",
    BlackFideId: "FIDE Noirs",
    WhiteTitle: "Titre Blancs",
    BlackTitle: "Titre Noirs",
    WhiteTeam: "Équipe Blancs",
    BlackTeam: "Équipe Noirs",
    EventDate: "Début du tournoi",
    Opening: "Ouverture",
    Variation: "Variante",
    Termination: "Fin",
    Mode: "Mode",
    Board: "Échiquier",
    Source: "Source",
  };

  const rows = $derived.by((): [string, string][] => {
    if (!game) return [];
    const h = game.header;
    const base: [string, string][] = [
      ["Blancs", known(h.white) && known(h.white) + elo(h.whiteElo)],
      ["Noirs", known(h.black) && known(h.black) + elo(h.blackElo)],
      ["Résultat", result(h.result)],
      ["Tournoi", known(h.event)],
      ["Lieu", known(h.site)],
      ["Date", date(h.date)],
      ["Ronde", known(h.round)],
      ["ECO", h.eco],
      ["Coups", h.plycount ? String(Math.ceil(h.plycount / 2)) : ""],
    ];
    const extra = game.tags.map(([k, v]): [string, string] => [tagNames[k] ?? k, v]);
    return [...base, ...extra].filter(([, v]) => v);
  });
</script>

<section class="info" aria-label="Informations sur la partie">
  <h2 class="title">Informations</h2>
  {#if game}
    <dl>
      {#each rows as [k, v], i (i)}
        <dt>{k}</dt>
        <dd title={v}>{v}</dd>
      {/each}
    </dl>
    {#if game.fen}
      <p class="fen"><span class="muted">Position de départ</span> <code>{game.fen}</code></p>
    {/if}
  {:else}
    <p class="muted empty">Aucune partie affichée.</p>
  {/if}
</section>

<style>
  .info {
    height: 100%;
    overflow-y: auto;
    background: var(--bg-surface);
    font-size: var(--text-xs);
  }
  .title {
    position: sticky;
    top: 0;
    padding: var(--space-1-5) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-0-5) var(--space-3);
    margin: 0;
    padding: var(--space-2) var(--space-3);
  }
  dt {
    color: var(--text-muted);
    white-space: nowrap;
  }
  dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fen {
    padding: 0 var(--space-3) var(--space-2);
    overflow-wrap: anywhere;
  }
  .empty {
    padding: var(--space-3);
  }
</style>
