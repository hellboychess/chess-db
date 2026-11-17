<script lang="ts">
  // Champ de nom avec autocomplétion (joueur, tournoi ou lieu) : à partir de deux
  // lettres, les noms de la base qui les contiennent, les plus joués d'abord.
  // ↑ ↓ pour choisir, Entrée ou un clic pour prendre le nom, Échap pour fermer la liste.
  // Le texte tapé reste une recherche par morceau de nom s'il n'est pas complété.
  import { suggestNames } from "$lib/api";
  import type { NameKind, NameSuggestion } from "$lib/chess/types";

  type Props = {
    base: string;
    kind: NameKind;
    value?: string;
    id?: string;
    placeholder?: string;
  };
  let { base, kind, value = $bindable(""), id, placeholder = "" }: Props = $props();

  const uid = $props.id();
  let items = $state<NameSuggestion[]>([]);
  let active = $state(-1);
  let open = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let request = 0;

  const fmt = (n: number) => n.toLocaleString("fr-FR");

  function lookup(text: string) {
    clearTimeout(timer);
    const n = ++request;
    if (text.trim().length < 2) {
      items = [];
      open = false;
      return;
    }
    timer = setTimeout(async () => {
      try {
        const found = await suggestNames(base, kind, text, 12);
        if (n !== request) return;
        items = found;
        active = -1;
        // Un seul nom, déjà tapé en entier : rien à proposer.
        open = found.length > 0 && !(found.length === 1 && found[0].name === text);
      } catch {
        if (n === request) open = false;
      }
    }, 120);
  }

  function pick(i: number) {
    const s = items[i];
    if (!s) return;
    value = s.name;
    open = false;
    request++;
  }

  function onkeydown(e: KeyboardEvent) {
    if (!open) {
      if (e.key === "ArrowDown" && value.trim().length >= 2) {
        e.preventDefault();
        lookup(value);
      }
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const d = e.key === "ArrowDown" ? 1 : -1;
      active = (active + d + items.length + 1) % (items.length + 1);
      if (active === items.length) active = -1;
    } else if (e.key === "Enter" && active >= 0) {
      e.preventDefault();
      pick(active);
    } else if (e.key === "Escape") {
      // Ferme la liste sans fermer la fenêtre.
      e.preventDefault();
      e.stopPropagation();
      open = false;
    } else if (e.key === "Tab" && active >= 0) {
      pick(active);
    }
  }
</script>

<div class="field">
  <input
    {id}
    type="text"
    role="combobox"
    aria-expanded={open}
    aria-controls="{uid}-list"
    aria-autocomplete="list"
    aria-activedescendant={open && active >= 0 ? `${uid}-${active}` : undefined}
    autocomplete="off"
    spellcheck="false"
    {placeholder}
    bind:value
    oninput={() => lookup(value)}
    {onkeydown}
    onblur={() => (open = false)}
  />
  {#if open}
    <ul class="list" id="{uid}-list" role="listbox">
      {#each items as s, i (s.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{uid}-{i}"
          role="option"
          aria-selected={i === active}
          class:active={i === active}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => pick(i)}
        >
          <span class="name">{s.name}</span>
          <span class="games tabular">{fmt(s.games)}</span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .field {
    position: relative;
    min-width: 0;
  }
  input {
    width: 100%;
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--text-primary);
    font: inherit;
  }
  input:focus-visible {
    border-color: var(--focus-ring);
    outline: 1px solid var(--focus-ring);
    outline-offset: 0;
  }
  .list {
    position: absolute;
    z-index: 10;
    top: calc(100% + 2px);
    left: 0;
    right: 0;
    max-height: 16rem;
    margin: 0;
    padding: var(--space-1);
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-md);
    list-style: none;
  }
  li {
    display: flex;
    gap: var(--space-2);
    justify-content: space-between;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    cursor: pointer;
  }
  li:hover {
    background: var(--bg-hover);
  }
  li.active {
    background: var(--bg-selected);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .games {
    flex: none;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
