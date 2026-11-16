<script lang="ts">
  // Référence visuelle du design system (route de développement : /design).
  // Toutes les couleurs affichées sont lues depuis les variables CSS du thème actif.
  import { onMount, tick } from "svelte";
  import { applyTheme, storedTheme, type Theme } from "$lib/theme";
  import Button from "$lib/components/ui/Button.svelte";
  import Input from "$lib/components/ui/Input.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import ProgressBar from "$lib/components/ui/ProgressBar.svelte";

  const groups: { title: string; tokens: string[] }[] = [
    { title: "Surfaces", tokens: ["bg-app", "bg-surface", "bg-elevated", "bg-input", "bg-hover", "bg-active", "bg-selected"] },
    { title: "Bordures", tokens: ["border-subtle", "border", "border-strong"] },
    { title: "Texte", tokens: ["text-primary", "text-secondary", "text-muted", "text-disabled"] },
    { title: "Accent et états", tokens: ["accent", "accent-solid", "accent-solid-hover", "success", "warning", "danger", "danger-solid"] },
    { title: "Résultats", tokens: ["stat-white", "stat-draw", "stat-black"] },
    { title: "Annotations (NAG)", tokens: ["nag-brilliant", "nag-good", "nag-interesting", "nag-dubious", "nag-mistake", "nag-blunder"] },
    { title: "Échiquier", tokens: ["square-light", "square-dark", "coord-on-light", "coord-on-dark", "square-check"] },
  ];

  let theme = $state<Theme>("dark");
  let values = $state<Record<string, string>>({});
  let search = $state("");

  async function readTokens() {
    await tick();
    const cs = getComputedStyle(document.documentElement);
    const next: Record<string, string> = {};
    for (const g of groups) for (const t of g.tokens) next[t] = cs.getPropertyValue(`--${t}`).trim();
    values = next;
  }

  function setTheme(t: Theme) {
    theme = t;
    applyTheme(t);
    readTokens();
  }

  onMount(() => setTheme(storedTheme()));

  // Mini-échiquier : dernier coup e2-e4, roi blanc en échec en e1, destinations depuis g1.
  const files = ["a", "b", "c", "d", "e", "f", "g", "h"];
  const squares = Array.from({ length: 64 }, (_, i) => {
    const file = i % 8;
    const rank = 8 - Math.floor(i / 8);
    const name = `${files[file]}${rank}`;
    return { name, file, rank, light: (file + rank) % 2 === 1 };
  });
  const lastMove = new Set(["e2", "e4"]);
  const dests = new Set(["f3", "h3"]);

  const notation: { n?: number; san: string; nag?: string; nagClass?: string; current?: boolean }[] = [
    { n: 1, san: "e4" }, { san: "c5" },
    { n: 2, san: "♘f3" }, { san: "d6" },
    { n: 3, san: "d4" }, { san: "cxd4" },
    { n: 4, san: "♘xd4" }, { san: "♘f6" },
    { n: 5, san: "♘c3" }, { san: "a6", nag: "!?", nagClass: "nag-interesting" },
    { n: 6, san: "♗g5", nag: "!", nagClass: "nag-good" }, { san: "e6" },
    { n: 7, san: "f4", current: true }, { san: "♕b6", nag: "!!", nagClass: "nag-brilliant" },
    { n: 8, san: "♕d2" }, { san: "♕xb2", nag: "?!", nagClass: "nag-dubious" },
    { n: 9, san: "♖b1" }, { san: "♕a3" },
    { n: 10, san: "e5", nag: "?", nagClass: "nag-mistake" }, { san: "dxe5" },
    { n: 11, san: "fxe5" }, { san: "♘fd7", nag: "??", nagClass: "nag-blunder" },
  ];

  const rows = [
    { white: "Carlsen, Magnus", we: 2830, black: "Giri, Anish", be: 2749, res: "½-½", ev: "Tata Steel Masters", date: "2024.01.20", eco: "C65", ply: 41 },
    { white: "Firouzja, Alireza", we: 2759, black: "Nakamura, Hikaru", be: 2789, res: "1-0", ev: "Norway Chess", date: "2024.05.29", eco: "B90", ply: 87 },
    { white: "Gukesh, D", we: 2763, black: "Ding, Liren", be: 2728, res: "0-1", ev: "World Championship", date: "2024.11.25", eco: "C11", ply: 84 },
    { white: "Caruana, Fabiano", we: 2805, black: "Nepomniachtchi, Ian", be: 2758, res: "1-0", ev: "Candidates", date: "2024.04.10", eco: "C42", ply: 63 },
    { white: "So, Wesley", we: 2757, black: "Praggnanandhaa, R", be: 2747, res: "½-½", ev: "Sinquefield Cup", date: "2024.08.21", eco: "D37", ply: 58 },
  ];
  let selectedRow = $state(1);

  const stats = { white: 38, draw: 34, black: 28 };
