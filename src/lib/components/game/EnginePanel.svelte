<script lang="ts">
  // Zone Moteur de la fenêtre Partie : le moteur choisi analyse la position
  // affichée. Chaque ligne donne l'évaluation (du point de vue des Blancs), la
  // profondeur et les coups. Un clic sur un coup joue la ligne jusqu'à lui ; le
  // bouton « + » (ou un double-clic sur la ligne) l'ajoute en variante sans
  // changer la position affichée. Zone fermée : le moteur est arrêté.
  import Signs from "./Signs.svelte";
  import { sanParts } from "$lib/chess/notation";
  import { figurineStyle, MAX_ENGINE_LINES } from "$lib/settings.svelte";
  import type { AnalysisEvent, AnalysisLine, EngineConfig, EngineScore, LegalMove } from "$lib/chess/types";

  type Props = {
    engines: EngineConfig[];
    /** Moteur choisi (identifiant). */
    engine: string;
    lines: number;
    fen: string;
    /** Analyse reçue ; ignorée si elle porte sur une autre position ou un autre moteur. */
    analysis: AnalysisEvent | null;
    /** Erreur au lancement du moteur. */
    error?: string;
    onengine: (id: string) => void;
    onlines: (n: number) => void;
    /** Joue les coups de la ligne (jusqu'au coup cliqué). */
    onplay: (moves: LegalMove[]) => void;
    /** Ajoute la ligne en variante. */
    oninsert: (moves: LegalMove[]) => void;
    onmanage: () => void;
    onrestart: () => void;
  };
  let { engines, engine, lines, fen, analysis, error = "", onengine, onlines, onplay, oninsert, onmanage, onrestart }: Props = $props();

  const style = $derived(figurineStyle());
  const current = $derived(analysis && analysis.fen === fen && analysis.engine === engine ? analysis : null);
  const failure = $derived(error || current?.error || "");

  const fields = $derived(fen.split(" "));
  const startWhite = $derived(fields[1] !== "b");
  const startNumber = $derived(Number(fields[5]) || 1);

  /** Numéro à écrire devant le coup `i` de la ligne (« 12. », « 12… » au premier coup noir), sinon "". */
  function number(i: number): string {
    const white = startWhite === (i % 2 === 0);
    const n = startNumber + Math.floor((i + (startWhite ? 0 : 1)) / 2);
    if (white) return `${n}.`;
    return i === 0 ? `${n}…` : "";
  }

  function score(s: EngineScore): string {
    const bound = s.bound === "lower" ? "≥" : s.bound === "upper" ? "≤" : "";
    if (s.mate !== undefined) return `${bound}${s.mate < 0 ? "−" : ""}#${Math.abs(s.mate)}`;
    const v = (s.cp ?? 0) / 100;
    const text = Math.abs(v).toFixed(2);
    return `${bound}${v > 0 ? "+" : v < 0 ? "−" : ""}${text}`;
  }
  /** Couleur de l'évaluation : avantage blanc, noir, ou égalité (moins de 0,30). */
  function side(s: EngineScore): "white" | "black" | "even" {
    if (s.mate !== undefined) return s.mate > 0 ? "white" : "black";
    const cp = s.cp ?? 0;
    return cp >= 30 ? "white" : cp <= -30 ? "black" : "even";
  }

  const fr = (n: number, digits = 1) => n.toLocaleString("fr-FR", { maximumFractionDigits: digits });
  function nodes(n: number): string {
    if (n >= 1e9) return `${fr(n / 1e9)} G`;
    if (n >= 1e6) return `${fr(n / 1e6)} M`;
    if (n >= 1e3) return `${fr(n / 1e3, 0)} k`;
    return String(n);
  }
  const seconds = (ms: number) => (ms < 10_000 ? `${fr(ms / 1000)} s` : ms < 60_000 ? `${Math.round(ms / 1000)} s` : `${Math.floor(ms / 60_000)} min ${String(Math.round((ms % 60_000) / 1000)).padStart(2, "0")}`);

  const name = $derived(engines.find((e) => e.id === engine)?.name ?? "");
  const lineLabel = (l: AnalysisLine) => `Ligne ${l.multipv} : ${score(l.score)}, profondeur ${l.depth}, ${l.moves.map((m) => m.san).join(" ")}`;
</script>

