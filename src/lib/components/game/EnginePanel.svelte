<script lang="ts" module>
  import type { EngineScore } from "$lib/chess/types";

  /** Évaluation écrite, du point de vue des Blancs, au dixième comme lichess : « +0.3 », « −1.2 », « #3 », « −#2 ». */
  export function scoreText(s: EngineScore): string {
    const bound = s.bound === "lower" ? "≥" : s.bound === "upper" ? "≤" : "";
    if (s.mate !== undefined) return `${bound}${s.mate < 0 ? "−" : ""}#${Math.abs(s.mate)}`;
    const v = (s.cp ?? 0) / 100;
    const text = Math.abs(v).toFixed(1);
    return `${bound}${v > 0 ? "+" : v < 0 ? "−" : ""}${text}`;
  }
</script>

<script lang="ts">
  // Zone Moteur de la fenêtre Partie, sur le modèle de lichess (dessin repris, pas
  // leur code) : un bandeau avec, de gauche à droite, l'interrupteur qui lance ou
  // arrête l'analyse, l'évaluation de la meilleure ligne en grand, le nom du
  // moteur et la profondeur en petit, et l'engrenage des réglages (moteur, nombre
  // de lignes, gestion des moteurs). Un mince trait vert, au-dessus, montre que
  // le moteur calcule. Dessous, une ligne par variante : évaluation (du point de
  // vue des Blancs) puis coups, sur une seule ligne ; ▼ la déplie. Un clic sur un
  // coup joue la ligne jusqu'à lui ; un double-clic sur la ligne l'ajoute en
  // variante sans changer la position affichée. Interrupteur coupé ou zone
  // masquée : le moteur est arrêté.
  // Menace (cible à droite du nom, touche x) : la position analysée est celle où le
  // camp au trait passe son tour ; la cible devient rouge et les lignes ne se jouent
  // ni ne s'insèrent (elles partent d'une position qui n'existe pas dans la partie).
  import Signs from "./Signs.svelte";
  import { sanParts } from "$lib/chess/notation";
  import { figurineStyle, MAX_ENGINE_LINES } from "$lib/settings.svelte";
  import { fmt, t } from "$lib/i18n/index.svelte";
  import type { AnalysisEvent, AnalysisLine, EngineConfig, LegalMove } from "$lib/chess/types";
  import { tick } from "svelte";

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
    /** Interrupteur : l'analyse est demandée. */
    on: boolean;
    ontoggle: () => void;
    onengine: (id: string) => void;
    onlines: (n: number) => void;
    /** Joue les coups de la ligne (jusqu'au coup cliqué). */
    onplay: (moves: LegalMove[]) => void;
    /** Ajoute la ligne en variante. */
    oninsert: (moves: LegalMove[]) => void;
    onmanage: () => void;
    onrestart: () => void;
    /** Menace activée : `fen` est la position où le camp au trait passe son tour. */
    threat?: boolean;
    /** Le camp au trait est en échec : la menace est impossible. */
    threatBlocked?: boolean;
    onthreat?: () => void;
  };
  let {
    engines,
    engine,
    lines,
    fen,
    analysis,
    error = "",
    on,
    ontoggle,
    onengine,
    onlines,
    onplay,
    oninsert,
    onmanage,
    onrestart,
    threat = false,
    threatBlocked = false,
    onthreat,
  }: Props = $props();
  /** Lignes jouables et insérables (pas celles de la menace). */
  const playable = $derived(!threat || threatBlocked);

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

  const score = scoreText;

  const num = (n: number, digits = 1) => fmt(n, { maximumFractionDigits: digits });
  /** Vitesse en nœuds par seconde : « 850 kn/s », « 1,2 Mn/s ». */
  function speed(nps: number): string {
    if (nps >= 1e6) return t("engine.speed.mn", { n: num(nps / 1e6, nps >= 1e7 ? 0 : 1) });
    return t("engine.speed.kn", { n: num(nps / 1e3, 0) });
  }
  function count(n: number): string {
    if (n >= 1e9) return t("engine.count.giga", { n: num(n / 1e9) });
    if (n >= 1e6) return t("engine.count.mega", { n: num(n / 1e6) });
    if (n >= 1e3) return t("engine.count.kilo", { n: num(n / 1e3, 0) });
    return String(n);
  }
  const seconds = (ms: number) =>
    ms < 60_000
      ? t("engine.time.seconds", { s: num(ms / 1000, ms < 10_000 ? 1 : 0) })
      : t("engine.time.minutes", { min: Math.floor(ms / 60_000), sec: String(Math.round((ms % 60_000) / 1000)).padStart(2, "0") });

  const name = $derived(engines.find((e) => e.id === engine)?.name ?? "");
  /** Meilleure ligne de la position affichée, pour l'évaluation en grand. */
  const best = $derived(on && current && !current.end ? current.lines[0] : undefined);
  /** Le moteur calcule cette position (trait vert animé). */
  const computing = $derived(on && !failure && !current?.end);
  const lineLabel = (l: AnalysisLine) =>
    t("engine.panel.line", { n: l.multipv, score: score(l.score), depth: l.depth, moves: l.moves.map((m) => m.san).join(" ") });

  /** Lignes dépliées (toutes leurs coups, sur plusieurs lignes), par numéro. */
  let unfolded = $state<number[]>([]);
  const toggleWrap = (n: number) => (unfolded = unfolded.includes(n) ? unfolded.filter((k) => k !== n) : [...unfolded, n]);

  // --- Réglages (engrenage) ---
  let settingsOpen = $state(false);
  let gear = $state<HTMLButtonElement>();
  let panel = $state<HTMLDivElement>();
  async function openSettings() {
    settingsOpen = !settingsOpen;
    if (settingsOpen) {
      await tick();
      panel?.querySelector<HTMLElement>("select, input")?.focus();
    }
  }
  function closeSettings(refocus = false) {
    settingsOpen = false;
    if (refocus) gear?.focus();
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if (settingsOpen && !(e.target as Element).closest?.(".settings, .gear")) closeSettings();
  }}
