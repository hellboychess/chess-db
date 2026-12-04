<script lang="ts">
  // Fenêtre Paramètres : chaque changement s'applique et s'enregistre aussitôt.
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Board from "$lib/components/board/Board.svelte";
  import AiSettings from "./AiSettings.svelte";
  import { pieceSets, type PieceSetId } from "$lib/chess/pieces";
  import { associatePgn, getLibrary, inTauri, pickSoundFile, printFigurineFonts } from "$lib/api";
  import { decodeSound, playSound, soundKinds, soundNames } from "$lib/sound";
  import type { BaseSummary } from "$lib/chess/types";
  import { fmt, locales, t, type Locale } from "$lib/i18n/index.svelte";
  import {
    boardColorNames,
    COLUMN_CM,
    defaults,
    diagramDefaultValue,
    diagramWidthCm,
    FIGURINE_CB_FONT,
    MAX_HEUMAS_PLY,
    figurineCbInstalled,
    pieceSpeeds,
    settings,
    type BoardColors,
    type DiagramMode,
    type SoundKind,
  } from "$lib/settings.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();

  // Polices FigurineCB installées, proposées pour l'impression (relues à chaque ouverture).
  let cbFonts = $state<string[]>([]);
  $effect(() => {
    if (open)
      printFigurineFonts()
        .then((f) => (cbFonts = f))
        .catch(() => {});
  });

  let assocNote = $state("");
  async function associate() {
    try {
      await associatePgn();
      assocNote = t("settings.bases.associateDone");
    } catch (e) {
      assocNote = String(e).replace(/^Error: /, "");
    }
  }

  // Bases proposées comme base de référence (relues à chaque ouverture de la fenêtre).
  let bases = $state<BaseSummary[]>([]);
  $effect(() => {
    if (open)
      getLibrary()
        .then((lib) => (bases = lib.bases))
        .catch(() => {});
  });

  const preview = "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4";
  const cbInstalled = figurineCbInstalled();

  // Curseur de vitesse : un cran par vitesse proposée.
  const speedIndex = $derived(Math.max(0, pieceSpeeds.findIndex((s) => s.ms === settings.pieceDuration)));
  const setSpeed = (i: number) => (settings.pieceDuration = pieceSpeeds[i]?.ms ?? defaults.pieceDuration);

  // --- Impression : taille des diagrammes ---
  const setDiagramMode = (mode: DiagramMode) => (settings.diagramSize = { mode, value: diagramDefaultValue[mode] });
  // Une saisie vide ou invalide garde la valeur précédente.
  const setDiagramValue = (value: number) => {
    if (Number.isFinite(value) && value > 0) settings.diagramSize = { mode: settings.diagramSize.mode, value };
  };
  const diagramCm = $derived(diagramWidthCm(settings));
  const diagramClamped = $derived.by(() => {
    const { mode, value } = settings.diagramSize;
    const raw = mode === "percent" ? (COLUMN_CM * value) / 100 : mode === "cm" ? value : (value * 2.54) / 96;
    return mode !== "fit" && (raw > COLUMN_CM || raw < 1);
  });

  // --- Sons des pièces ---
  let soundError = $state("");
  const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
  // Toujours un nouvel objet : `defaults.soundFiles` ne doit jamais être modifié.
  const setSoundFile = (kind: SoundKind, path: string) => (settings.soundFiles = { ...settings.soundFiles, [kind]: path });
  async function chooseSound(kind: SoundKind) {
    const path = await pickSoundFile(t(soundNames[kind]));
    if (!path) return;
    try {
      await decodeSound(kind, path); // refusé tout de suite s'il est illisible
      soundError = "";
      setSoundFile(kind, path);
      void playSound(kind, true);
    } catch (e) {
      soundError = e instanceof Error ? e.message : String(e);
    }
  }

  const swatches: Record<BoardColors, [string, string]> = {
    brown: ["#ecdab9", "#ae8a68"],
    blue: ["#dee3e6", "#8ca2ad"],
    green: ["#ebecd0", "#779556"],
    grey: ["#d9d9d9", "#9a9a9a"],
  };
</script>