<div class="engine">
  <div class="bar">
    {#if engines.length > 1}
      <select aria-label="Moteur" value={engine} onchange={(e) => onengine(e.currentTarget.value)}>
        {#each engines as e (e.id)}
          <option value={e.id}>{e.name}</option>
        {/each}
      </select>
    {:else if name}
      <span class="name" title={name}>{name}</span>
    {/if}
    {#if engines.length}
      <span class="lines" role="group" aria-label="Nombre de lignes">
        <button class="step" onclick={() => onlines(lines - 1)} disabled={lines <= 1} aria-label="Une ligne de moins" title="Une ligne de moins">−</button>
        <span class="tabular" title="Lignes d'analyse">{lines} ligne{lines > 1 ? "s" : ""}</span>
        <button class="step" onclick={() => onlines(lines + 1)} disabled={lines >= MAX_ENGINE_LINES} aria-label="Une ligne de plus" title="Une ligne de plus">+</button>
      </span>
    {/if}
    {#if current && !current.end && current.depth}
      <span class="stats tabular" aria-live="off">
        Prof. {current.depth}{#if current.seldepth > current.depth}/{current.seldepth}{/if} · {nodes(current.nodes)} nœuds · {nodes(current.nps)} n/s · {seconds(current.timeMs)}
      </span>
    {/if}
    <button class="manage" onclick={onmanage} title="Moteurs : ajouter, retirer, options" aria-label="Gérer les moteurs">
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
    </button>
  </div>

  {#if !engines.length}
    <div class="message">
      <p>Aucun moteur d'analyse. Ajoutez un moteur UCI (Stockfish, Lc0…) : il analysera la position affichée.</p>
      <button class="link" onclick={onmanage}>Ajouter un moteur…</button>
    </div>
  {:else if failure}
    <div class="message">
      <p>{failure}</p>
      <button class="link" onclick={onrestart}>Relancer le moteur</button>
    </div>
  {:else if current?.end}
    <p class="message">{current.end === "mat" ? "Mat" : "Pat"} : pas de coup à analyser.</p>
  {:else if !current || !current.lines.length}
    <p class="message">Analyse en cours…</p>
  {:else}
    <ol class="pv" aria-label="Lignes d'analyse">
      {#each current.lines as l (l.multipv)}
        <li class="line" aria-label={lineLabel(l)} ondblclick={() => oninsert(l.moves)}>
          <button class="add" onclick={() => oninsert(l.moves)} title="Ajouter la ligne en variante (double-clic sur la ligne)" aria-label="Ajouter la ligne {l.multipv} en variante">+</button>
          <span class="score {side(l.score)} tabular" title="Évaluation, du point de vue des Blancs">{score(l.score)}</span>
          <span class="depth tabular" title="Profondeur">{l.depth}</span>
          <span class="moves">
            {#each l.moves as m, i (i)}
              {#if number(i)}<span class="num">{number(i)}</span>{/if}<button class="mv" onclick={() => onplay(l.moves.slice(0, i + 1))} title="Jouer la ligne jusqu'à ce coup"><Signs parts={sanParts(m.san, style)} /></button>{" "}
            {/each}
          </span>
        </li>
      {/each}
    </ol>
  {/if}
</div>

<style>
  .engine {
    display: flex;
    flex-direction: column;
    height: 100%;
    font-size: var(--text-sm);
  }
  .bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-3);
    min-height: 30px;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    white-space: nowrap;
  }
  .bar select {
    max-width: 14rem;
    height: var(--control-h-sm);
    padding: 0 var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input, var(--bg-surface));
    color: var(--text-primary);
    font: inherit;
  }
  .name {
    overflow: hidden;
    font-weight: var(--weight-medium);
    text-overflow: ellipsis;
  }
  .lines {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--text-secondary);
  }
  .step,
  .manage,
  .add {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    font: inherit;
    cursor: pointer;
  }
  .step:hover:not(:disabled),
  .manage:hover,
  .add:hover {
    border-color: var(--border);
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .step:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .manage {
    margin-left: auto;
  }
  .manage svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
  }
  .stats {
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-xs);
    text-overflow: ellipsis;
  }
  .message {
    margin: var(--space-3);
    color: var(--text-muted);
  }
  .message p {
    margin: 0 0 var(--space-2);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .pv {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }
  .line {
    display: grid;
    grid-template-columns: 22px 3.6rem 1.6rem 1fr;
    align-items: start;
    gap: var(--space-1-5);
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-subtle);
    line-height: 20px;
  }
  .line:hover {
    background: var(--bg-hover);
  }
  .add {
    width: 20px;
    height: 20px;
    color: var(--text-muted);
    font-weight: var(--weight-medium);
  }
  .score {
    font-weight: var(--weight-semibold, 600);
    text-align: right;
  }
  .score.even {
    color: var(--text-secondary);
  }
  .depth {
    color: var(--text-muted);
    font-size: var(--text-xs);
    text-align: right;
  }
  .moves {
    min-width: 0;
    overflow: hidden;
    font-family: var(--font-sans), "Segoe UI Symbol";
    /* Deux lignes au plus : les coups lointains comptent moins. */
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .num {
    margin-right: 2px;
    color: var(--text-muted);
  }
  .mv {
    padding: 0 1px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    cursor: pointer;
  }
  .mv:hover {
    background: var(--bg-selected);
  }
  .mv:focus-visible,
  .add:focus-visible,
  .step:focus-visible,
  .manage:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
</style>
