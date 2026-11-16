<script lang="ts">
  // Fenêtre principale, sur le modèle des logiciels de bases de parties :
  // menus et barre d'outils en haut, puis l'échiquier, la notation et les
  // informations de la partie, la liste des parties en dessous, la barre d'état
  // en bas. La partie sélectionnée dans la liste s'affiche aussitôt.
  //
  // Clavier : la liste garde ↑ ↓ Page↑ Page↓ Origine Fin quand elle a le focus ;
  // ← → parcourent la partie de partout. Hors de la liste : ↑ ↓ début et fin,
  // Page↑ Page↓ partie précédente ou suivante. Échap rend le focus à la liste.
  import { goto } from "$app/navigation";
  import { onMount, tick } from "svelte";
  import GameList from "$lib/components/games/GameList.svelte";
  import BoardPanel from "$lib/components/game/BoardPanel.svelte";
  import NotationPanel from "$lib/components/game/NotationPanel.svelte";
  import InfoPanel from "$lib/components/game/InfoPanel.svelte";
  import ImportDialog from "$lib/components/import/ImportDialog.svelte";
  import MenuBar, { type Menu } from "$lib/components/shell/MenuBar.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import SetupDialog from "$lib/components/shell/SetupDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import { getDatabaseInfo, getGame, inTauri } from "$lib/api";
  import { GameSession, blankGame } from "$lib/game/session.svelte";
  import { layout, layoutDefaults, resetLayout } from "$lib/layout.svelte";
  import { rowHeight, settings } from "$lib/settings.svelte";
  import type { DatabaseInfo, GameQuery } from "$lib/chess/types";

  const fmt = (n: number) => n.toLocaleString("fr-FR");

  // --- Base ---
  let info = $state<DatabaseInfo | null>(null);
  let infoError = $state("");
  let query = $state<GameQuery>({ player: "", white: "", black: "", event: "", sort: "id", descending: false });
  let total = $state<number | null>(null);
  const filtered = $derived(!!(query.player || query.white || query.black || query.event));

  async function loadInfo() {
    try {
      info = await getDatabaseInfo();
      infoError = "";
    } catch (e) {
      infoError = String(e);
    }
  }
  onMount(loadInfo);

  const clearFilters = () => (query = { ...query, player: "", white: "", black: "", event: "" });

  // --- Import ---
  let importer: ImportDialog;
  let task = $state("");
  function onImported() {
    loadInfo();
    list.refresh();
  }

  // --- Partie affichée : celle sélectionnée dans la liste ---
  let list: GameList;
  const session = new GameSession();
  let selection = $state<{ id: number; index: number } | null>(null);
  let loadingGame = $state(false);
  let gameError = $state("");
  let request = 0;
  let loadTimer: ReturnType<typeof setTimeout> | undefined;

  function onSelect(id: number, index: number) {
    selection = { id, index };
    // Déjà affichée (une nouvelle partie ou une position saisie, elles, sont remplacées).
    if (session.game?.header.id === id) return;
    // Petite attente : en maintenant ↓ dans la liste, seule la dernière partie est chargée.
    clearTimeout(loadTimer);
    const n = ++request;
    loadTimer = setTimeout(async () => {
      loadingGame = true;
      try {
        const g = await getGame(id);
        if (n !== request) return;
        session.load(g);
        gameError = "";
      } catch (e) {
        if (n === request) gameError = String(e);
      } finally {
        if (n === request) loadingGame = false;
      }
    }, 60);
  }

  $effect(() => {
    session.variationMenu = settings.variationMenu;
  });

  /** Partie hors base, à jouer à la souris : depuis le début ou une position saisie. */
  function showBlank(fen?: string, title?: string) {
    clearTimeout(loadTimer);
    request++;
    loadingGame = false;
    gameError = "";
    session.load(blankGame(fen, title));
    focusGame();
  }

  // Liste vide (base vide, filtres sans résultat) : plus de partie affichée.
  $effect(() => {
    if (total === 0 && !session.blank) {
      clearTimeout(loadTimer);
      request++;
      selection = null;
      session.load(null);
      loadingGame = false;
    }
  });

  const hasPrev = $derived(!!selection && selection.index > 0);
  const hasNext = $derived(!!selection && total !== null && selection.index < total - 1);
  const stepGame = (delta: number) => selection && list.selectAt(selection.index + delta);

  // --- Focus ---
  let gameArea: HTMLElement;
  let search: HTMLInputElement;
  const focusList = () => list?.focus();
  const focusGame = () => gameArea?.focus({ preventScroll: true });

  // --- Presse-papiers ---
  let flash = $state("");
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string) {
    flash = text;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flash = ""), 2500);
  }
  async function copyFen() {
    const fen = session.node?.fen;
    if (!fen) return;
    try {
      await navigator.clipboard.writeText(fen);
      say("Position copiée (FEN)");
    } catch {
      say("Impossible de copier la position");
    }
  }

  // --- Dialogues ---
  let settingsOpen = $state(false);
  let setupOpen = $state(false);
  let helpOpen = $state(false);
  let aboutOpen = $state(false);

  // --- Menus ---
  let menubar: MenuBar;
  const hasGame = $derived(!!session.game);
  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Importer un PGN…", shortcut: "Ctrl+I", run: () => importer.start(), disabled: !!task },
        "separator",
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
      ],
    },
    {
      label: "Édition",
      items: [
        { label: "Copier la position (FEN)", shortcut: "Ctrl+Maj+C", run: copyFen, disabled: !hasGame },
        "separator",
        { label: "Rechercher un joueur", shortcut: "Ctrl+F", run: () => search.focus() },
        { label: "Effacer les filtres", run: clearFilters, disabled: !filtered },
      ],
    },
    {
      label: "Partie",
      items: [
        { label: "Nouvelle partie", shortcut: "Ctrl+N", run: () => showBlank() },
        { label: "Saisir une position…", shortcut: "Ctrl+E", run: () => (setupOpen = true) },
        "separator",
        { label: "Partie précédente", shortcut: "Page↑", run: () => stepGame(-1), disabled: !hasPrev },
        { label: "Partie suivante", shortcut: "Page↓", run: () => stepGame(1), disabled: !hasNext },
        "separator",
        { label: "Début", shortcut: "Origine", run: session.start, disabled: session.atStart },
        { label: "Coup précédent", shortcut: "←", run: session.back, disabled: session.atStart },
        { label: "Coup suivant", shortcut: "→", run: session.forward, disabled: session.atEnd },
        { label: "Fin de la ligne", shortcut: "Fin", run: session.end, disabled: session.atEnd },
        { label: "Reprendre le coup", shortcut: "Clic droit", run: session.undo, disabled: session.atStart },
        { label: "Variante précédente", shortcut: "Maj+↑", run: () => session.sibling(-1), disabled: !hasGame },
        { label: "Variante suivante", shortcut: "Maj+↓", run: () => session.sibling(1), disabled: !hasGame },
        "separator",
        { label: "Retourner l'échiquier", shortcut: "F", run: session.flip },
      ],
    },
    {
      label: "Affichage",
      items: [
        { label: "Liste des parties", run: () => (layout.showList = !layout.showList), checked: layout.showList },
        { label: "Informations", run: () => (layout.showInfo = !layout.showInfo), checked: layout.showInfo },
        "separator",
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        { label: "Réinitialiser la disposition", run: resetLayout },
      ],
    },
    {
      label: "Aide",
      items: [
        { label: "Raccourcis clavier", shortcut: "F1", run: () => (helpOpen = true) },
        ...(import.meta.env.DEV ? [{ label: "Design system (développement)", run: () => goto("/design") }] : []),
        "separator",
        { label: "À propos de Chess DB", run: () => (aboutOpen = true) },
      ],
    },
  ]);

  // --- Menu des variantes : ses touches passent avant la liste et les champs ---
  function onKeydownCapture(e: KeyboardEvent) {
    if (!session.choice || e.ctrlKey || e.altKey || e.metaKey) return;
    if ((e.target as Element | null)?.closest?.("dialog, [role='menubar']")) return;
    const actions: Record<string, () => void> = {
      ArrowDown: () => session.moveChoice(1),
      ArrowUp: () => session.moveChoice(-1),
      Enter: () => session.confirm(),
      ArrowRight: () => session.confirm(),
      ArrowLeft: session.cancelChoice,
      Escape: session.cancelChoice,
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    }
  }

  // --- Raccourcis de la fenêtre ---
  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const inField = !!t?.closest("input, textarea, select, [contenteditable]");
    const ctrl = e.ctrlKey || e.metaKey;

    // Raccourcis valables partout, y compris dans un champ.
    const global: Record<string, () => void> = {
      "Ctrl+i": () => !task && importer.start(),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+f": () => (search.focus(), search.select()),
      "Ctrl+Shift+C": copyFen,
      "Ctrl+n": () => showBlank(),
      "Ctrl+e": () => (setupOpen = true),
      F1: () => (helpOpen = true),
      F10: () => menubar.focusMenu(),
    };
    const combo = (ctrl ? "Ctrl+" : "") + (e.shiftKey && ctrl ? "Shift+" : "") + e.key;
    if (global[combo]) {
      e.preventDefault();
      global[combo]();
      return;
    }
    if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
      return;
    }
    if (inField) {
      if (e.key === "Escape") focusList();
      return;
    }
    if (ctrl || e.altKey) return;

    const key = (e.shiftKey && e.key.startsWith("Arrow") ? "Shift+" : "") + e.key;
    const actions: Record<string, (() => void) | undefined> = {
      ArrowLeft: session.back,
      ArrowRight: session.forward,
      ArrowUp: session.start,
      ArrowDown: session.end,
      Home: session.start,
      End: session.end,
      "Shift+ArrowUp": () => session.sibling(-1),
      "Shift+ArrowDown": () => session.sibling(1),
      f: session.flip,
      F: session.flip,
      PageUp: () => stepGame(-1),
      PageDown: () => stepGame(1),
      Escape: focusList,
    };
    const action = actions[key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // --- Disposition ---
  let wsW = $state(0);
  let wsH = $state(0);
  const LIST_MIN = 180; // en-têtes et filtres + 5 lignes environ
  const NOTATION_MIN = 260;
  const CONTROLS = 34; // boutons sous l'échiquier + marges
  const topH = $derived(layout.showList ? Math.max(200, Math.min(layout.topHeight, wsH - LIST_MIN)) : wsH);
  const infoW = $derived(layout.showInfo ? Math.max(180, Math.min(layout.infoWidth, 480)) : 0);
  // La colonne de l'échiquier ne dépasse pas le carré que permet la hauteur.
  const boardMax = $derived(Math.max(200, Math.min(wsW - infoW - NOTATION_MIN, topH - CONTROLS + 16)));
  const boardW = $derived(Math.max(200, Math.min(layout.boardWidth, boardMax)));

  const dbName = $derived(info?.path.split(/[\\/]/).filter(Boolean).slice(-2).join("\\") ?? "");
  const gameMessage = $derived(
    gameError
      ? `Impossible d'ouvrir la partie : ${gameError}`
      : loadingGame && !session.game
        ? "Ouverture de la partie…"
        : !session.game && total === 0
          ? filtered
            ? "Aucune partie ne correspond aux filtres."
            : "La base est vide."
          : "",
  );
</script>

<svelte:window onkeydown={onKeydown} onkeydowncapture={onKeydownCapture} />

<div class="app">
  <header class="top">
    <MenuBar bind:this={menubar} {menus} />

    <div class="toolbar" role="toolbar" aria-label="Outils">
      <button class="tool labelled" onclick={() => importer.start()} disabled={!!task} title="Importer un PGN (Ctrl+I)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" /></svg>
        Importer
      </button>
      <span class="sep" aria-hidden="true"></span>
      <button class="tool" onclick={() => stepGame(-1)} disabled={!hasPrev} aria-label="Partie précédente" title="Partie précédente (Page↑)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 10 8 5.5l4.5 4.5" /></svg>
      </button>
      <button class="tool" onclick={() => stepGame(1)} disabled={!hasNext} aria-label="Partie suivante" title="Partie suivante (Page↓)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 6 8 10.5 12.5 6" /></svg>
      </button>
      <span class="sep" aria-hidden="true"></span>
      <button class="tool" onclick={session.flip} aria-label="Retourner l'échiquier" title="Retourner l'échiquier (F)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 2.5v10.5M2.5 10.5 5 13l2.5-2.5M11 13.5V3M8.5 5.5 11 3l2.5 2.5" /></svg>
      </button>
      <button class="tool" onclick={() => (setupOpen = true)} aria-label="Saisir une position" title="Saisir une position (Ctrl+E)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2.5" y="2.5" width="11" height="11" rx="1" /><path d="M2.5 6.2h11M2.5 9.8h11M6.2 2.5v11M9.8 2.5v11" /></svg>
      </button>
      <button class="tool" onclick={copyFen} disabled={!hasGame} aria-label="Copier la position (FEN)" title="Copier la position, en FEN (Ctrl+Maj+C)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5" /><path d="M10.5 3.5v-.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h.5" /></svg>
      </button>

      <label class="search">
        <span class="visually-hidden">Rechercher un joueur</span>
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
        <input
          bind:this={search}
          type="search"
          placeholder="Joueur, Blancs ou Noirs (Ctrl+F)"
          bind:value={query.player}
          spellcheck="false"
          autocomplete="off"
        />
      </label>
      {#if filtered}
        <button class="tool labelled" onclick={clearFilters} title="Effacer tous les filtres de la liste">Effacer les filtres</button>
      {/if}

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
  </header>

  {#if info?.notice}
    <p class="notice" role="status">{info.notice}</p>
  {/if}

  <main class="workspace" bind:clientWidth={wsW} bind:clientHeight={wsH}>
    <div
      class="game"
      style:height="{topH}px"
      bind:this={gameArea}
      tabindex="-1"
      role="group"
      aria-label="Partie affichée"
    >
      <div class="pane board" style:width="{boardW}px">
        <BoardPanel {session} />
      </div>
      <Splitter
        orientation="vertical"
        bind:size={layout.boardWidth}
        min={200}
        max={boardMax}
        defaultSize={layoutDefaults.boardWidth}
        label="Largeur de l'échiquier"
      />
      <div class="pane notation">
        <NotationPanel {session} message={gameMessage} error={!!gameError} />
      </div>
      {#if layout.showInfo}
        <Splitter
          orientation="vertical"
          bind:size={layout.infoWidth}
          min={180}
          max={480}
          defaultSize={layoutDefaults.infoWidth}
          after
          label="Largeur du panneau Informations"
        />
        <div class="pane info" style:width="{infoW}px">
          <InfoPanel game={session.game} />
        </div>
      {/if}
    </div>

    {#if layout.showList}
      <Splitter
        orientation="horizontal"
        bind:size={layout.topHeight}
        min={200}
        max={wsH - LIST_MIN}
        defaultSize={layoutDefaults.topHeight}
        label="Hauteur de la zone partie"
      />
    {/if}
    <!-- La liste reste montée quand elle est masquée : sélection, filtres et tri sont conservés. -->
    <div class="pane list" hidden={!layout.showList}>
      <GameList
        bind:this={list}
        bind:query
        bind:total
        rowHeight={rowHeight(settings.listDensity)}
        onselect={onSelect}
        onopen={focusGame}
      />
    </div>
  </main>

  <footer class="status" aria-label="Barre d'état">
    <span class="cell db" title={info?.path ?? ""}>
      {#if infoError}
        <span class="error">{infoError}</span>
      {:else if info}
        Base {dbName}
      {/if}
    </span>
    <span class="cell tabular" aria-live="polite">
      {#if info && total !== null}
        {#if filtered}{fmt(total)} sur {fmt(info.games)} parties (filtre){:else}{fmt(info.games)} parties{/if}
      {/if}
    </span>
    <span class="cell tabular">
      {#if selection && total}Partie {fmt(selection.index + 1)} sur {fmt(total)}{/if}
    </span>
    <span class="cell grow" aria-live="polite">{flash}</span>
    <span class="cell task" aria-live="polite">
      {#if task}
        <span class="spinner" aria-hidden="true"></span>{task}
      {:else if !inTauri}
        <span class="muted">Aperçu hors de l'app : base fictive</span>
      {:else}
        <span class="muted">Prêt</span>
      {/if}
    </span>
  </footer>
</div>

<ImportDialog bind:this={importer} bind:status={task} onimported={onImported} />
<SettingsDialog bind:open={settingsOpen} />
<SetupDialog
  bind:open={setupOpen}
  initial={session.node?.fen}
  onapply={(fen) => showBlank(fen, "Position saisie")}
/>

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="34rem">
  <dl class="keys">
    <dt><kbd>←</kbd> <kbd>→</kbd></dt><dd>Coup précédent, coup suivant</dd>
    <dt><kbd>↑</kbd> <kbd>↓</kbd> · <kbd>Origine</kbd> <kbd>Fin</kbd></dt><dd>Début, fin de la ligne (hors de la liste)</dd>
    <dt><kbd>Maj</kbd>+<kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Variante précédente, suivante au même coup</dd>
    <dt>Molette</dt><dd>Sur l'échiquier : avancer ou reculer d'un coup</dd>
    <dt><kbd>F</kbd></dt><dd>Retourner l'échiquier</dd>
    <dt>Clic, glisser</dt><dd>Sur l'échiquier : jouer un coup (un coup absent de la partie devient une variante provisoire)</dd>
    <dt>Clic droit</dt><dd>Sur l'échiquier : reprendre le coup ; glisser : flèche, <kbd>Ctrl</kbd>+clic droit : cercle (<kbd>Maj</kbd> rouge, <kbd>Alt</kbd> bleu)</dd>
    <dt>Menu des variantes</dt><dd>Molette ou <kbd>↑</kbd> <kbd>↓</kbd> pour choisir, <kbd>Entrée</kbd> ou <kbd>→</kbd> pour jouer, <kbd>Échap</kbd> ou <kbd>←</kbd> pour fermer</dd>
    <dt><kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>Partie précédente, suivante (dans la liste : page par page)</dd>
    <dt><kbd>Entrée</kbd></dt><dd>Dans la liste : passer à la partie (↑ ↓ y vont au début et à la fin)</dd>
    <dt><kbd>Échap</kbd></dt><dd>Revenir à la liste</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>F</kbd></dt><dd>Rechercher un joueur</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>I</kbd></dt><dd>Importer un PGN</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie (jouer depuis la position initiale)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>E</kbd></dt><dd>Saisir une position</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd></dt><dd>Copier la position (FEN)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>,</kbd></dt><dd>Paramètres</dd>
    <dt><kbd>F10</kbd> · <kbd>Alt</kbd>+lettre</dt><dd>Menus (<kbd>Alt</kbd>+<kbd>F</kbd> Fichier, <kbd>Alt</kbd>+<kbd>P</kbd> Partie…)</dd>
  </dl>
</Dialog>

<Dialog title="À propos de Chess DB" bind:open={aboutOpen}>
  <p>Chess DB, version 0.1. Base de parties d'échecs : import PGN, liste filtrable, notation complète.</p>
  <p class="muted">Figurines Alpha et Merida, voir les licences dans le dossier des figurines.</p>
</Dialog>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .top,
  .notice,
  .status {
    flex: none;
  }

  /* --- Menus et barre d'outils --- */
  .top {
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }
  .top :global(.menubar) {
    height: 28px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-0-5);
    height: 36px;
    padding: 0 var(--space-2);
    border-top: 1px solid var(--border-subtle);
  }
  .tool {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1-5);
    min-width: 28px;
    height: 28px;
    padding: 0 var(--space-1-5);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    white-space: nowrap;
    cursor: pointer;
  }
  .tool.labelled {
    padding: 0 var(--space-2);
  }
  .tool:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .tool:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .tool svg {
    width: 16px;
    height: 16px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .push {
    margin-left: auto;
  }
  .sep {
    width: 1px;
    height: 18px;
    margin: 0 var(--space-1-5);
    background: var(--border);
  }

  .search {
    position: relative;
    flex: 0 1 20rem;
    display: flex;
    align-items: center;
    margin-left: var(--space-3);
  }
  .search svg {
    position: absolute;
    left: var(--space-2);
    width: 14px;
    height: 14px;
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
    stroke-linecap: round;
    pointer-events: none;
  }
  .search input {
    width: 100%;
    height: 26px;
    padding: 0 var(--space-2) 0 calc(var(--space-2) + 14px + var(--space-2));
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }
  .search input::placeholder {
    color: var(--text-muted);
  }

  .notice {
    padding: var(--space-1-5) var(--space-3);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--warning-subtle);
    font-size: var(--text-sm);
  }

  /* --- Panneaux --- */
  .workspace {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .game {
    display: flex;
    flex: none;
    min-height: 0;
  }
  .game:focus {
    outline: none;
  }
  .game:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .pane {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .pane.board {
    flex: none;
  }
  .pane.notation {
    flex: 1;
  }
  .pane.info {
    flex: none;
  }
  .pane.list {
    flex: 1;
    overflow-x: auto;
    border-top: 1px solid var(--border);
  }
  .pane.list[hidden] {
    display: none;
  }

  /* --- Barre d'état --- */
  .status {
    display: flex;
    align-items: center;
    height: 24px;
    padding: 0 var(--space-1);
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    white-space: nowrap;
  }
  .cell {
    padding: 0 var(--space-2);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cell:not(:empty) + .cell:not(:empty) {
    border-left: 1px solid var(--border);
  }
  .db {
    max-width: 22rem;
  }
  .grow {
    flex: 1;
  }
  .task {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
  }
  .error {
    color: var(--danger);
  }
  .spinner {
    width: 10px;
    height: 10px;
    border: 1.5px solid var(--border-strong);
    border-top-color: var(--accent);
    border-radius: var(--radius-full);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .keys {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-2) var(--space-4);
    margin: 0;
    font-size: var(--text-sm);
  }
  .keys dt {
    white-space: nowrap;
    color: var(--text-secondary);
  }
  .keys dd {
    margin: 0;
  }
</style>