<Dialog title={t("settings.title")} bind:open width="40rem">
  <div class="layout">
    <div class="fields">
      <fieldset>
        <legend>{t("settings.language")}</legend>
        <select class="language" bind:value={settings.language} aria-label={t("settings.language")}>
          <option value="auto">{t("settings.language.auto")}</option>
          {#each Object.entries(locales) as [id, l] (id)}
            <option value={id as Locale} lang={id}>{l.name}</option>
          {/each}
        </select>
        <label class="row">
          <span>{t("settings.language.openings")}</span>
          <select bind:value={settings.openingLanguage}>
            <option value="ui">{t("settings.language.openings.ui")}</option>
            {#each Object.entries(locales).filter(([, l]) => l.openings) as [id, l] (id)}
              <option value={id as Locale} lang={id}>{l.name}</option>
            {/each}
          </select>
        </label>
      </fieldset>

      <fieldset>
        <legend>{t("settings.theme")}</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.theme} value="dark" /> {t("settings.theme.dark")}</label>
          <label><input type="radio" bind:group={settings.theme} value="light" /> {t("settings.theme.light")}</label>
        </div>
      </fieldset>

      <fieldset>
        <legend>{t("settings.board")}</legend>
        <label class="row">
          <span>{t("settings.board.pieces")}</span>
          <select bind:value={settings.pieceSet}>
            {#each Object.entries(pieceSets) as [id, set] (id)}
              <option value={id as PieceSetId}>{set.name}</option>
            {/each}
          </select>
        </label>
        <div class="row" role="radiogroup" aria-label={t("settings.board.squareColors")}>
          <span>{t("settings.board.squares")}</span>
          <div class="swatches">
            {#each Object.entries(boardColorNames) as [id, key] (id)}
              {@const [light, dark] = swatches[id as BoardColors]}
              {@const name = t(key)}
              <label class="swatch" title={name}>
                <input type="radio" bind:group={settings.boardColors} value={id} aria-label={name} />
                <span class="chip" style:--l={light} style:--d={dark}></span>
              </label>
            {/each}
          </div>
        </div>
        <label class="check"><input type="checkbox" bind:checked={settings.coordinates} /> {t("settings.board.coordinates")}</label>
        <label class="check"
          ><input type="checkbox" bind:checked={settings.rightClickUndo} /> {t("settings.board.rightClickUndo")}</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.heumas} /> {t("settings.board.heumas")}</label
        >
        <label class="row" title={t("settings.board.heumasPlyHelp")}>
          <span>{t("settings.board.heumasPly")}</span>
          <select bind:value={settings.heumasPly} disabled={!settings.heumas}>
            {#each Array.from({ length: MAX_HEUMAS_PLY }, (_, i) => i + 1) as ply (ply)}
              <option value={ply}>{ply}</option>
            {/each}
          </select>
        </label>
        <label class="check"
          ><input type="checkbox" bind:checked={settings.heumasAssist} disabled={!settings.heumas} /> {t("settings.board.heumasAssist")}</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.boardGlyphs} /> {t("settings.board.glyphs")}</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.autoQueen} /> {t("settings.board.autoQueen")}</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.bestArrow} /> {t("settings.board.bestArrow")}</label
        >
        <label class="row">
          <span>{t("settings.board.speed")}</span>
          <span class="speed">
            <input
              type="range"
              min="0"
              max={pieceSpeeds.length - 1}
              step="1"
              value={speedIndex}
              oninput={(e) => setSpeed(Number(e.currentTarget.value))}
              aria-valuetext={t(pieceSpeeds[speedIndex].name)}
            />
            <span class="speed-name">{t(pieceSpeeds[speedIndex].name)}</span>
          </span>
        </label>
      </fieldset>

      <fieldset>
        <legend>{t("settings.notation")}</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.notation} value="columns" /> {t("settings.notation.columns")}</label>
          <label><input type="radio" bind:group={settings.notation} value="inline" /> {t("settings.notation.inline")}</label>
        </div>
        <label class="row">
          <span title={t("settings.notation.fontHint")}>{t("settings.notation.font")}</span>
          <select bind:value={settings.figurines}>
            <option value="unicode">{t("settings.notation.unicode")}</option>
            <option value="figurinecb">{FIGURINE_CB_FONT} (ChessBase)</option>
          </select>
        </label>
        <p class="sample" aria-hidden="true">
          <span class="muted">{t("settings.notation.sample")}</span>
          {#if settings.figurines === "figurinecb" && cbInstalled}
            <span><span class="cb">¤</span>f3 <span class="cb">¥</span>b5 <span class="cb">¦</span>e1 <span class="cb">£</span>d4 <span class="cb">¢</span>g1 <span class="cb">±</span> <span class="cb">ƒ</span> <span class="cb">…</span> <span class="cb">„</span></span>
          {:else}
            <span class="uni">♘f3 ♗b5 ♖e1 ♕d4 ♔g1 ± ↑ ∆ ⇆</span>
          {/if}
        </p>
        {#if settings.figurines === "figurinecb" && !cbInstalled}
          <p class="hint warn">{t("settings.notation.cbMissing", { font: FIGURINE_CB_FONT })}</p>
        {/if}
      </fieldset>

      <fieldset>
        <legend>{t("settings.sound")}</legend>
        <label class="check"><input type="checkbox" bind:checked={settings.sound} /> {t("settings.sound.enabled")}</label>
        <label class="row">
          <span>{t("settings.sound.volume")}</span>
          <span class="speed">
            <input
              type="range"
              min="0"
              max="100"
              step="5"
              bind:value={settings.soundVolume}
              disabled={!settings.sound}
              onchange={() => playSound("move", true)}
              aria-valuetext={fmt(settings.soundVolume / 100, { style: "percent" })}
            />
            <span class="speed-name tabular">{fmt(settings.soundVolume / 100, { style: "percent" })}</span>
          </span>
        </label>
        {#each soundKinds as kind (kind)}
          {@const file = settings.soundFiles[kind]}
          <div class="row">
            <span>{t(soundNames[kind])}</span>
            <span class="sound-file">
              <span class="file-name" title={file || t("settings.sound.builtInTitle")}>{file ? fileName(file) : t("settings.sound.builtIn")}</span>
              <Button compact variant="ghost" onclick={() => playSound(kind, true)}>{t("settings.sound.try")}</Button>
              {#if inTauri}
                <Button compact variant="ghost" onclick={() => chooseSound(kind)}>{t("settings.sound.choose")}</Button>
              {/if}
              {#if file}
                <Button compact variant="ghost" onclick={() => (setSoundFile(kind, ""), (soundError = ""))}>{t("settings.sound.useBuiltIn")}</Button>
              {/if}
            </span>
          </div>
        {/each}
        {#if soundError}<p class="hint warn">{soundError}</p>{/if}
      </fieldset>

      <fieldset>
        <legend>{t("settings.navigation")}</legend>
        <label class="check">
          <input type="checkbox" bind:checked={settings.variationMenu} />
          {t("settings.navigation.variationMenu")}
        </label>
      </fieldset>

      <fieldset>
        <legend>{t("settings.list")}</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.listDensity} value="compact" /> {t("settings.list.compact")}</label>
          <label><input type="radio" bind:group={settings.listDensity} value="comfortable" /> {t("settings.list.comfortable")}</label>
        </div>
      </fieldset>

      <fieldset>
        <legend>{t("settings.bases")}</legend>
        <label class="check">
          <input type="checkbox" bind:checked={settings.autoIndex} />
          {t("settings.bases.autoIndex")}
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={settings.exportEvals} />
          {t("settings.bases.exportEvals")}
        </label>
        <label class="row">
          <span>{t("settings.bases.reference")}</span>
          <select bind:value={settings.referenceBase}>
            <option value="">{t("settings.bases.referenceGame")}</option>
            {#each bases as b (b.path)}
              <option value={b.path}>{b.name}</option>
            {/each}
            {#if settings.referenceBase && !bases.some((b) => b.path === settings.referenceBase)}
              <option value={settings.referenceBase}>{settings.referenceBase}</option>
            {/if}
          </select>
        </label>
        <p class="muted hint">{t("settings.bases.hint")}</p>
        {#if inTauri}
          <div class="row">
            <span>{t("settings.bases.associate")}</span>
            <span class="speed">
              <button type="button" onclick={() => void associate()}>{t("settings.bases.associateButton")}</button>
              {#if assocNote}<span class="muted hint">{assocNote}</span>{/if}
            </span>
          </div>
        {/if}
      </fieldset>

      <fieldset>
        <legend>{t("settings.print")}</legend>
        <label class="row">
          <span>{t("settings.print.diagram")}</span>
          <select value={settings.diagramSize.mode} onchange={(e) => setDiagramMode(e.currentTarget.value as DiagramMode)}>
            <option value="fit">{t("settings.print.fit")}</option>
            <option value="percent">{t("settings.print.percent")}</option>
            <option value="cm">{t("settings.print.cm")}</option>
            <option value="px">{t("settings.print.px")}</option>
          </select>
        </label>
        <label class="row">
          <span>{t("settings.print.figurines")}</span>
          <select bind:value={settings.printFigurines}>
            <option value="auto">{t("settings.print.figurines.auto")}</option>
            <option value="unicode">{t("settings.print.figurines.unicode")}</option>
            {#each cbFonts as f (f)}
              <option value={f}>{f}</option>
            {/each}
            {#if settings.printFigurines !== "auto" && settings.printFigurines !== "unicode" && !cbFonts.includes(settings.printFigurines)}
              <option value={settings.printFigurines}>{t("settings.print.figurines.missing", { font: settings.printFigurines })}</option>
            {/if}
          </select>
        </label>
        <label class="row">
          <span>{t("settings.print.layout")}</span>
          <select bind:value={settings.printLayout}>
            <option value="continuous">{t("settings.print.layout.continuous")}</option>
            <option value="perPage">{t("settings.print.layout.perPage")}</option>
          </select>
        </label>
        {#if settings.diagramSize.mode !== "fit"}
          <div class="row">
            <span></span>
            <span class="speed">
              <input
                class="num"
                type="number"
                min="0.1"
                step="any"
                value={settings.diagramSize.value}
                oninput={(e) => setDiagramValue(e.currentTarget.valueAsNumber)}
                aria-label={t("settings.print.value")}
              />
              <span>{t(`settings.print.unit.${settings.diagramSize.mode}`)}</span>
              {#if diagramCm !== undefined}
                <span class="muted hint">{t(diagramClamped ? "settings.print.clamped" : "settings.print.computed", { cm: fmt(diagramCm, { maximumFractionDigits: 2 }) })}</span>
              {/if}
            </span>
          </div>
        {/if}
      </fieldset>

      <AiSettings />

      <p class="muted hint">{t("settings.boardSizeHint")}</p>
    </div>

    <div class="preview" aria-hidden="true">
      <Board
        fen={preview}
        pieceSet={settings.pieceSet}
        coordinates={settings.coordinates}
        lastMove="d1h5"
        drawable={false}
        animate={false}
        label={t("settings.board.preview")}
      />
    </div>
  </div>

  {#snippet actions()}
    <!-- Les langues ne sont pas des préférences d'affichage : elles restent telles quelles. -->
    <Button
      variant="ghost"
      onclick={() =>
        Object.assign(settings, {
          ...structuredClone(defaults),
          language: settings.language,
          openingLanguage: settings.openingLanguage,
        })}
      >{t("settings.defaults")}</Button
    >
  {/snippet}
</Dialog>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 13rem;
    gap: var(--space-6);
    align-items: start;
  }
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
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
  .row {
    display: grid;
    grid-template-columns: 6rem 1fr;
    align-items: center;
    gap: var(--space-3);
  }
  select {
    justify-self: start;
    min-width: 10rem;
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
  }
  .language {
    align-self: flex-start;
  }
  .check,
  .segmented label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    cursor: pointer;
  }
  .segmented {
    display: flex;
    gap: var(--space-5);
  }
  input[type="radio"],
  input[type="checkbox"] {
    margin: 0;
    accent-color: var(--accent-solid);
  }

  .swatches {
    display: flex;
    gap: var(--space-2);
  }
  .swatch {
    position: relative;
    cursor: pointer;
  }
  .swatch input {
    position: absolute;
    opacity: 0;
  }
  .chip {
    display: block;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-sm);
    background: conic-gradient(var(--d) 0 25%, var(--l) 0 50%, var(--d) 0 75%, var(--l) 0);
    box-shadow: 0 0 0 1px var(--border);
  }
  .swatch input:checked + .chip {
    box-shadow:
      0 0 0 2px var(--bg-elevated),
      0 0 0 4px var(--accent);
  }
  .swatch input:focus-visible + .chip {
    outline: 2px solid var(--focus-ring);
    outline-offset: 4px;
  }
  .speed {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .speed input {
    width: 9rem;
    margin: 0;
    accent-color: var(--accent-solid);
  }
  .speed input.num {
    width: 5rem;
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
  }
  .speed-name {
    min-width: 5.5rem;
    color: var(--text-secondary);
  }
  .sound-file {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .file-name {
    min-width: 0;
    margin-right: var(--space-1);
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sample {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    font-size: var(--text-md);
  }
  .uni {
    font-family: var(--font-sans), "Segoe UI Symbol";
  }
  .warn {
    color: var(--warning);
  }
  .hint {
    font-size: var(--text-xs);
  }

  @media (max-width: 640px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
