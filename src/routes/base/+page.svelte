<script lang="ts">
  // Fenêtre Base : deux onglets, Parties (la liste des parties de la base) et
  // Joueurs (liste des joueurs ; pour le joueur choisi, ses tournois et ses
  // parties). Sur le côté, un aperçu de la partie sélectionnée dans l'onglet
  // affiché (ligne principale, à la molette ou aux petits boutons).
  // Le clavier reste aux listes (↑ ↓ Page↑ Page↓ Origine Fin) ; Entrée ou un
  // double-clic ouvrent la partie dans une nouvelle fenêtre.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import GameList from "$lib/components/games/GameList.svelte";
  import PreviewPanel from "$lib/components/game/PreviewPanel.svelte";
  import PlayerList from "$lib/components/players/PlayerList.svelte";
  import PlayerPanel from "$lib/components/players/PlayerPanel.svelte";
  import ImportDialog from "$lib/components/import/ImportDialog.svelte";
  import MenuBar, { type Menu } from "$lib/components/shell/MenuBar.svelte";
  import { windowMenu } from "$lib/windowMenu.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import {
    getDatabaseInfo,
    getGame,
    inTauri,
    onBaseChanged,
    openGameWindow,
    setWindowTitle,
    showHome,
    windowParams,
  } from "$lib/api";
  import { persistedLayout } from "$lib/layout.svelte";
  import { rowHeight, settings } from "$lib/settings.svelte";
  import type { DatabaseInfo, Game, GameQuery, PlayerRow } from "$lib/chess/types";

  const fmt = (n: number) => n.toLocaleString("fr-FR");
  const defaults = { previewWidth: 340, showPreview: true, playersTab: false, playersWidth: 400, eventsHeight: 200 };
  const layout = persistedLayout("base", defaults);

  // --- Base affichée ---
  let base = $state("");
  let info = $state<DatabaseInfo | null>(null);
  let infoError = $state("");
  let query = $state<GameQuery>({ player: "", white: "", black: "", event: "", annotated: false, outcome: null, sort: "id", descending: false });
  let total = $state<number | null>(null);
  const filtered = $derived(
    !!(query.player || query.white || query.black || query.event || query.annotated || (query.player?.trim() && query.outcome)),
  );

  async function loadInfo() {
    if (!base) return;
    try {
      info = await getDatabaseInfo(base);
      infoError = "";
      setWindowTitle(`${info.name} — ${fmt(info.games)} partie${info.games > 1 ? "s" : ""}`);
    } catch (e) {
      infoError = String(e);
    }
  }

  onMount(() => {
    windowParams<{ base: string | null }>().then((p) => {
      if (!p?.base) {
        infoError = "Aucune base indiquée pour cette fenêtre.";
        return;
      }
      base = p.base;
      loadInfo();
    });
    const stop = onBaseChanged((changed) => {
      if (changed === base) {
        loadInfo();
        list?.refresh();
        playerList?.refresh();
        playerPanel?.refresh();
      }
    });
    return () => void stop.then((f) => f());
  });

  const clearFilters = () => (query = { ...query, player: "", white: "", black: "", event: "", annotated: false, outcome: null });

  // --- Import ---
  let importer: ImportDialog;
  let task = $state("");

  // --- Onglets ---
  const playersTab = $derived(layout.value.playersTab);
  // L'onglet Joueurs n'est construit qu'à sa première ouverture (statistiques calculées à ce moment).
  let playersVisited = $state(false);
  $effect(() => {
    if (playersTab) playersVisited = true;
  });
  const showTab = (players: boolean) => (layout.value.playersTab = players);

  /** Flèches gauche / droite entre les onglets (motif ARIA « tabs »). */
  function tabKey(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    showTab(!playersTab);
    document.getElementById(layout.value.playersTab ? "tab-players" : "tab-games")?.focus();
  }

  // --- Onglet Joueurs ---
  let playerList = $state<PlayerList>();
  let playerPanel = $state<PlayerPanel>();
  let player = $state.raw<PlayerRow | null>(null);
  let playerTimer: ReturnType<typeof setTimeout> | undefined;
  function onSelectPlayer(p: PlayerRow) {
    clearTimeout(playerTimer);
    // Petite attente : en maintenant ↓ dans la liste, seul le dernier joueur est chargé.
    playerTimer = setTimeout(() => {
      if (player?.id !== p.id) {
        player = p;
        selections.players = null;
      }
    }, 60);
  }

  // --- Aperçu de la partie sélectionnée (celle de l'onglet affiché) ---
  type Selection = { id: number; index: number };
  let list = $state<GameList>();
  let selections = $state<{ games: Selection | null; players: Selection | null }>({ games: null, players: null });
  const selection = $derived(playersTab ? selections.players : selections.games);
  const onSelect = (tab: "games" | "players") => (id: number, index: number) => {
    selections[tab] = { id, index };
  };
  let preview = $state.raw<Game | null>(null);
  let previewError = $state("");
  let request = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const sel = selection;
    clearTimeout(timer);
    const n = ++request;
    if (!sel) {
      preview = null;
      previewError = "";
      return;
    }
    if (preview?.header.id === sel.id) return;
    // Petite attente : en maintenant ↓ dans la liste, seule la dernière partie est chargée.
    timer = setTimeout(async () => {
      try {
        const g = await getGame(base, sel.id);
        if (n === request) {
          preview = g;
          previewError = "";
        }
      } catch (e) {
        if (n === request) previewError = String(e);
      }
    }, 60);
  });
  $effect(() => {
    if (total === 0) selections.games = null;
  });
  const previewMessage = $derived(
    previewError
      ? `Impossible de lire la partie : ${previewError}`
      : playersTab
        ? !player
          ? "Choisissez un joueur."
          : !preview
            ? "Chargement…"
            : ""
        : total === 0
          ? filtered
            ? "Aucune partie ne correspond aux filtres."
            : "La base est vide."
          : !preview
            ? "Chargement…"
            : "",
  );

  const openGame = (id: number) => openGameWindow({ base, id });

  // --- Dialogues et menus ---
  let settingsOpen = $state(false);
  let helpOpen = $state(false);
  let menubar: MenuBar;
  let search = $state<HTMLInputElement>();
  function focusSearch() {
    if (playersTab) {
      playerList?.focusFilter();
    } else {
      search?.focus();
      search?.select();
    }
  }

  async function closeWindow() {
    if (!inTauri) return goto("/");
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }

  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Accueil", run: showHome },
        { label: "Importer un PGN dans cette base…", shortcut: "Ctrl+I", run: () => importer.start(base, info?.name), disabled: !!task || !base },
        "separator",
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
        "separator",
        { label: "Fermer la fenêtre", shortcut: "Ctrl+W", run: closeWindow },
      ],
    },
    {
      label: "Édition",
      items: [
        { label: "Rechercher un joueur", shortcut: "Ctrl+F", run: focusSearch },
        { label: "Effacer les filtres", run: clearFilters, disabled: !filtered || playersTab },
      ],
    },
    {
      label: "Partie",
      items: [
        { label: "Ouvrir la partie", shortcut: "Entrée", run: () => selection && openGame(selection.id), disabled: !selection },
        { label: "Nouvelle partie", shortcut: "Ctrl+N", run: () => openGameWindow({}) },
      ],
    },
    {
      label: "Affichage",
      items: [
        { label: "Parties", shortcut: "Ctrl+1", run: () => showTab(false), checked: !playersTab },
        { label: "Joueurs", shortcut: "Ctrl+2", run: () => showTab(true), checked: playersTab },
        "separator",
        { label: "Aperçu de la partie", run: () => (layout.value.showPreview = !layout.value.showPreview), checked: layout.value.showPreview },
        {
          label: "Liste aérée",
          run: () => (settings.listDensity = settings.listDensity === "compact" ? "comfortable" : "compact"),
          checked: settings.listDensity === "comfortable",
        },
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        { label: "Réinitialiser la disposition", run: layout.reset },
      ],
    },
    windowMenu(),
    {
      label: "Aide",
      items: [{ label: "Raccourcis clavier", shortcut: "F1", run: () => (helpOpen = true) }],
    },
  ]);

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const combo = (ctrl ? "Ctrl+" : "") + e.key;
    const actions: Record<string, () => void> = {
      "Ctrl+i": () => !task && base && importer.start(base, info?.name),
      "Ctrl+n": () => openGameWindow({}),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+f": focusSearch,
      "Ctrl+1": () => showTab(false),
      "Ctrl+2": () => showTab(true),
      "Ctrl+w": closeWindow,
      F1: () => (helpOpen = true),
      F10: () => menubar.focusMenu(),
    };
    if (actions[combo]) {
      e.preventDefault();
      actions[combo]();
    } else if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
    } else if (e.key === "Escape" && t?.closest("input")) {
      if (playersTab) playerList?.focus();
      else list?.focus();
    }
  }

  // --- Disposition ---
  let bodyW = $state(0);
  const previewMax = $derived(Math.max(240, Math.min(560, bodyW - 520)));
  const previewW = $derived(Math.max(240, Math.min(layout.value.previewWidth, previewMax)));
  let tabW = $state(0);
  const playersMax = $derived(Math.max(260, Math.min(640, tabW - 360)));
  const playersW = $derived(Math.max(260, Math.min(layout.value.playersWidth, playersMax)));
