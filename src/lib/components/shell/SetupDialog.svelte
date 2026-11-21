<script lang="ts">
  // Saisie d'une position : palette de pièces, trait, roques, numéro du coup,
  // FEN à coller ou à copier. La position est vérifiée côté Rust à chaque
  // changement (roi manquant, pion en première rangée…).
  // Échiquier : clic = poser la pièce choisie (un second clic la retire),
  // clic droit = retirer, glisser = déplacer, glisser hors de l'échiquier = retirer.
  import Board, { type EditAction } from "$lib/components/board/Board.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import { checkPosition } from "$lib/api";
  import { STARTING_FEN, parsePlacement, parseSquare, placementToFen, type Color, type Placement } from "$lib/chess/board";
  import { pieceSets, type PieceCode } from "$lib/chess/pieces";
  import { t, type PlainKey } from "$lib/i18n/index.svelte";
  import { settings } from "$lib/settings.svelte";

  type Props = {
    open?: boolean;
    /** Position de départ de la saisie (la position affichée). */
    initial?: string;
    /** Position validée. */
    onapply?: (fen: string) => void;
    /** Titre du dialogue et texte du bouton de validation (recherche de position…). */
    title?: string;
    applyLabel?: string;
  };
  let { open = $bindable(false), initial = STARTING_FEN, onapply, title, applyLabel }: Props = $props();

  let placement = $state<Placement>(new Map());
  let turn = $state<"w" | "b">("w");
  let castling = $state({ K: true, Q: true, k: true, q: true });
  let fullmove = $state(1);
  let orientation = $state<Color>("white");
  let tool = $state<PieceCode | "erase">("wP");

  function loadFen(fen: string): boolean {
    try {
      const fields = fen.trim().split(/\s+/);
      placement = parsePlacement(fen);
      turn = fields[1] === "b" ? "b" : "w";
      const c = fields[2] ?? "-";
      castling = { K: c.includes("K"), Q: c.includes("Q"), k: c.includes("k"), q: c.includes("q") };
      fullmove = Math.max(1, Number(fields[5]) || 1);
      return true;
    } catch {
      return false;
    }
  }

  // À chaque ouverture : la position de départ donnée.
  let wasOpen = false;
  $effect(() => {
    if (open && !wasOpen) {
      loadFen(initial);
      fenText = "";
    }
    wasOpen = open;
  });

  const rights = $derived(Object.entries(castling).filter(([, on]) => on).map(([k]) => k).join("") || "-");
  const fen = $derived(`${placementToFen(placement)} ${turn} ${rights} - 0 ${fullmove}`);

  // --- Vérification (côté Rust) ---
  let error = $state("");
  let warnings = $state<string[]>([]);
  let checkedFen = $state("");
  let request = 0;
  $effect(() => {
    const f = fen;
    const n = ++request;
    const timer = setTimeout(() => {
      checkPosition(f)
        .then((r) => {
          if (n !== request) return;
          error = "";
          warnings = r.warnings;
          checkedFen = r.fen;
        })
        .catch((e) => {
          if (n !== request) return;
          error = String(e).replace(/^Error: /, "");
          warnings = [];
          checkedFen = "";
        });
    }, 80);
    return () => clearTimeout(timer);
  });

  // --- Échiquier ---
  function edit(a: EditAction) {
    const next = new Map(placement);
    if (a.kind === "click") {
      const sq = parseSquare(a.square)!;
      if (a.button === 2 || tool === "erase" || next.get(sq) === tool) next.delete(sq);
      else next.set(sq, tool);
    } else if (a.kind === "move") {
      const from = parseSquare(a.from)!;
      const piece = next.get(from);
      if (!piece) return;
      next.delete(from);
      next.set(parseSquare(a.to)!, piece);
    } else {
      next.delete(parseSquare(a.from)!);
    }
    placement = next;
  }

  // --- FEN collée ---
  let fenText = $state("");
  let fenError = $state("");
  function applyFenText() {
    const text = fenText.trim();
    if (!text) return;
    if (loadFen(text.split(/\s+/).length === 1 ? `${text} w - - 0 1` : text)) {
      fenError = "";
      fenText = "";
    } else fenError = t("dialogs.setup.fenError");
  }
  let copied = $state(false);
  async function copyFen() {
    try {
      await navigator.clipboard.writeText(checkedFen || fen);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      /* presse-papiers indisponible */
    }
  }

  function apply() {
    if (!checkedFen) return;
    onapply?.(checkedFen);
    open = false;
  }

  // Blancs et gomme sur la première ligne, Noirs sur la seconde.
  const palette: (PieceCode | "erase")[] = ["wK", "wQ", "wR", "wB", "wN", "wP", "erase", "bK", "bQ", "bR", "bB", "bN", "bP"];
  const toolNames: Record<PieceCode | "erase", PlainKey> = {
    erase: "dialogs.setup.erase",
    wK: "dialogs.setup.piece.wK",
    wQ: "dialogs.setup.piece.wQ",
    wR: "dialogs.setup.piece.wR",
    wB: "dialogs.setup.piece.wB",
    wN: "dialogs.setup.piece.wN",
    wP: "dialogs.setup.piece.wP",
    bK: "dialogs.setup.piece.bK",
    bQ: "dialogs.setup.piece.bQ",
    bR: "dialogs.setup.piece.bR",
    bB: "dialogs.setup.piece.bB",
    bN: "dialogs.setup.piece.bN",
    bP: "dialogs.setup.piece.bP",
  };
  const set = $derived(pieceSets[settings.pieceSet]);