/>

<div class="engine">
  <div class="head" class:off={!on}>
    <div class="progress" aria-hidden="true"><span class:computing></span></div>
    {#if engines.length}
      <button
        class="switch"
        role="switch"
        aria-checked={on}
        aria-label={t("engine.panel.switch")}
        title={on ? t("engine.panel.switchOff") : t("engine.panel.switchOn")}
        onclick={ontoggle}
      ></button>
    {/if}
    <span class="pearl tabular" title={t("engine.panel.evalTitle")}
      >{#if on && current?.end}{current.end === "mat" ? "#" : "½"}{:else if best}{score(best.score)}{:else if on && !failure}…{/if}</span
    >
    <span class="about">
      <span class="name" title={name}>{name || t("engine.noEngine")}</span>
      <span class="info tabular">
        {#if !engines.length}
          {t("engine.panel.infoAdd")}
        {:else if !on}
          {t("engine.panel.infoOff")}
        {:else if failure}
          {t("engine.panel.infoFailedWith", { message: failure })}
        {:else if current?.end}
          {current.end === "mat" ? t("engine.panel.infoMate") : t("engine.panel.infoStalemate")}
        {:else if current && current.depth}
          <span title={t("engine.panel.nodes", { nodes: count(current.nodes), time: seconds(current.timeMs) })}
            >{#if current.seldepth > current.depth}{#if current.nps}{t("engine.panel.depthSelSpeed", { depth: current.depth, seldepth: current.seldepth, speed: speed(current.nps) })}{:else}{t("engine.panel.depthSel", { depth: current.depth, seldepth: current.seldepth })}{/if}{:else if current.nps}{t("engine.panel.depthSpeed", { depth: current.depth, speed: speed(current.nps) })}{:else}{t("engine.panel.depth", { depth: current.depth })}{/if}</span
          >
        {:else}
          {t("engine.panel.computing")}
        {/if}
      </span>
    </span>
    {#if engines.length && onthreat}
      <button
        class="threat"
        class:on={threat && !threatBlocked}
        onclick={onthreat}
        disabled={threatBlocked}
        aria-pressed={threat}
        title={threatBlocked ? t("engine.panel.threatBlocked") : threat ? t("engine.panel.threatOff") : t("engine.panel.threatOn")}
        aria-label={t("engine.panel.threat")}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"
          ><circle cx="8" cy="8" r="5.5" /><circle cx="8" cy="8" r="2" /><path d="M8 1v2.5M8 12.5V15M1 8h2.5M12.5 8H15" /></svg
        >
      </button>
    {/if}
    <button
      class="gear"
      class:active={settingsOpen}
      bind:this={gear}
      onclick={openSettings}
      title={t("engine.panel.settings")}
      aria-label={t("engine.panel.settings")}
      aria-expanded={settingsOpen}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"
        ><circle cx="8" cy="8" r="2.2" /><path
          d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"
        /></svg
      >
    </button>
  </div>

  {#if settingsOpen}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="settings"
      role="group"
      aria-label={t("engine.panel.settings")}
      bind:this={panel}
      onkeydown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          closeSettings(true);
        }
      }}
    >
      {#if engines.length}
        <label class="setting">
          <span class="label">{t("engine.panel.engine")}</span>
          <select value={engine} onchange={(e) => onengine(e.currentTarget.value)}>
            {#each engines as e (e.id)}
              <option value={e.id}>{e.name}</option>
            {/each}
          </select>
        </label>
        <label class="setting">
          <span class="label">{t("engine.panel.lines")}</span>
          <input type="range" min="1" max={MAX_ENGINE_LINES} step="1" value={lines} oninput={(e) => onlines(Number(e.currentTarget.value))} />
          <span class="value tabular">{lines} / {MAX_ENGINE_LINES}</span>
        </label>
      {/if}
      <button
        class="link"
        onclick={() => {
          closeSettings();
          onmanage();
        }}>{engines.length ? t("engine.panel.manage") : t("engine.panel.add")}</button
      >
    </div>
  {/if}

  {#if !engines.length}
    <div class="message">
      <p>{t("engine.panel.noEngineMessage")}</p>
      <button class="link" onclick={onmanage}>{t("engine.panel.add")}</button>
    </div>
  {:else if !on}
    <!-- Moteur arrêté : rien d'autre que le bandeau, comme sur lichess. -->
  {:else if failure}
    <div class="message">
      <p>{failure}</p>
      <button class="link" onclick={onrestart}>{t("engine.panel.restart")}</button>
    </div>
  {:else if current?.end}
    <!-- Mat ou pat : le bandeau le dit, pas de ligne. -->
  {:else}
    <div class="pv-box" role="list" aria-label={t("engine.panel.linesAria")}>
      {#each current?.lines.length ? current.lines : [] as l (l.multipv)}
        {@const wrap = unfolded.includes(l.multipv)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="pv"
          class:nowrap={!wrap}
          role="listitem"
          aria-label={lineLabel(l)}
          title={playable ? t("engine.panel.insertHint") : t("engine.panel.threatLine")}
          ondblclick={() => playable && oninsert(l.moves)}
        >
          <strong class="tabular">{score(l.score)}</strong>
          {#each l.moves as m, i (i)}
            {#if number(i)}<span class="num">{number(i)}</span>{/if}<button
              class="san"
              disabled={!playable}
              onclick={() => onplay(l.moves.slice(0, i + 1))}
              title={playable ? t("engine.panel.playLine") : undefined}
              ><Signs parts={sanParts(m.san, style)} /></button
            >
          {/each}
          <button
            class="wrap-toggle"
            class:open={wrap}
            onclick={() => toggleWrap(l.multipv)}
            ondblclick={(e) => e.stopPropagation()}
            title={wrap ? t("engine.panel.collapse") : t("engine.panel.expand")}
            aria-label={wrap ? t("engine.panel.collapse") : t("engine.panel.expand")}
            aria-expanded={wrap}
          ></button>
        </div>
      {:else}
        {#each Array.from({ length: lines }, (_, k) => k) as k (k)}
          <div class="pv nowrap placeholder" aria-hidden="true"><strong>&nbsp;</strong></div>
        {/each}
      {/each}
    </div>
  {/if}
</div>

<style>
  .engine {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow-y: auto;
    font-size: var(--text-sm);
  }

  /* Bandeau : interrupteur, évaluation en grand, moteur et profondeur, réglages. */
  .head {
    position: relative;
    display: flex;
    flex: none;
    align-items: stretch;
    column-gap: 6px;
    min-height: 44px;
    padding-top: 3px;
    background: linear-gradient(to bottom, var(--bg-elevated), var(--bg-surface));
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  .progress {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    overflow: hidden;
  }
  .progress span {
    display: block;
    width: 0;
    height: 100%;
    background: var(--success);
    transition: width 0.6s;
  }
  .progress span.computing {
    width: 100%;
    background-image: linear-gradient(90deg, transparent 0 40%, rgb(255 255 255 / 0.45) 50%, transparent 60% 100%);
    background-size: 200% 100%;
    animation: sweep 1.6s linear infinite;
  }
  @keyframes sweep {
    from {
      background-position: 100% 0;
    }
    to {
      background-position: -100% 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .progress span.computing {
      animation: none;
      background-image: none;
    }
  }

  /* Interrupteur : gris avec × quand il est coupé, vert avec ✓ quand il est mis. */
  .switch {
    position: relative;
    flex: none;
    align-self: center;
    width: 38px;
    height: 20px;
    margin-left: 8px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: var(--border-strong);
    cursor: pointer;
    transition: background-color 0.15s;
  }
  .switch::after {
    content: "×";
    position: absolute;
    top: 2px;
    left: 2px;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.35);
    color: #777;
    font-size: 12px;
    font-weight: 700;
    line-height: 1;
    transition: transform 0.15s;
  }
  .switch[aria-checked="true"] {
    background: var(--success);
  }
  .switch[aria-checked="true"]::after {
    content: "✓";
    color: var(--success);
    transform: translateX(18px);
  }
  .switch:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }

  .pearl {
    flex: none;
    min-width: 3.4em;
    align-self: center;
    font-size: 1.6em;
    font-weight: var(--weight-bold);
    line-height: 38px;
    text-align: center;
    color: var(--text-primary);
  }
  .head.off .pearl {
    color: var(--text-muted);
  }
  .about {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 16px;
    user-select: none;
  }
  .name {
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
  }
  .info {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .gear {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    margin-right: 4px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .gear:hover {
    color: var(--text-primary);
  }
  .threat {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .threat:hover:not(:disabled) {
    color: var(--text-primary);
  }
  .threat.on,
  .threat.on:hover {
    color: var(--danger);
  }
  .threat:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .threat svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }
  .threat:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .gear.active {
    background: var(--accent-solid);
    color: var(--text-on-accent);
  }
  .gear svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }
  .gear:focus-visible,
  .san:focus-visible,
  .wrap-toggle:focus-visible,
  .link:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }

  /* Réglages : un panneau sous le bandeau, bordé de la couleur d'accent ; il
     pousse les lignes vers le bas (une zone basse ne le coupe pas). */
  .settings {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-top: 2px solid var(--accent);
    border-bottom: 1px solid var(--border);
    background: var(--bg-elevated);
  }
  .setting {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    white-space: nowrap;
  }
  .label {
    flex: none;
    width: 4.5rem;
    color: var(--text-secondary);
  }
  .setting select {
    flex: 1;
    min-width: 0;
    height: var(--control-h-sm);
    padding: 0 var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  .setting input[type="range"] {
    flex: 1;
    min-width: 0;
    accent-color: var(--accent);
  }
  .value {
    flex: none;
    width: 3rem;
    color: var(--text-secondary);
    text-align: right;
  }
  .message {
    margin: var(--space-3);
    color: var(--text-muted);
  }
  .message p {
    margin: 0 0 var(--space-2);
  }
  .link {
    align-self: flex-start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  /* Lignes d'analyse : une par variante, sur une seule ligne sauf si on la déplie. */
  .pv-box {
    flex: 1 0 auto;
    overflow: auto;
    background: var(--bg-surface);
    font-size: 13px;
  }
  .pv {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    min-height: 2em;
    padding-right: 18px;
    border-bottom: 1px solid var(--border-subtle);
    line-height: 2em;
    font-family: var(--font-sans), "Segoe UI Symbol";
    cursor: default;
  }
  .pv.nowrap {
    display: block;
    height: 2em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pv:not(.placeholder):hover {
    background: var(--bg-hover);
  }
  .pv strong {
    display: inline-block;
    width: 3.4em;
    color: var(--text-primary);
    font-weight: var(--weight-bold);
    text-align: center;
  }
  .num {
    margin-left: 4px;
    color: var(--text-muted);
  }
  .san {
    margin-left: 3px;
    padding: 0 1px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    line-height: inherit;
    cursor: pointer;
  }
  .num + .san {
    margin-left: 2px;
  }
  .san:hover:not(:disabled) {
    color: var(--accent);
  }
  /* Ligne de la menace : lue seulement. */
  .san:disabled {
    cursor: default;
  }
  .wrap-toggle {
    position: absolute;
    top: 0;
    right: 0;
    width: 18px;
    height: 2em;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: 10px;
    line-height: 2em;
    cursor: pointer;
  }
  .wrap-toggle::before {
    content: "▼";
  }
  .wrap-toggle.open::before {
    content: "▲";
  }
  .wrap-toggle:hover {
    background: var(--accent-solid);
    color: var(--text-on-accent);
  }
</style>