</script>

<div class="page">
  <header class="top">
    <div>
      <h1>Design system</h1>
      <p class="muted">Tokens CSS de <code>src/app.css</code> — tout ce qui s'affiche ici les utilise.</p>
    </div>
    <div class="theme-switch" role="group" aria-label="Thème">
      <Button variant={theme === "dark" ? "primary" : "secondary"} aria-pressed={theme === "dark"} onclick={() => setTheme("dark")}>Sombre</Button>
      <Button variant={theme === "light" ? "primary" : "secondary"} aria-pressed={theme === "light"} onclick={() => setTheme("light")}>Clair</Button>
    </div>
  </header>

  <section>
    <h2>Couleurs</h2>
    {#each groups as g}
      <h3 class="group-title">{g.title}</h3>
      <div class="swatches">
        {#each g.tokens as t}
          <div class="swatch">
            <div class="chip" style:background="var(--{t})"></div>
            <div class="swatch-meta">
              <code>--{t}</code>
              <span class="muted tabular">{values[t] ?? ""}</span>
            </div>
          </div>
        {/each}
      </div>
    {/each}
  </section>

  <section>
    <h2>Typographie</h2>
    <div class="type-scale">
      <p style:font-size="var(--text-2xl)" style:font-weight="var(--weight-semibold)">2xl · 26 — Titre de page</p>
      <p style:font-size="var(--text-xl)" style:font-weight="var(--weight-semibold)">xl · 20 — Titre de section</p>
      <p style:font-size="var(--text-lg)" style:font-weight="var(--weight-semibold)">lg · 16 — Titre de panneau</p>
      <p style:font-size="var(--text-md)">md · 14 — Notation, champs de saisie</p>
      <p style:font-size="var(--text-sm)">sm · 13 — Corps de texte et tableaux (taille par défaut)</p>
      <p style:font-size="var(--text-xs)" class="muted">xs · 12 — Métadonnées, badges</p>
      <p style:font-size="var(--text-2xs)" class="muted">2xs · 11 — Légendes, coordonnées</p>
      <p class="tabular">Chiffres tabulaires : 2830 · 1734 · 2024.01.20 · 1 048 576</p>
      <p>Raccourcis : <kbd>←</kbd> <kbd>→</kbd> coup précédent / suivant, <kbd>Ctrl</kbd> + <kbd>F</kbd> rechercher</p>
    </div>
  </section>

  <section>
    <h2>Composants</h2>
    <div class="row">
      <Button variant="primary">Importer un PGN</Button>
      <Button>Secondaire</Button>
      <Button variant="ghost">Discret</Button>
      <Button variant="danger">Supprimer</Button>
      <Button disabled>Désactivé</Button>
      <Button variant="primary" compact>Compact</Button>
      <Button compact>Compact</Button>
    </div>
    <div class="row">
      <Input placeholder="Rechercher un joueur…" bind:value={search} aria-label="Rechercher un joueur" />
      <Input compact placeholder="ECO" aria-label="Code ECO" style="width: 70px" />
      <Input disabled value="Désactivé" aria-label="Champ désactivé" />
      {#if search}<span class="muted">Saisi : « {search} »</span>{/if}
    </div>
    <div class="row">
      <Badge>2 425 678 parties</Badge>
      <Badge tone="accent">B90</Badge>
      <Badge tone="success">Import terminé</Badge>
      <Badge tone="warning">33 anomalies</Badge>
      <Badge tone="danger">Erreur</Badge>
    </div>
    <div class="progress-demo">
      <div>
        <div class="progress-label"><span>Import de twic.pgn</span><span class="muted tabular">62 %</span></div>
        <ProgressBar value={0.62} label="Import de twic.pgn" />
      </div>
      <div>
        <div class="progress-label"><span>Ouverture de la base…</span></div>
        <ProgressBar value={null} label="Ouverture de la base" />
      </div>
    </div>
  </section>

  <section class="board-notation">
    <div>
      <h2>Échiquier</h2>
      <div class="board" aria-label="Aperçu des couleurs de l'échiquier">
        {#each squares as sq}
          <div
            class="sq"
            class:light={sq.light}
            class:dark={!sq.light}
            class:last={lastMove.has(sq.name)}
            class:check={sq.name === "e1"}
            class:selected={sq.name === "g1"}
          >
            {#if dests.has(sq.name)}<span class="dot"></span>{/if}
            {#if sq.file === 0}<span class="coord rank">{sq.rank}</span>{/if}
            {#if sq.rank === 1}<span class="coord file">{files[sq.file]}</span>{/if}
          </div>
        {/each}
        <svg class="arrows" viewBox="0 0 8 8" aria-hidden="true">
          <defs>
            {#each ["green", "red", "blue", "yellow"] as c}
              <marker id="head-{c}" viewBox="0 0 4 4" refX="2" refY="2" markerWidth="2.4" markerHeight="2.4" orient="auto">
                <path d="M0,0 L4,2 L0,4 z" fill="var(--arrow-{c})" />
              </marker>
            {/each}
          </defs>
          <line x1="6.5" y1="7.5" x2="5.66" y2="5.81" stroke="var(--arrow-green)" stroke-width="0.16" marker-end="url(#head-green)" />
          <line x1="6.5" y1="1.5" x2="6.5" y2="3.35" stroke="var(--arrow-red)" stroke-width="0.16" marker-end="url(#head-red)" />
          <line x1="1.5" y1="6.5" x2="1.5" y2="4.65" stroke="var(--arrow-blue)" stroke-width="0.16" marker-end="url(#head-blue)" />
          <line x1="2.5" y1="0.5" x2="4.2" y2="2.2" stroke="var(--arrow-yellow)" stroke-width="0.16" marker-end="url(#head-yellow)" />
        </svg>
      </div>
      <p class="muted caption">Dernier coup e2-e4, roi en échec en e1, pièce sélectionnée en g1, flèches. Les figurines Alpha arrivent à l'étape 6.</p>
    </div>

    <div class="notation-col">
      <h2>Notation</h2>
      <div class="notation">
        {#snippet move(m: (typeof notation)[number])}
          <span class="move" class:current={m.current}>{m.san}{#if m.nag}<span class="nag" style:color="var(--{m.nagClass})">{m.nag}</span>{/if}</span>
        {/snippet}
        {#each notation as m}
          {#if m.n}
            <!-- Le numéro reste sur la même ligne que le coup blanc. -->
            <span class="nowrap"><span class="move-no tabular">{m.n}.</span>{@render move(m)}</span>
          {:else}
            {@render move(m)}
          {/if}
        {/each}
      </div>

      <h3 class="group-title">Résultats (blanc / nul / noir)</h3>
      <div class="statbar" aria-label="38 % gains blancs, 34 % nulles, 28 % gains noirs">
        <span class="seg white" style:width="{stats.white}%">{stats.white} %</span>
        <span class="seg draw" style:width="{stats.draw}%">{stats.draw} %</span>
        <span class="seg black" style:width="{stats.black}%">{stats.black} %</span>
      </div>
    </div>
  </section>

  <section>
    <h2>Liste de parties</h2>
    <div class="table-wrap">
      <table class="games">
        <thead>
          <tr>
            <th>Blancs</th><th class="num">Elo</th><th>Noirs</th><th class="num">Elo</th>
            <th class="center">Rés.</th><th>Tournoi</th><th class="num">Date</th><th>ECO</th><th class="num">Coups</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r, i}
            <tr class:selected={i === selectedRow} onclick={() => (selectedRow = i)}>
              <td>{r.white}</td><td class="num muted">{r.we}</td>
              <td>{r.black}</td><td class="num muted">{r.be}</td>
              <td class="center res">{r.res}</td>
              <td class="ellipsis">{r.ev}</td>
              <td class="num muted">{r.date}</td>
              <td class="muted">{r.eco}</td>
              <td class="num muted">{Math.ceil(r.ply / 2)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
</div>

<style>
  .page {
    max-width: 1100px;
    margin: 0 auto;
    padding: var(--space-8) var(--space-6) var(--space-12);
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: var(--space-4);
    flex-wrap: wrap;
  }
  .top p {
    margin-top: var(--space-1);
  }
  .theme-switch {
    display: flex;
    gap: var(--space-1);
  }
  section > h2 {
    margin-bottom: var(--space-4);
  }
  .group-title {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .swatches {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: var(--space-2);
  }
  .swatch {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1-5);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
  }
  .chip {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: var(--radius-sm);
    box-shadow: inset 0 0 0 1px rgb(127 127 127 / 0.35);
  }
  .swatch-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: var(--text-xs);
    line-height: 1.35;
  }
  .swatch-meta code {
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .type-scale {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  .progress-demo {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: var(--space-6);
    max-width: 640px;
  }
  .progress-label {
    display: flex;
    justify-content: space-between;
    margin-bottom: var(--space-1-5);
    font-size: var(--text-xs);
  }

  .board-notation {
    display: grid;
    grid-template-columns: minmax(0, 360px) minmax(0, 1fr);
    gap: var(--space-8);
  }
  @media (max-width: 760px) {
    .board-notation {
      grid-template-columns: 1fr;
    }
  }
  .board {
    position: relative;
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    aspect-ratio: 1;
    width: 100%;
    border-radius: var(--radius-sm);
    overflow: hidden;
    box-shadow: var(--shadow-md);
  }
  .sq {
    position: relative;
    display: grid;
    place-items: center;
  }
  .sq.light {
    background: var(--square-light);
  }
  .sq.dark {
    background: var(--square-dark);
  }
  .sq.last {
    background-image: linear-gradient(var(--square-last-move), var(--square-last-move));
  }
  .sq.selected {
    background-image: linear-gradient(var(--square-selected), var(--square-selected));
  }
  .sq.check {
    background-image: radial-gradient(
      ellipse at center,
      var(--square-check) 0%,
      color-mix(in srgb, var(--square-check) 55%, transparent) 30%,
      transparent 80%
    );
  }
  .dot {
    width: 26%;
    height: 26%;
    border-radius: 50%;
    background: var(--square-move-dest);
  }
  .coord {
    position: absolute;
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
    line-height: 1;
    pointer-events: none;
  }
  .coord.rank {
    top: 3px;
    left: 3px;
  }
  .coord.file {
    right: 3px;
    bottom: 2px;
  }
  .sq.light .coord {
    color: var(--coord-on-light);
  }
  .sq.dark .coord {
    color: var(--coord-on-dark);
  }
  .arrows {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .caption {
    margin-top: var(--space-2);
    font-size: var(--text-xs);
  }

  .notation {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-0-5) var(--space-1);
    padding: var(--space-3);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    font-size: var(--text-md);
    line-height: 1.9;
  }
  .nowrap {
    white-space: nowrap;
  }
  .move-no {
    color: var(--text-muted);
    margin-left: var(--space-1);
    margin-right: var(--space-0-5);
  }
  .move {
    padding: 0 var(--space-1);
    border-radius: var(--radius-xs);
    cursor: pointer;
    font-weight: var(--weight-medium);
  }
  .move:hover {
    background: var(--bg-hover);
  }
  .move.current {
    background: var(--bg-selected);
    color: var(--text-primary);
  }
  .nag {
    font-weight: var(--weight-bold);
    margin-left: 1px;
  }

  .statbar {
    display: flex;
    height: 22px;
    overflow: hidden;
    border: 1px solid var(--stat-border);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
  }
  .seg {
    display: grid;
    place-items: center;
  }
  .seg.white {
    background: var(--stat-white);
    color: var(--stat-text-on-light);
  }
  .seg.draw {
    background: var(--stat-draw);
    color: var(--stat-text-on-light);
  }
  .seg.black {
    background: var(--stat-black);
    color: var(--stat-text-on-dark);
  }

  .table-wrap {
    overflow-x: auto;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
  }
  .games {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .games th,
  .games td {
    height: var(--row-h);
    padding: 0 var(--space-3);
    text-align: left;
  }
  .games th {
    position: sticky;
    top: 0;
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    border-bottom: 1px solid var(--border);
  }
  .games tbody tr {
    border-bottom: 1px solid var(--border-subtle);
    cursor: default;
  }
  .games tbody tr:hover {
    background: var(--bg-hover);
  }
  .games tbody tr.selected {
    background: var(--bg-selected);
  }
  .games tbody tr.selected td.muted {
    color: var(--text-secondary);
  }
  .num {
    text-align: right !important;
  }
  .center {
    text-align: center !important;
  }
  .res {
    font-weight: var(--weight-semibold);
  }
  .ellipsis {
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