</script>

<svelte:window onkeydown={onKeydown} />

<div class="window">
  <header class="window-top">
    <MenuBar bind:this={menubar} {menus} />
    <div class="toolbar" role="toolbar" aria-label="Outils">
      <button class="tool labelled" onclick={showHome} title="Revenir à l'accueil (liste des bases)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 7.5 8 3l5.5 4.5M4 6.5V13h8V6.5" /></svg>
        Accueil
      </button>
      <button class="tool labelled" onclick={() => importer.start(base, info?.name)} disabled={!!task || !base} title="Importer un PGN dans cette base (Ctrl+I)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" /></svg>
        Importer
      </button>
      <span class="tool-sep" aria-hidden="true"></span>
      <button class="tool labelled" onclick={() => selection && openGame(selection.id)} disabled={!selection} title="Ouvrir la partie dans une nouvelle fenêtre (Entrée)">
        Ouvrir la partie
      </button>
      <button class="tool labelled" onclick={() => openGameWindow({})} title="Jouer une partie depuis la position initiale (Ctrl+N)">
        Nouvelle partie
      </button>

      {#if !playersTab}
        <label class="searchbox">
          <span class="visually-hidden">Rechercher un joueur</span>
          <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
          <input bind:this={search} type="search" placeholder="Joueur, Blancs ou Noirs (Ctrl+F)" bind:value={query.player} spellcheck="false" autocomplete="off" />
        </label>
        <select
          class="outcome"
          bind:value={query.outcome}
          disabled={!query.player?.trim()}
          aria-label="Résultat du joueur cherché"
          title={query.player?.trim() ? "Résultat du joueur cherché" : "Tapez d'abord un nom de joueur"}
        >
          <option value={null}>Toutes les parties</option>
          <option value="win">Victoires uniquement</option>
          <option value="loss">Défaites uniquement</option>
          <option value="draw">Parties nulles</option>
        </select>
        {#if filtered}
          <button class="tool labelled" onclick={clearFilters}>Effacer les filtres</button>
        {/if}
      {/if}

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
    <div class="tabs" role="tablist" aria-label="Contenu de la base">
      <button
        role="tab"
        id="tab-games"
        aria-controls="panel-games"
        aria-selected={!playersTab}
        tabindex={playersTab ? -1 : 0}
        class:active={!playersTab}
        onclick={() => showTab(false)}
        onkeydown={tabKey}
        title="Liste des parties (Ctrl+1)"
      >
        Parties{#if info}<span class="tab-count tabular">{fmt(info.games)}</span>{/if}
      </button>
      <button
        role="tab"
        id="tab-players"
        aria-controls="panel-players"
        aria-selected={playersTab}
        tabindex={playersTab ? 0 : -1}
        class:active={playersTab}
        onclick={() => showTab(true)}
        onkeydown={tabKey}
        title="Joueurs de la base, leurs tournois et leurs parties (Ctrl+2)"
      >
        Joueurs{#if info}<span class="tab-count tabular">{fmt(info.players)}</span>{/if}
      </button>
    </div>
  </header>

  {#if info?.notice}
    <p class="window-notice" role="status">{info.notice}</p>
  {/if}

  <main class="window-body" bind:clientWidth={bodyW}>
    <div class="list" id="panel-games" role="tabpanel" aria-labelledby="tab-games" hidden={playersTab}>
      {#if base}
        <GameList
          bind:this={list}
          {base}
          bind:query
          bind:total
          rowHeight={rowHeight(settings.listDensity)}
          onselect={onSelect("games")}
          onopen={(id) => openGame(id)}
        />
      {:else if infoError}
        <p class="error">{infoError}</p>
      {/if}
    </div>
    {#if playersVisited && base}
      <div class="players-tab" id="panel-players" role="tabpanel" aria-labelledby="tab-players" hidden={!playersTab} bind:clientWidth={tabW}>
        <div class="player-list" style:width="{playersW}px">
          <PlayerList
            bind:this={playerList}
            {base}
            rowHeight={rowHeight(settings.listDensity)}
            onselect={onSelectPlayer}
            onopen={() => playerPanel?.focusGames()}
          />
        </div>
        <Splitter
          orientation="vertical"
          bind:size={layout.value.playersWidth}
          min={260}
          max={playersMax}
          defaultSize={defaults.playersWidth}
          label="Largeur de la liste des joueurs"
        />
        <div class="player-detail">
          <PlayerPanel
            bind:this={playerPanel}
            {base}
            {player}
            bind:eventsHeight={layout.value.eventsHeight}
            defaultEventsHeight={defaults.eventsHeight}
            rowHeight={rowHeight(settings.listDensity)}
            onselect={onSelect("players")}
            onopen={openGame}
          />
        </div>
      </div>
    {/if}
    {#if layout.value.showPreview}
      <Splitter
        orientation="vertical"
        bind:size={layout.value.previewWidth}
        min={240}
        max={previewMax}
        defaultSize={defaults.previewWidth}
        after
        label="Largeur de l'aperçu"
      />
      <aside class="side" style:width="{previewW}px">
        <PreviewPanel game={preview} message={previewMessage} onopen={() => selection && openGame(selection.id)} />
      </aside>
    {/if}
  </main>

  <footer class="statusbar" aria-label="Barre d'état">
    <span class="cell" title={info?.path ?? ""}>
      {#if infoError}<span class="error">{infoError}</span>{:else if info}{info.name}{/if}
    </span>
    {#if playersTab}
      <span class="cell tabular">{#if info}{fmt(info.players)} joueurs{/if}</span>
      <span class="cell">{#if player}{player.name}{/if}</span>
    {:else}
      <span class="cell tabular" aria-live="polite">
        {#if info && total !== null}
          {#if filtered}{fmt(total)} sur {fmt(info.games)} parties (filtre){:else}{fmt(info.games)} parties{/if}
        {/if}
      </span>
      <span class="cell tabular">{#if selection && total}Partie {fmt(selection.index + 1)} sur {fmt(total)}{/if}</span>
    {/if}
    <span class="cell grow"></span>
    <span class="cell" aria-live="polite">
      {#if task}<span class="spinner" aria-hidden="true"></span>{task}{:else if !inTauri}<span class="muted">Aperçu hors de l'app : base fictive</span>{:else}<span class="muted">Prêt</span>{/if}
    </span>
  </footer>
</div>

<ImportDialog bind:this={importer} bind:status={task} onimported={() => (loadInfo(), list?.refresh(), playerList?.refresh(), playerPanel?.refresh())} />
<SettingsDialog bind:open={settingsOpen} />

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="34rem">
  <dl class="shortcuts">
    <dt><kbd>↑</kbd> <kbd>↓</kbd> <kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>Parcourir la liste</dd>
    <dt><kbd>Origine</kbd> <kbd>Fin</kbd></dt><dd>Première, dernière ligne</dd>
    <dt><kbd>Entrée</kbd> · double-clic</dt><dd>Ouvrir la partie dans une nouvelle fenêtre</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>1</kbd> · <kbd>Ctrl</kbd>+<kbd>2</kbd></dt><dd>Onglet Parties, onglet Joueurs</dd>
    <dt>Onglet Joueurs</dt><dd><kbd>Entrée</kbd> sur un joueur : passer à ses parties ; un clic sur un tournoi n'en garde que les parties</dd>
    <dt>Molette</dt><dd>Sur l'aperçu : avancer ou reculer dans la partie</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>F</kbd></dt><dd>Rechercher un joueur ; dans l'onglet Joueurs, filtrer par nom (<kbd>Échap</kbd> revient à la liste)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>I</kbd></dt><dd>Importer un PGN dans cette base</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>W</kbd></dt><dd>Fermer la fenêtre</dd>
    <dt><kbd>F10</kbd> · <kbd>Alt</kbd>+lettre</dt><dd>Menus</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Tab</kbd> · <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>Tab</kbd></dt><dd>Fenêtre suivante, précédente du programme</dd>
  </dl>
</Dialog>

<style>
  .list {
    flex: 1;
    min-width: 0;
    overflow-x: auto;
  }
  .list[hidden],
  .players-tab[hidden] {
    display: none;
  }
  .players-tab {
    flex: 1;
    display: flex;
    min-width: 0;
  }
  .player-list {
    flex: none;
    min-width: 0;
    border-right: 1px solid var(--border);
  }
  .player-detail {
    flex: 1;
    min-width: 0;
  }
  .side {
    flex: none;
    min-width: 0;
    border-left: 1px solid var(--border);
  }
  .error {
    padding: var(--space-6);
    color: var(--danger);
  }

  .outcome {
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }
  .outcome:disabled {
    color: var(--text-disabled);
    border-color: var(--border);
  }
  .tabs {
    display: flex;
    gap: var(--space-0-5);
    padding: var(--space-1) var(--space-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    height: 28px;
    margin-bottom: -1px;
    padding: 0 var(--space-3);
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: none;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }
  .tabs button.active {
    border-color: var(--border);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  .tabs button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .tab-count {
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
  }
</style>
