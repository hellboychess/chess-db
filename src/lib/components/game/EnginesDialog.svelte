<script lang="ts">
  // Fenêtre Moteurs : la liste des moteurs UCI (ajouter, retirer, renommer) et les
  // options de chacun, lues en lançant le moteur. Rien n'est changé avant
  // « Enregistrer » ; la liste est commune à toutes les fenêtres.
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { listEngines, pickEngineFile, probeEngine, saveEngines } from "$lib/api";
  import type { EngineConfig, EngineInfo, UciOption } from "$lib/chess/types";

  type Props = {
    open?: boolean;
    /** Moteur à montrer à l'ouverture. */
    selected?: string;
    /** Après l'enregistrement : la liste enregistrée et le moteur montré. */
    onsaved?: (engines: EngineConfig[], shown: string) => void;
  };
  let { open = $bindable(false), selected = "", onsaved }: Props = $props();

  // Options réglées ailleurs : le nombre de lignes dans la zone Moteur, le mode analyse toujours.
  const HIDDEN = new Set(["multipv", "uci_analysemode", "uci_chess960", "ponder"]);

  let draft = $state<EngineConfig[]>([]);
  let index = $state(0);
  let infos = $state<Record<string, EngineInfo | string>>({});
  let busy = $state(false);
  let error = $state("");
  let loadedFor = false;

  $effect(() => {
    if (!open) {
      loadedFor = false;
      return;
    }
    if (loadedFor) return;
    loadedFor = true;
    error = "";
    listEngines()
      .then((list) => {
        draft = list;
        index = Math.max(0, list.findIndex((e) => e.id === selected));
      })
      .catch((e) => (error = String(e)));
  });

  const engine = $derived(draft[index] as EngineConfig | undefined);
  const info = $derived(engine ? infos[engine.path] : undefined);

  async function probe(path: string, force = false): Promise<EngineInfo | null> {
    if (!force && typeof infos[path] === "object") return infos[path] as EngineInfo;
    try {
      const i = await probeEngine(path);
      infos[path] = i;
      return i;
    } catch (e) {
      infos[path] = String(e);
      return null;
    }
  }
  // Le moteur montré : ses options sont lues une fois.
  $effect(() => {
    const p = engine?.path;
    if (open && p && infos[p] === undefined) void probe(p);
  });

  async function add() {
    const path = await pickEngineFile();
    if (!path) return;
    busy = true;
    const i = await probe(path, true);
    busy = false;
    if (!i) {
      error = `${path} : ${infos[path]}`;
      return;
    }
    error = "";
    draft.push({ id: "", name: i.name || path.split(/[\\/]/).pop()!, path, options: {} });
    index = draft.length - 1;
  }

  function remove() {
    if (!engine) return;
    draft.splice(index, 1);
    index = Math.max(0, Math.min(index, draft.length - 1));
  }

  async function changePath() {
    if (!engine) return;
    const path = await pickEngineFile();
    if (!path) return;
    engine.path = path;
    void probe(path, true);
  }

  const visible = (o: UciOption) => o.kind !== "button" && !HIDDEN.has(o.name.toLowerCase());
  const value = (o: UciOption) => engine?.options[o.name] ?? o.default ?? "";
  function set(o: UciOption, v: string) {
    if (!engine) return;
    if (v === (o.default ?? "")) delete engine.options[o.name];
    else engine.options[o.name] = v;
  }
  function setNumber(o: UciOption, raw: string) {
    let n = Math.round(Number(raw));
    if (!Number.isFinite(n)) return;
    if (o.min !== null) n = Math.max(o.min, n);
    if (o.max !== null) n = Math.min(o.max, n);
    set(o, String(n));
  }
  const changed = $derived(engine ? Object.keys(engine.options).length : 0);

  async function save() {
    busy = true;
    try {
      const saved = await saveEngines($state.snapshot(draft));
      const shown = saved[index]?.id ?? saved[0]?.id ?? "";
      onsaved?.(saved, shown);
      open = false;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Moteurs" bind:open width="46rem" closeLabel="Annuler" closeVariant="secondary">
  <div class="layout">
    <div class="side">
      <ul class="list" role="listbox" aria-label="Moteurs">
        {#each draft as e, i (i)}
          <li>
            <button role="option" aria-selected={i === index} class:on={i === index} onclick={() => (index = i)} title={e.path}>{e.name || "(sans nom)"}</button>
          </li>
        {:else}
          <li class="empty">Aucun moteur</li>
        {/each}
      </ul>
      <div class="buttons">
        <Button compact onclick={add} disabled={busy}>Ajouter…</Button>
        <Button compact variant="ghost" onclick={remove} disabled={!engine || busy}>Retirer</Button>
      </div>
    </div>

    <div class="detail">
      {#if engine}
        <label class="row">
          <span>Nom</span>
          <input type="text" bind:value={engine.name} spellcheck="false" />
        </label>
        <div class="row">
          <span>Programme</span>
          <span class="path" title={engine.path}>{engine.path}</span>
          <Button compact variant="ghost" onclick={changePath}>Changer…</Button>
        </div>
        {#if typeof info === "object"}
          <p class="muted">{info.name}{#if info.author}&nbsp;· {info.author}{/if}</p>
          <div class="options-head">
            <h3>Options</h3>
            <Button compact variant="ghost" onclick={() => engine && (engine.options = {})} disabled={!changed}>Valeurs par défaut</Button>
          </div>
          <div class="options">
            {#each info.options.filter(visible) as o (o.name)}
              <label class="row" class:modified={o.name in engine.options}>
                <span title={o.name}>{o.name}</span>
                {#if o.kind === "spin"}
                  <input type="number" min={o.min} max={o.max} value={value(o)} onchange={(e) => setNumber(o, e.currentTarget.value)} />
                  <span class="range muted tabular">{o.min ?? ""} – {o.max ?? ""}</span>
                {:else if o.kind === "check"}
                  <input type="checkbox" checked={value(o) === "true"} onchange={(e) => set(o, String(e.currentTarget.checked))} />
                {:else if o.kind === "combo"}
                  <select value={value(o)} onchange={(e) => set(o, e.currentTarget.value)}>
                    {#each o.vars as v (v)}
                      <option value={v}>{v}</option>
                    {/each}
                  </select>
                {:else}
                  <input type="text" value={value(o)} onchange={(e) => set(o, e.currentTarget.value)} spellcheck="false" />
                {/if}
              </label>
            {/each}
          </div>
          <p class="hint muted">Le nombre de lignes se règle dans la zone Moteur. Threads : cœurs du processeur utilisés ; Hash : mémoire en Mo.</p>
        {:else if typeof info === "string"}
          <p class="warn">{info}</p>
        {:else}
          <p class="muted">Lecture des options du moteur…</p>
        {/if}
      {:else}
        <p class="muted">Ajoutez un moteur UCI : choisissez son programme (par exemple stockfish.exe).</p>
      {/if}
      {#if error}<p class="warn">{error}</p>{/if}
    </div>
  </div>
  {#snippet actions()}
    <Button variant="primary" onclick={save} disabled={busy}>Enregistrer</Button>
  {/snippet}
</Dialog>

<style>
  .layout {
    display: grid;
    grid-template-columns: 13rem 1fr;
    gap: var(--space-4);
    min-height: 18rem;
    font-size: var(--text-sm);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .list {
    flex: 1;
    margin: 0;
    padding: var(--space-1);
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    list-style: none;
  }
  .list button {
    width: 100%;
    padding: var(--space-1) var(--space-2);
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-primary);
    font: inherit;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .list button:hover {
    background: var(--bg-hover);
  }
  .list button.on {
    background: var(--bg-selected);
  }
  .empty {
    padding: var(--space-2);
    color: var(--text-muted);
  }
  .buttons {
    display: flex;
    gap: var(--space-2);
  }
  .detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 26px;
  }
  .row > span:first-child {
    flex: none;
    width: 9rem;
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row.modified > span:first-child {
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    direction: rtl;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  input[type="text"],
  input[type="number"],
  select {
    min-width: 0;
    height: var(--control-h-sm);
    padding: 0 var(--space-1-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-input, var(--bg-surface));
    color: var(--text-primary);
    font: inherit;
  }
  input[type="text"] {
    flex: 1;
  }
  input[type="number"] {
    width: 7rem;
  }
  .range {
    font-size: var(--text-xs);
  }
  .options-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: var(--space-2);
  }
  h3 {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
  }
  .options {
    max-height: 16rem;
    overflow: auto;
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .hint {
    font-size: var(--text-xs);
  }
  .warn {
    color: var(--danger, #d9534f);
  }
</style>
