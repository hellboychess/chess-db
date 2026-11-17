<script lang="ts">
  // Fenêtre Accueil : les bases de la bibliothèque. À gauche, les groupes
  // (Mes bases, bases ajoutées, récentes) ; à droite, les bases du groupe en
  // icônes. Double-clic ou Entrée : la base s'ouvre dans sa propre fenêtre.
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import MenuBar, { type Menu } from "$lib/components/shell/MenuBar.svelte";
  import { windowMenu } from "$lib/windowMenu.svelte";
  import SettingsDialog from "$lib/components/shell/SettingsDialog.svelte";
  import ImportDialog from "$lib/components/import/ImportDialog.svelte";
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import {
    addBase,
    createBase,
    focusWindow,
    getLibrary,
    inTauri,
    onLibraryChanged,
    onQuitBlocked,
    openBaseWindow,
    openGameWindow,
    pickFolder,
    quitApp,
    removeBase,
    revealFolder,
    setMyBasesDir,
    setWindowTitle,
  } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import type { BaseSummary, LibraryView } from "$lib/chess/types";

  const fmt = (n: number) => n.toLocaleString("fr-FR");

  // --- Bibliothèque ---
  let library = $state<LibraryView | null>(null);
  let loadError = $state("");
  async function load() {
    try {
      library = await getLibrary();
      loadError = "";
    } catch (e) {
      loadError = String(e);
    }
  }
  onMount(() => {
    setWindowTitle("Chess DB");
    load();
    const stops = [
      onLibraryChanged(load),
      onQuitBlocked((windows) => {
        unsavedWindows = windows;
        quitOpen = true;
      }),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  });

  // Fermer l'accueil quitte le programme : s'il reste des parties modifiées, on demande.
  let quitOpen = $state(false);
  let unsavedWindows = $state<string[]>([]);
  function showUnsaved() {
    quitOpen = false;
    if (unsavedWindows[0]) void focusWindow(unsavedWindows[0]);
  }

  type Group = "all" | "mine" | "added" | "recent";
  let group = $state<Group>("all");
  let filter = $state("");
  const groups: { id: Group; label: string }[] = [
    { id: "all", label: "Toutes les bases" },
    { id: "mine", label: "Mes bases" },
    { id: "added", label: "Bases ajoutées" },
    { id: "recent", label: "Récentes" },
  ];
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  function inGroup(g: Group): BaseSummary[] {
    if (!library) return [];
    if (g === "recent") return library.recent;
    return library.bases.filter((b) => g === "all" || b.location === g);
  }
  const shown = $derived(inGroup(group).filter((b) => !filter.trim() || fold(b.name).includes(fold(filter.trim()))));

  // --- Sélection et ouverture ---
  let selectedPath = $state<string | null>(null);
  const selected = $derived(shown.find((b) => b.path === selectedPath) ?? null);
  let opening = $state("");
  let message = $state("");

  async function open(b: BaseSummary | null) {
    if (!b) return;
    if (b.missing) {
      message = `La base « ${b.name} » est introuvable : ${b.path}`;
      return;
    }
    opening = b.path;
    try {
      await openBaseWindow(b.path);
    } catch (e) {
      message = String(e);
    } finally {
      opening = "";
    }
  }

  async function remove(b: BaseSummary | null) {
    if (!b || (b.location === "mine" && group !== "recent")) return;
    await removeBase(b.path);
    message = `« ${b.name} » est retirée de la liste ; ses fichiers restent sur le disque.`;
    await load();
  }

  async function addExisting() {
    const path = await pickFolder("Ajouter une base existante (dossier de la base)");
    if (!path) return;
    try {
      const b = await addBase(path);
      await load();
      selectedPath = b.path;
      message = `« ${b.name} » est ajoutée à la liste.`;
    } catch (e) {
      message = String(e);
    }
  }

  async function changeMyBasesDir() {
    const path = await pickFolder("Dossier « Mes bases »");
    if (!path) return;
    library = await setMyBasesDir(path);
  }

  // --- Nouvelle base ---
  let createOpen = $state(false);
  let newName = $state("");
  let importAfter = $state(false);
  let createError = $state("");
  let nameInput = $state<HTMLInputElement>();
  async function startCreate(withImport = false) {
    newName = "";
    createError = "";
    importAfter = withImport;
    createOpen = true;
    await tick();
    nameInput?.focus();
  }
  async function confirmCreate(e?: SubmitEvent) {
    e?.preventDefault();
    try {
      const b = await createBase(newName);
      createOpen = false;
      await load();
      group = group === "added" || group === "recent" ? "all" : group;
      selectedPath = b.path;
      if (importAfter) importer.start(b.path, b.name);
    } catch (err) {
      createError = String(err).replace(/^Error: /, "");
    }
  }

  let importer: ImportDialog;
  let task = $state("");
  function importInto(b: BaseSummary | null) {
    if (b && !b.missing) importer.start(b.path, b.name);
  }

  // --- Clavier dans la grille : flèches, Entrée, Suppr ---
  let grid = $state<HTMLElement>();
  function columns() {
    const tiles = grid?.querySelectorAll<HTMLElement>(".tile");
    if (!tiles || tiles.length < 2) return 1;
    const top = tiles[0].offsetTop;
    let n = 0;
    for (const t of tiles) if (t.offsetTop === top) n++;
    return Math.max(1, n);
  }
  function onGridKey(e: KeyboardEvent) {
    const i = shown.findIndex((b) => b.path === selectedPath);
    const cols = columns();
    const moves: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: cols, ArrowUp: -cols };
    if (e.key in moves && shown.length) {
      e.preventDefault();
      const next = i < 0 ? 0 : Math.max(0, Math.min(shown.length - 1, i + moves[e.key]));
      selectedPath = shown[next].path;
      grid?.querySelector<HTMLElement>(`[data-i="${next}"]`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      if (shown.length) selectedPath = shown[e.key === "Home" ? 0 : shown.length - 1].path;
    } else if (e.key === "Enter") {
      e.preventDefault();
      open(selected);
    } else if (e.key === "Delete") {
      e.preventDefault();
      remove(selected);
    }
  }

  // --- Menus et raccourcis ---
  let settingsOpen = $state(false);
  let helpOpen = $state(false);
  let aboutOpen = $state(false);
  let menubar: MenuBar;
  let search: HTMLInputElement;
  const canRemove = $derived(!!selected && (selected.location === "added" || group === "recent"));

  const menus: Menu[] = $derived([
    {
      label: "Fichier",
      items: [
        { label: "Nouvelle base…", shortcut: "Ctrl+N", run: () => startCreate() },
        { label: "Ajouter une base existante…", shortcut: "Ctrl+O", run: addExisting },
        { label: "Importer un PGN dans une nouvelle base…", shortcut: "Ctrl+I", run: () => startCreate(true), disabled: !!task },
        "separator",
        { label: "Nouvelle partie", shortcut: "Ctrl+Maj+N", run: () => openGameWindow({}) },
        "separator",
        { label: "Changer le dossier Mes bases…", run: changeMyBasesDir },
        { label: "Paramètres…", shortcut: "Ctrl+,", run: () => (settingsOpen = true) },
      ],
    },
    {
      label: "Base",
      items: [
        { label: "Ouvrir", shortcut: "Entrée", run: () => open(selected), disabled: !selected || selected.missing },
        { label: "Importer un PGN dans cette base…", run: () => importInto(selected), disabled: !selected || selected.missing || !!task },
        { label: "Afficher dans l'Explorateur", run: () => selected && revealFolder(selected.path), disabled: !selected || !inTauri },
        "separator",
        { label: "Retirer de la liste", shortcut: "Suppr", run: () => remove(selected), disabled: !canRemove },
      ],
    },
    {
      label: "Affichage",
      items: [
        ...groups.map((g) => ({ label: g.label, run: () => (group = g.id), checked: group === g.id })),
        "separator" as const,
        {
          label: "Thème clair",
          run: () => (settings.theme = settings.theme === "light" ? "dark" : "light"),
          checked: settings.theme === "light",
        },
      ],
    },
    windowMenu(),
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

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("dialog, [role='menubar']")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const combo = (ctrl ? "Ctrl+" : "") + (e.shiftKey && ctrl ? "Shift+" : "") + e.key;
    const actions: Record<string, () => void> = {
      "Ctrl+n": () => startCreate(),
      "Ctrl+o": addExisting,
      "Ctrl+i": () => !task && startCreate(true),
      "Ctrl+Shift+N": () => openGameWindow({}),
      "Ctrl+,": () => (settingsOpen = true),
      "Ctrl+f": () => (search.focus(), search.select()),
      F1: () => (helpOpen = true),
      F10: () => menubar.focusMenu(),
    };
    if (actions[combo]) {
      e.preventDefault();
      actions[combo]();
    } else if (e.altKey && !ctrl && e.key.length === 1 && menubar.openByLetter(e.key)) {
      e.preventDefault();
    }
  }

  const count = (g: Group) => inGroup(g).length;
</script>

<svelte:window onkeydown={onKeydown} />

<!-- Icône d'une base : un livre de parties avec un damier. -->
{#snippet baseIcon(missing: boolean)}
  <svg viewBox="0 0 48 48" class="icon" class:missing aria-hidden="true">
    <path class="cover" d="M10 6h24l6 6v30H10z" />
    <path class="fold" d="M34 6v6h6" />
    <g class="board">
      <rect x="16" y="20" width="18" height="18" />
      <path d="M16 20h4.5v4.5H16zM25 20h4.5v4.5H25zM20.5 24.5H25V29h-4.5zM29.5 24.5H34V29h-4.5zM16 29h4.5v4.5H16zM25 29h4.5v4.5H25zM20.5 33.5H25V38h-4.5zM29.5 33.5H34V38h-4.5z" />
    </g>
  </svg>
{/snippet}

<div class="window">
  <header class="window-top">
    <MenuBar bind:this={menubar} {menus} />
    <div class="toolbar" role="toolbar" aria-label="Outils">
      <button class="tool labelled" onclick={() => startCreate()} title="Créer une base vide dans Mes bases (Ctrl+N)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg>
        Nouvelle base
      </button>
      <button class="tool labelled" onclick={addExisting} title="Ajouter à la liste une base située dans un autre dossier (Ctrl+O)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4.5h4l1.5 1.5H14v6.5H2z" /></svg>
        Ajouter
      </button>
      <button class="tool labelled" onclick={() => startCreate(true)} disabled={!!task} title="Importer un fichier PGN dans une nouvelle base (Ctrl+I)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" /></svg>
        Importer un PGN
      </button>
      <span class="tool-sep" aria-hidden="true"></span>
      <button class="tool labelled" onclick={() => open(selected)} disabled={!selected || selected.missing} title="Ouvrir la base choisie (Entrée)">
        Ouvrir
      </button>
      <button class="tool labelled" onclick={() => openGameWindow({})} title="Jouer une partie depuis la position initiale (Ctrl+Maj+N)">
        Nouvelle partie
      </button>

      <label class="searchbox">
        <span class="visually-hidden">Filtrer les bases</span>
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg>
        <input bind:this={search} type="search" placeholder="Filtrer les bases (Ctrl+F)" bind:value={filter} spellcheck="false" />
      </label>

      <button class="tool push" onclick={() => (settingsOpen = true)} aria-label="Paramètres" title="Paramètres (Ctrl+,)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" /></svg>
      </button>
    </div>
  </header>

  {#if message}
    <p class="window-notice" role="status">
      {message}
      <button class="dismiss" onclick={() => (message = "")} aria-label="Fermer le message">×</button>
    </p>
  {/if}

  <main class="window-body">
    <nav class="groups" aria-label="Groupes de bases">
      <h2 class="side-title">Bases</h2>
      <ul>
        {#each groups as g (g.id)}
          <li>
            <button class="group" class:active={group === g.id} aria-current={group === g.id} onclick={() => (group = g.id)}>
              <span>{g.label}</span>
              <span class="n tabular">{count(g.id)}</span>
            </button>
          </li>
        {/each}
      </ul>
      {#if library}
        <div class="folder">
          <p class="muted">Dossier Mes bases</p>
          <!-- Coupé au début plutôt qu'à la fin : la fin du chemin est la plus parlante. -->
          <p class="path" title={library.myBasesDir}><span dir="ltr">{library.myBasesDir}</span></p>
          <button class="link" onclick={changeMyBasesDir}>Changer de dossier…</button>
        </div>
      {/if}
    </nav>

    <section class="content" aria-label={groups.find((g) => g.id === group)?.label}>
      {#if loadError}
        <p class="empty error">Impossible de lire la liste des bases : {loadError}</p>
      {:else if !library}
        <p class="empty muted">Chargement des bases…</p>
      {:else if shown.length === 0}
        <div class="empty">
          {#if filter.trim()}
            <p>Aucune base ne correspond à « {filter.trim()} ».</p>
          {:else if group === "recent"}
            <p>Aucune base ouverte récemment.</p>
          {:else if group === "added"}
            <p>Aucune base ajoutée depuis un autre dossier.</p>
            <Button onclick={addExisting}>Ajouter une base existante…</Button>
          {:else}
            <p>Aucune base pour l'instant.</p>
            <div class="empty-actions">
              <Button variant="primary" onclick={() => startCreate(true)}>Importer un PGN dans une nouvelle base</Button>
              <Button onclick={() => startCreate()}>Créer une base vide</Button>
            </div>
          {/if}
        </div>
      {:else}
        <!-- Grille ARIA de bases : flèches, Entrée pour ouvrir, Suppr pour retirer. -->
        <div
          class="grid"
          role="listbox"
          aria-label="Bases"
          tabindex="0"
          bind:this={grid}
          onkeydown={onGridKey}
          aria-activedescendant={selected ? `tile-${shown.indexOf(selected)}` : undefined}
        >
          {#each shown as b, i (b.path)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
              id="tile-{i}"
              data-i={i}
              role="option"
              tabindex="-1"
              aria-selected={b.path === selectedPath}
              class="tile"
              class:selected={b.path === selectedPath}
              class:missing={b.missing}
              class:opening={opening === b.path}
              title={b.path}
              onclick={() => ((selectedPath = b.path), grid?.focus())}
              ondblclick={() => open(b)}
            >
              {@render baseIcon(b.missing)}
              <span class="name">{b.name}</span>
              <span class="meta tabular">
                {#if b.missing}introuvable{:else if b.games === 0}vide{:else}{fmt(b.games)} partie{b.games > 1 ? "s" : ""}{/if}
              </span>
              {#if b.location === "added"}<span class="badge">ajoutée</span>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </main>

  <footer class="statusbar" aria-label="Barre d'état">
    <span class="cell">{library ? `${library.bases.length} base${library.bases.length > 1 ? "s" : ""}` : ""}</span>
    <span class="cell grow" title={selected?.path ?? ""}>{selected ? selected.path : ""}</span>
    <span class="cell" aria-live="polite">
      {#if task}<span class="spinner" aria-hidden="true"></span>{task}{:else if !inTauri}<span class="muted">Aperçu hors de l'app : bases fictives</span>{:else}<span class="muted">Prêt</span>{/if}
    </span>
  </footer>
</div>

<ImportDialog bind:this={importer} bind:status={task} onimported={load} />
<SettingsDialog bind:open={settingsOpen} />

<Dialog title={importAfter ? "Importer un PGN dans une nouvelle base" : "Nouvelle base"} bind:open={createOpen} closeLabel="Annuler" closeVariant="secondary">
  <form class="create" id="create-base" onsubmit={confirmCreate}>
    <label>
      <span>Nom de la base</span>
      <input bind:this={nameInput} bind:value={newName} placeholder="Par exemple : Parties du club" spellcheck="false" maxlength="100" />
    </label>
    <p class="muted hint">Elle sera créée dans {library?.myBasesDir ?? "Mes bases"}.</p>
    <label class="check"><input type="checkbox" bind:checked={importAfter} /> Choisir ensuite un fichier PGN à importer</label>
    {#if createError}<p class="error" role="alert">{createError}</p>{/if}
  </form>
  {#snippet actions()}
    <Button variant="primary" type="submit" form="create-base" disabled={!newName.trim()}>Créer</Button>
  {/snippet}
</Dialog>

<Dialog title="Raccourcis clavier" bind:open={helpOpen} width="32rem">
  <dl class="shortcuts">
    <dt><kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Choisir une base</dd>
    <dt><kbd>Entrée</kbd> · double-clic</dt><dd>Ouvrir la base dans sa fenêtre</dd>
    <dt><kbd>Suppr</kbd></dt><dd>Retirer de la liste une base ajoutée (ses fichiers restent)</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>N</kbd></dt><dd>Nouvelle base</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>O</kbd></dt><dd>Ajouter une base existante</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>I</kbd></dt><dd>Importer un PGN dans une nouvelle base</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>N</kbd></dt><dd>Nouvelle partie</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>F</kbd></dt><dd>Filtrer les bases</dd>
    <dt><kbd>Ctrl</kbd>+<kbd>,</kbd></dt><dd>Paramètres</dd>
    <dt><kbd>F10</kbd> · <kbd>Alt</kbd>+lettre</dt><dd>Menus</dd>
  </dl>
</Dialog>

<Dialog title="Quitter Chess DB" bind:open={quitOpen} width="30rem" closeLabel="Annuler" closeVariant="secondary">
  <p>
    {unsavedWindows.length === 1
      ? "Une partie modifiée n'est pas enregistrée."
      : `${unsavedWindows.length} parties modifiées ne sont pas enregistrées.`}
    Quitter le programme maintenant perdrait ces modifications.
  </p>
  {#snippet actions()}
    <Button variant="primary" onclick={showUnsaved}>Afficher la partie</Button>
    <Button variant="danger" onclick={() => void quitApp()}>Quitter sans enregistrer</Button>
  {/snippet}
</Dialog>

<Dialog title="À propos de Chess DB" bind:open={aboutOpen}>
  <p>Chess DB, version 0.1. Bases de parties d'échecs : import PGN, listes filtrables, notation complète, échiquier jouable.</p>
  <p class="muted">Figurines Alpha et Merida, voir les licences dans le dossier des figurines.</p>
</Dialog>

<style>
  .dismiss {
    float: right;
    border: 0;
    background: none;
    color: var(--text-secondary);
    font-size: var(--text-lg);
    line-height: 1;
    cursor: pointer;
  }

  /* --- Groupes --- */
  .groups {
    flex: none;
    display: flex;
    flex-direction: column;
    width: 240px;
    padding: var(--space-2);
    border-right: 1px solid var(--border);
    background: var(--bg-surface);
    overflow-y: auto;
  }
  .side-title {
    padding: var(--space-1) var(--space-2) var(--space-2);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }
  .groups ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .group {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    height: 28px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }
  .group:hover {
    background: var(--bg-hover);
  }
  .group.active {
    background: var(--bg-selected);
  }
  .n {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .folder {
    margin-top: auto;
    padding: var(--space-3) var(--space-2) var(--space-1);
    border-top: 1px solid var(--border-subtle);
    font-size: var(--text-xs);
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }

  /* --- Grille des bases --- */
  .content {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: var(--space-2);
    padding: var(--space-4);
    outline: none;
  }
  .grid:focus-visible .tile.selected {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-3) var(--space-2) var(--space-2);
    border-radius: var(--radius-md);
    text-align: center;
    cursor: default;
    user-select: none;
  }
  .tile:hover {
    background: var(--bg-hover);
  }
  .tile.selected {
    background: var(--bg-selected);
  }
  .tile.opening {
    opacity: 0.6;
  }
  .tile.missing .name,
  .tile.missing .meta {
    color: var(--text-disabled);
  }
  .icon {
    width: 48px;
    height: 48px;
  }
  .icon .cover {
    fill: var(--bg-elevated);
    stroke: var(--accent);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .icon .fold {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .icon .board rect {
    fill: var(--square-light);
  }
  .icon .board path {
    fill: var(--square-dark);
  }
  .icon.missing {
    opacity: 0.4;
  }
  .name {
    max-width: 100%;
    overflow-wrap: anywhere;
    font-size: var(--text-sm);
    line-height: var(--leading-tight);
  }
  .meta {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .badge {
    position: absolute;
    top: var(--space-1-5);
    right: var(--space-1-5);
    padding: 0 var(--space-1);
    border-radius: var(--radius-xs);
    background: var(--accent-subtle);
    color: var(--accent);
    font-size: var(--text-2xs);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-12) var(--space-4);
    text-align: center;
    color: var(--text-secondary);
  }
  .empty-actions {
    display: flex;
    gap: var(--space-2);
  }
  .error {
    color: var(--danger);
  }

  /* --- Nouvelle base --- */
  .create {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .create label:first-child {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .create input:not([type]) {
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .check input {
    margin: 0;
    accent-color: var(--accent-solid);
  }
  .hint {
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
</style>
