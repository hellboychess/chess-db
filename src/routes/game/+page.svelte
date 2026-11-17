<script lang="ts">
  // Fenêtre Partie : l'échiquier à gauche sur toute la hauteur, à droite la
  // notation et les informations (zones redimensionnables, masquables dans
  // Affichage). Une nouvelle fenêtre s'ouvre pour chaque partie.
  //
  // Clavier : ← → coup par coup, ↑ / Origine début, ↓ / Fin fin de la ligne,
  // Maj+↑ Maj+↓ variante voisine, F retourner, Page↑ Page↓ partie précédente ou
  // suivante de la base. Menu des variantes : ↑ ↓ choisir, Entrée ou → jouer,
  // Échap ou ← fermer.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import BoardPanel from "$lib/components/game/BoardPanel.svelte";
  import NotationPanel from "$lib/components/game/NotationPanel.svelte";
  import InfoPanel from "$lib/components/game/InfoPanel.svelte";
  import MenuBar, { type Menu } from "$lib/components/shell/MenuBar.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import SetupDialog from "$lib/components/shell/SetupDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Splitter from "$lib/components/ui/Splitter.svelte";
  import { getDatabaseInfo, getGame, inTauri, openGameWindow, setWindowTitle, showHome, windowParams } from "$lib/api";
  import { GameSession, blankGame } from "$lib/game/session.svelte";
  import { persistedLayout } from "$lib/layout.svelte";
  import { settings } from "$lib/settings.svelte";
  import type { Game, GameWindowParams } from "$lib/chess/types";

  const defaults = { boardWidth: 760, infoHeight: 200, showNotation: true, showInfo: true };
  const layout = persistedLayout("game", defaults);
  const session = new GameSession();
  $effect(() => {
    session.variationMenu = settings.variationMenu;
  });

  // --- Partie affichée ---
  let base = $state<string | null>(null);
  let baseName = $state("");
  let baseGames = $state(0);
  let loading = $state(false);
  let error = $state("");

  function titleOf(g: Game): string {
    const h = g.header;
    if (h.id < 0) return h.white;
    const known = (s: string) => (s && s !== "?" ? s : "");
    const year = h.date.slice(0, 4).replace(/\?/g, "");
    const players = `${known(h.white) || "?"} – ${known(h.black) || "?"}`;
    const ev = known(h.event);
    const event = year && !ev.includes(year) ? [ev, year].filter(Boolean).join(" ") : ev;
    return [players, event, baseName].filter(Boolean).join(" · ");
  }
  $effect(() => {
    const g = session.game;
    if (g) setWindowTitle(titleOf(g));
  });

  async function loadGame(id: number) {
    if (!base) return;
    loading = true;
    try {
      session.load(await getGame(base, id));
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    const p = await windowParams<GameWindowParams>();
    if (p?.base != null && p.id != null) {
      base = p.base;
      await loadGame(p.id);
      getDatabaseInfo(p.base)
        .then((info) => {
          baseName = info.name;
          baseGames = info.games;
          if (session.game) setWindowTitle(titleOf(session.game));
        })
        .catch(() => {});
    } else {
      session.load(blankGame(p?.fen ?? undefined, p?.fen ? "Position saisie" : "Nouvelle partie"));
    }
  });

  const currentId = $derived(session.game && session.game.header.id >= 0 ? session.game.header.id : null);
  const hasPrev = $derived(!!base && currentId !== null && currentId > 0);
  const hasNext = $derived(!!base && currentId !== null && currentId < baseGames - 1);
  const stepGame = (delta: number) => {
    if (currentId !== null && (delta < 0 ? hasPrev : hasNext)) loadGame(currentId + delta);
  };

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

  async function closeWindow() {
    if (!inTauri) return goto("/");
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }

  // --- Dialogues et menus ---
  let settingsOpen = $state(false);
  let setupOpen = $state(false);
  let helpOpen = $state(false);
  let menubar: MenuBar;
  const hasGame = $derived(!!session.game);

  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Nouvelle partie", shortcut: "Ctrl+N", run: () => openGameWindow({}) },
        { label: "Accueil", run: showHome },
        "separator",
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
        "separator",
        { label: "Fermer la fenêtre", shortcut: "Ctrl+W", run: closeWindow },
      ],
    },
    {
      label: "Édition",
      items: [{ label: "Copier la position (FEN)", shortcut: "Ctrl+Maj+C", run: copyFen, disabled: !hasGame }],
    },
    {
      label: "Partie",
      items: [
        { label: "Partie précédente de la base", shortcut: "Page↑", run: () => stepGame(-1), disabled: !hasPrev },
        { label: "Partie suivante de la base", shortcut: "Page↓", run: () => stepGame(1), disabled: !hasNext },
        "separator",
        { label: "Début", shortcut: "Origine", run: session.start, disabled: session.atStart },
        { label: "Coup précédent", shortcut: "←", run: session.back, disabled: session.atStart },
        { label: "Coup suivant", shortcut: "→", run: session.forward, disabled: session.atEnd },
        { label: "Fin de la ligne", shortcut: "Fin", run: session.end, disabled: session.atEnd },
        { label: "Variante précédente", shortcut: "Maj+↑", run: () => session.sibling(-1), disabled: !hasGame },
        { label: "Variante suivante", shortcut: "Maj+↓", run: () => session.sibling(1), disabled: !hasGame },
        { label: "Reprendre le coup", shortcut: "Clic droit", run: session.undo, disabled: session.atStart },
        "separator",
        { label: "Saisir une position…", shortcut: "Ctrl+E", run: () => (setupOpen = true) },
        { label: "Retourner l'échiquier", shortcut: "F", run: session.flip },
      ],
    },
    {
      label: "Affichage",
      items: [
        { label: "Notation", run: () => (layout.value.showNotation = !layout.value.showNotation), checked: layout.value.showNotation },
        { label: "Informations", run: () => (layout.value.showInfo = !layout.value.showInfo), checked: layout.value.showInfo },
        "separator",
        { label: "Notation en colonnes", run: () => (settings.notation = "columns"), checked: settings.notation === "columns" },
        { label: "Notation en ligne", run: () => (settings.notation = "inline"), checked: settings.notation === "inline" },
        "separator",
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
        "separator",
        { label: "Réinitialiser la disposition", run: layout.reset },
      ],
    },
    {
      label: "Aide",
      items: [{ label: "Raccourcis clavier", shortcut: "F1", run: () => (helpOpen = true) }],
    },
  ]);

  // --- Clavier ---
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

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const combo = (ctrl ? "Ctrl+" : "") + (e.shiftKey && ctrl ? "Shift+" : "") + e.key;
    const global: Record<string, () => void> = {
      "Ctrl+n": () => openGameWindow({}),
      "Ctrl+e": () => (setupOpen = true),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+Shift+C": copyFen,
      "Ctrl+w": closeWindow,
      F1: () => (helpOpen = true),
      F10: () => menubar.focusMenu(),
    };
    if (global[combo]) {
      e.preventDefault();
      global[combo]();
      return;
    }
    if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
      return;
    }
    if (t?.closest("input, textarea, select, [contenteditable]") || ctrl || e.altKey) return;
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
    };
    const action = actions[key];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  // --- Disposition : l'échiquier à gauche, sur toute la hauteur ---
  let bodyW = $state(0);
  let bodyH = $state(0);
  const CONTROLS = 34; // boutons sous l'échiquier et marges
  const RIGHT_MIN = 300;
  const right = $derived(layout.value.showNotation || layout.value.showInfo);
  const boardMax = $derived(Math.max(280, Math.min(bodyW - (right ? RIGHT_MIN : 0), bodyH - CONTROLS + 16)));
  const boardW = $derived(Math.max(280, Math.min(layout.value.boardWidth, boardMax)));
  const infoMax = $derived(Math.max(120, bodyH - 160));
  const infoH = $derived(Math.max(100, Math.min(layout.value.infoHeight, infoMax)));

  const message = $derived(error ? `Impossible d'ouvrir la partie : ${error}` : loading && !session.game ? "Ouverture de la partie…" : "");
