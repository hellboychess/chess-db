<script lang="ts">
  // Fenêtre Paramètres : chaque changement s'applique et s'enregistre aussitôt.
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Board from "$lib/components/board/Board.svelte";
  import { pieceSets, type PieceSetId } from "$lib/chess/pieces";
  import { getLibrary, inTauri, pickSoundFile } from "$lib/api";
  import { decodeSound, playSound, soundKinds, soundNames } from "$lib/sound";
  import type { BaseSummary } from "$lib/chess/types";
  import {
    boardColorNames,
    defaults,
    FIGURINE_CB_FONT,
    figurineCbInstalled,
    pieceSpeeds,
    settings,
    type BoardColors,
    type SoundKind,
  } from "$lib/settings.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();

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

  // --- Sons des pièces ---
  let soundError = $state("");
  const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
  // Toujours un nouvel objet : `defaults.soundFiles` ne doit jamais être modifié.
  const setSoundFile = (kind: SoundKind, path: string) => (settings.soundFiles = { ...settings.soundFiles, [kind]: path });
  async function chooseSound(kind: SoundKind) {
    const path = await pickSoundFile(soundNames[kind]);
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

<Dialog title="Paramètres" bind:open width="40rem">
  <div class="layout">
    <div class="fields">
      <fieldset>
        <legend>Thème de l'interface</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.theme} value="dark" /> Sombre</label>
          <label><input type="radio" bind:group={settings.theme} value="light" /> Clair</label>
        </div>
      </fieldset>

      <fieldset>
        <legend>Échiquier</legend>
        <label class="row">
          <span>Figurines</span>
          <select bind:value={settings.pieceSet}>
            {#each Object.entries(pieceSets) as [id, set] (id)}
              <option value={id as PieceSetId}>{set.name}</option>
            {/each}
          </select>
        </label>
        <div class="row" role="radiogroup" aria-label="Couleurs des cases">
          <span>Cases</span>
          <div class="swatches">
            {#each Object.entries(boardColorNames) as [id, name] (id)}
              {@const [light, dark] = swatches[id as BoardColors]}
              <label class="swatch" title={name}>
                <input type="radio" bind:group={settings.boardColors} value={id} aria-label={name} />
                <span class="chip" style:--l={light} style:--d={dark}></span>
              </label>
            {/each}
          </div>
        </div>
        <label class="check"><input type="checkbox" bind:checked={settings.coordinates} /> Coordonnées sur les bords</label>
        <label class="check"
          ><input type="checkbox" bind:checked={settings.rightClickUndo} /> Clic droit pour reprendre le coup (sinon : cercle, comme sur lichess)</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.boardGlyphs} /> Signes d'appréciation du coup sur l'échiquier (!!, !, !?, ?!, ?, ?? en couleur, comme lichess)</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.autoQueen} /> Promotion automatique en dame (sinon : choix de la pièce)</label
        >
        <label class="check"
          ><input type="checkbox" bind:checked={settings.bestArrow} /> Flèche du meilleur coup (moteur en marche, coups jugés par l'analyse)</label
        >
        <label class="row">
          <span>Glissement</span>
          <span class="speed">
            <input
              type="range"
              min="0"
              max={pieceSpeeds.length - 1}
              step="1"
              value={speedIndex}
              oninput={(e) => setSpeed(Number(e.currentTarget.value))}
              aria-valuetext={pieceSpeeds[speedIndex].name}
            />
            <span class="speed-name">{pieceSpeeds[speedIndex].name}</span>
          </span>
        </label>
      </fieldset>

      <fieldset>
        <legend>Notation (fenêtre Partie)</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.notation} value="columns" /> En colonnes</label>
          <label><input type="radio" bind:group={settings.notation} value="inline" /> En ligne</label>
        </div>
        <label class="row">
          <span title="Figurines et signes de la notation">Police</span>
          <select bind:value={settings.figurines}>
            <option value="unicode">Standard (Unicode)</option>
            <option value="figurinecb">{FIGURINE_CB_FONT} (ChessBase)</option>
          </select>
        </label>
        <p class="sample" aria-hidden="true">
          <span class="muted">Aperçu :</span>
          {#if settings.figurines === "figurinecb" && cbInstalled}
            <span><span class="cb">¤</span>f3 <span class="cb">¥</span>b5 <span class="cb">¦</span>e1 <span class="cb">£</span>d4 <span class="cb">¢</span>g1 <span class="cb">±</span> <span class="cb">ƒ</span> <span class="cb">…</span> <span class="cb">„</span></span>
          {:else}
            <span class="uni">♘f3 ♗b5 ♖e1 ♕d4 ♔g1 ± ↑ ∆ ⇆</span>
          {/if}
        </p>
        {#if settings.figurines === "figurinecb" && !cbInstalled}
          <p class="hint warn">
            La police {FIGURINE_CB_FONT} n'est pas installée sur cet ordinateur : les figurines standard
            sont employées. Installez-la (elle est fournie avec ChessBase), puis rouvrez la fenêtre.
          </p>
        {/if}
      </fieldset>

      <fieldset>
        <legend>Son</legend>
        <label class="check"><input type="checkbox" bind:checked={settings.sound} /> Son à chaque coup</label>
        <label class="row">
          <span>Volume</span>
          <span class="speed">
            <input
              type="range"
              min="0"
              max="100"
              step="5"
              bind:value={settings.soundVolume}
              disabled={!settings.sound}
              onchange={() => playSound("move", true)}
              aria-valuetext={`${settings.soundVolume} %`}
            />
            <span class="speed-name tabular">{settings.soundVolume} %</span>
          </span>
        </label>
        {#each soundKinds as kind (kind)}
          {@const file = settings.soundFiles[kind]}
          <div class="row">
            <span>{soundNames[kind]}</span>
            <span class="sound-file">
              <span class="file-name" title={file || "Son intégré"}>{file ? fileName(file) : "Intégré (bois)"}</span>
              <Button compact variant="ghost" onclick={() => playSound(kind, true)}>Essayer</Button>
              {#if inTauri}
                <Button compact variant="ghost" onclick={() => chooseSound(kind)}>Choisir…</Button>
              {/if}
              {#if file}
                <Button compact variant="ghost" onclick={() => (setSoundFile(kind, ""), (soundError = ""))}>Son intégré</Button>
              {/if}
            </span>
          </div>
        {/each}
        {#if soundError}<p class="hint warn">{soundError}</p>{/if}
      </fieldset>

      <fieldset>
        <legend>Navigation</legend>
        <label class="check">
          <input type="checkbox" bind:checked={settings.variationMenu} />
          Choisir la variante en avançant (molette, →)
        </label>
      </fieldset>

      <fieldset>
        <legend>Liste des parties</legend>
        <div class="segmented">
          <label><input type="radio" bind:group={settings.listDensity} value="compact" /> Compacte</label>
          <label><input type="radio" bind:group={settings.listDensity} value="comfortable" /> Aérée</label>
        </div>
      </fieldset>

      <fieldset>
        <legend>Bases</legend>
        <label class="check">
          <input type="checkbox" bind:checked={settings.autoIndex} />
          Construire l'index des positions automatiquement
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={settings.exportEvals} />
          Export PGN : évaluations des parties analysées ([%eval], lu par lichess)
        </label>
        <label class="row">
          <span>Base de référence</span>
          <select bind:value={settings.referenceBase}>
            <option value="">Base de la partie affichée</option>
            {#each bases as b (b.path)}
              <option value={b.path}>{b.name}</option>
            {/each}
            {#if settings.referenceBase && !bases.some((b) => b.path === settings.referenceBase)}
              <option value={settings.referenceBase}>{settings.referenceBase}</option>
            {/if}
          </select>
        </label>
        <p class="muted hint">
          À l'ouverture d'une base et après chaque import. L'index sert à la recherche de position et aux noms
          d'ouvertures ; il occupe environ 400 Mo par million de parties. Désactivé, il se construit à la première
          recherche de position ou depuis Fichier › Maintenance de la base. La base de référence alimente l'arbre
          d'ouvertures et la zone Référence de la fenêtre Partie.
        </p>
      </fieldset>

      <p class="muted hint">La taille de l'échiquier se règle en déplaçant les séparateurs entre les panneaux.</p>
    </div>

    <div class="preview" aria-hidden="true">
      <Board
        fen={preview}
        pieceSet={settings.pieceSet}
        coordinates={settings.coordinates}
        lastMove="d1h5"
        drawable={false}
        animate={false}
        label="Aperçu"
      />
    </div>
  </div>

  {#snippet actions()}
    <Button variant="ghost" onclick={() => Object.assign(settings, structuredClone(defaults))}>Valeurs par défaut</Button>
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