</script>

<Dialog title={title ?? t("dialogs.setup.title")} bind:open width="50rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <div class="setup">
    <div class="left">
      <Board
        {fen}
        edit
        onedit={edit}
        {orientation}
        pieceSet={settings.pieceSet}
        coordinates={settings.coordinates}
        animate={false}
        drawable={false}
        label={t("dialogs.setup.board")}
      />
      <div class="palette" role="radiogroup" aria-label={t("dialogs.setup.palette")}>
        {#each palette as piece (piece)}
          <label class="tool" title={t(toolNames[piece])}>
            <input type="radio" bind:group={tool} value={piece} aria-label={t(toolNames[piece])} />
            <span class="cell">
              {#if piece === "erase"}
                <svg viewBox="0 0 16 16" class="erase" aria-hidden="true"><path d="m3 10 6-6 4 4-6 6H5zM6.5 6.5l4 4M7 14h6" /></svg>
              {:else}
                <svg viewBox="0 0 {set.viewBox} {set.viewBox}" fill-rule={set.fillRule} aria-hidden="true">
                  {#each set.pieces[piece] as path, i (i)}
                    <path fill={path.fill === "gradient" ? "#fff" : path.fill} stroke={path.stroke} stroke-width={path.strokeWidth} d={path.d} />
                  {/each}
                </svg>
              {/if}
            </span>
          </label>
        {/each}
      </div>
      <p class="muted hint">{t("dialogs.setup.hint")}</p>
    </div>

    <div class="right">
      <div class="buttons">
        <Button compact onclick={() => loadFen(STARTING_FEN)}>{t("dialogs.setup.startPosition")}</Button>
        <Button compact onclick={() => (placement = new Map())}>{t("dialogs.setup.clear")}</Button>
        <Button compact onclick={() => (orientation = orientation === "white" ? "black" : "white")}>{t("dialogs.setup.flip")}</Button>
      </div>

      <fieldset>
        <legend>{t("dialogs.setup.turn")}</legend>
        <div class="inline">
          <label><input type="radio" bind:group={turn} value="w" /> {t("common.white")}</label>
          <label><input type="radio" bind:group={turn} value="b" /> {t("common.black")}</label>
        </div>
      </fieldset>

      <fieldset>
        <legend>{t("dialogs.setup.castling")}</legend>
        <div class="grid">
          <span></span><span class="muted">O-O</span><span class="muted">O-O-O</span>
          <span>{t("common.white")}</span>
          <input type="checkbox" bind:checked={castling.K} aria-label={t("dialogs.setup.castle.wShort")} />
          <input type="checkbox" bind:checked={castling.Q} aria-label={t("dialogs.setup.castle.wLong")} />
          <span>{t("common.black")}</span>
          <input type="checkbox" bind:checked={castling.k} aria-label={t("dialogs.setup.castle.bShort")} />
          <input type="checkbox" bind:checked={castling.q} aria-label={t("dialogs.setup.castle.bLong")} />
        </div>
      </fieldset>

      <label class="field">
        <span>{t("dialogs.setup.moveNumber")}</span>
        <input type="number" min="1" max="999" bind:value={fullmove} />
      </label>

      <fieldset>
        <legend>FEN</legend>
        <p class="fen"><code>{checkedFen || fen}</code></p>
        <div class="inline">
          <input
            class="paste"
            type="text"
            placeholder={t("dialogs.setup.pasteFen")}
            bind:value={fenText}
            onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), applyFenText())}
            spellcheck="false"
            aria-label={t("dialogs.setup.fenToLoad")}
          />
          <Button compact onclick={applyFenText} disabled={!fenText.trim()}>{t("dialogs.setup.load")}</Button>
          <Button compact onclick={copyFen}>{copied ? t("dialogs.setup.copied") : t("common.copy")}</Button>
        </div>
        {#if fenError}<p class="error">{fenError}</p>{/if}
      </fieldset>

      <div class="status" role="status">
        {#if error}
          <p class="error">{error}.</p>
        {:else}
          {#each warnings as w (w)}<p class="warning">{w}</p>{/each}
        {/if}
      </div>
    </div>
  </div>

  {#snippet actions()}
    <Button variant="primary" onclick={apply} disabled={!checkedFen || !!error}>{applyLabel ?? t("dialogs.setup.apply")}</Button>
  {/snippet}
</Dialog>

<style>
  .setup {
    display: grid;
    grid-template-columns: minmax(0, 22rem) minmax(0, 1fr);
    gap: var(--space-6);
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .palette {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: var(--space-1);
  }
  .tool {
    position: relative;
    cursor: pointer;
  }
  .tool input {
    position: absolute;
    opacity: 0;
  }
  .cell {
    display: flex;
    align-items: center;
    justify-content: center;
    aspect-ratio: 1;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--square-light);
  }
  .cell svg {
    width: 85%;
    height: 85%;
  }
  .cell .erase {
    width: 60%;
    fill: none;
    stroke: var(--stat-black);
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tool input:checked + .cell {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent);
  }
  .tool input:focus-visible + .cell {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }
  .hint {
    font-size: var(--text-xs);
  }

  .right {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }
  .buttons,
  .inline {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .inline label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    margin-right: var(--space-3);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: var(--space-2);
    padding: 0;
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }
  .grid {
    display: grid;
    grid-template-columns: 4rem 3.5rem 3.5rem;
    align-items: center;
    gap: var(--space-1-5) var(--space-2);
  }
  .grid input {
    justify-self: start;
  }
  input[type="radio"],
  input[type="checkbox"] {
    margin: 0;
    accent-color: var(--accent-solid);
  }
  .field {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .field input,
  .paste {
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
  }
  .field input {
    width: 5rem;
  }
  .paste {
    flex: 1;
    min-width: 10rem;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }
  .fen {
    padding: var(--space-1-5) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
    user-select: all;
  }
  .status {
    min-height: 2.5em;
  }
  .error {
    color: var(--danger);
  }
  .warning {
    color: var(--warning);
  }

  @media (max-width: 720px) {
    .setup {
      grid-template-columns: 1fr;
    }
  }
</style>