</script>

<svelte:window onkeydown={onKeydown} onkeydowncapture={onKeydownCapture} />

<div class="window">
  <header class="window-top">
    <MenuBar bind:this={menubar} {menus} />
    <div class="toolbar" role="toolbar" aria-label="Outils">
      <button class="tool labelled" onclick={showHome} title="Revenir à l'accueil (liste des bases)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 7.5 8 3l5.5 4.5M4 6.5V13h8V6.5" /></svg>
        Accueil
      </button>
      <span class="tool-sep" aria-hidden="true"></span>
      <button class="tool" onclick={() => stepGame(-1)} disabled={!hasPrev} aria-label="Partie précédente de la base" title="Partie précédente de la base (Page↑)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 10 8 5.5l4.5 4.5" /></svg>
      </button>
      <button class="tool" onclick={() => stepGame(1)} disabled={!hasNext} aria-label="Partie suivante de la base" title="Partie suivante de la base (Page↓)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 6 8 10.5 12.5 6" /></svg>
      </button>
      <span class="tool-sep" aria-hidden="true"></span>
      <button class="tool" onclick={session.flip} aria-label="Retourner l'échiquier" title="Retourner l'échiquier (F)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 2.5v10.5M2.5 10.5 5 13l2.5-2.5M11 13.5V3M8.5 5.5 11 3l2.5 2.5" /></svg>
      </button>
      <button class="tool" onclick={() => (setupOpen = true)} aria-label="Saisir une position" title="Saisir une position (Ctrl+E)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2.5" y="2.5" width="11" height="11" rx="1" /><path d="M2.5 6.2h11M2.5 9.8h11M6.2 2.5v11M9.8 2.5v11" /></svg>
      </button>
      <button class="tool" onclick={copyFen} disabled={!hasGame} aria-label="Copier la position (FEN)" title="Copier la position, en FEN (Ctrl+Maj+C)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5" /><path d="M10.5 3.5v-.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h.5" /></svg>
      </button>
      <span class="tool-sep" aria-hidden="true"></span>
      <button class="tool labelled" onclick={() => openGameWindow({})} title="Nouvelle partie dans une autre fenêtre (Ctrl+N)">Nouvelle partie</button>

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
  </header>

  <main class="window-body" bind:clientWidth={bodyW} bind:clientHeight={bodyH}>
    <div class="board" class:alone={!right} style:width={right ? `${boardW}px` : null}>
      <BoardPanel {session} />
    </div>
    {#if right}
      <Splitter
        orientation="vertical"
        bind:size={layout.value.boardWidth}
        min={280}
        max={boardMax}
        defaultSize={defaults.boardWidth}
        label="Largeur de l'échiquier"
      />
      <div class="right">
        {#if layout.value.showNotation}
          <div class="zone notation">
            <NotationPanel {session} {message} error={!!error} notation={settings.notation} />
          </div>
        {/if}
        {#if layout.value.showNotation && layout.value.showInfo}
          <Splitter
            orientation="horizontal"
            bind:size={layout.value.infoHeight}
            min={100}
            max={infoMax}
            defaultSize={defaults.infoHeight}
            after
            label="Hauteur des informations"
          />
        {/if}
        {#if layout.value.showInfo}
          <div class="zone info" style:height={layout.value.showNotation ? `${infoH}px` : null} class:fill={!layout.value.showNotation}>
            <InfoPanel game={session.game} />
          </div>
        {/if}
      </div>
    {/if}
  </main>

  <footer class="statusbar" aria-label="Barre d'état">
    <span class="cell">{baseName ? baseName : session.blank ? "Partie hors base" : ""}</span>
    <span class="cell tabular">{#if currentId !== null && baseGames}Partie {(currentId + 1).toLocaleString("fr-FR")} sur {baseGames.toLocaleString("fr-FR")}{/if}</span>
    <span class="cell">{session.edited ? "Coups ajoutés non enregistrés" : ""}</span>
    <span class="cell grow" aria-live="polite">{flash}</span>
  </footer>
</div>

<SettingsDialog bind:open={settingsOpen} />
<SetupDialog bind:open={setupOpen} initial={session.node?.fen} onapply={(fen) => session.load(blankGame(fen, "Position saisie"))} />

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="34rem">
  <dl class="shortcuts">
    <dt><kbd>←</kbd> <kbd>→</kbd></dt><dd>Coup précédent, coup suivant</dd>
    <dt><kbd>↑</kbd> <kbd>↓</kbd> · <kbd>Origine</kbd> <kbd>Fin</kbd></dt><dd>Début, fin de la ligne</dd>
    <dt><kbd>Maj</kbd>+<kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Variante précédente, suivante au même coup</dd>
    <dt>Molette</dt><dd>Sur l'échiquier : avancer ou reculer d'un coup</dd>
    <dt>Menu des variantes</dt><dd>Molette ou <kbd>↑</kbd> <kbd>↓</kbd> pour choisir, <kbd>Entrée</kbd> ou <kbd>→</kbd> pour jouer, <kbd>Échap</kbd> ou <kbd>←</kbd> pour fermer</dd>
    <dt>Clic, glisser</dt><dd>Jouer un coup (absent de la partie : variante provisoire)</dd>
    <dt>Clic droit</dt><dd>Reprendre le coup ; glisser : flèche ; <kbd>Ctrl</kbd>+clic droit : cercle</dd>
    <dt><kbd>F</kbd></dt><dd>Retourner l'échiquier</dd>
    <dt><kbd>Page↑</kbd> <kbd>Page↓</kbd></dt><dd>Partie précédente, suivante de la base</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>E</kbd></dt><dd>Saisir une position</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie (autre fenêtre)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd></dt><dd>Copier la position (FEN)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>W</kbd></dt><dd>Fermer la fenêtre</dd>
  </dl>
</Dialog>

<style>
  .board {
    flex: none;
    min-width: 0;
  }
  .board.alone {
    flex: 1;
  }
  .right {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    border-left: 1px solid var(--border);
  }
  .zone {
    min-height: 0;
    overflow: hidden;
  }
  .zone.notation,
  .zone.info.fill {
    flex: 1;
  }
  .zone.info {
    flex: none;
  }
</style>
