<script lang="ts">
  // Fenêtre Moteurs : la liste des moteurs UCI (ajouter, retirer, renommer) et les
  // options de chacun, lues en lançant le moteur. Rien n'est changé avant
  // « Enregistrer » ; la liste est commune à toutes les fenêtres.
  import Dialog from "$lib/components/ui/Dialog.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { listEngines, pickEngineFile, probeEngine, saveEngines, systemRamMb } from "$lib/api";
  import { isCommonOption, optionHelp } from "$lib/engineOptions";
  import { PROFILE_HELP, PROFILE_LABELS, PROFILES } from "$lib/review";
  import { t } from "$lib/i18n/index.svelte";
  import type { EngineConfig, EngineInfo, ReviewProfile, UciOption } from "$lib/chess/types";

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
  /** Mémoire vive en Mo (null si inconnue) : l'option Hash est ramenée à la moitié au lancement. */
  let ram = $state<number | null>(null);
  systemRamMb().then((mb) => (ram = mb)).catch(() => {});
  const hashCap = (o: UciOption) => {
    if (o.name.toLowerCase() !== "hash" || ram === null) return o.max;
    const half = Math.max(1, Math.floor(ram / 2));
    return o.max === null ? half : Math.min(o.max, half);
  };
  const overCap = (o: UciOption) => {
    const cap = hashCap(o);
    return o.name.toLowerCase() === "hash" && cap !== null && Number(value(o)) > cap ? cap : null;
  };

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
      error = t("engine.dialog.pathError", { path, error: String(infos[path]) });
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

  const uid = $props.id();
  const visible = (o: UciOption) => o.kind !== "button" && !HIDDEN.has(o.name.toLowerCase());
  const shown = $derived(info && typeof info === "object" ? info.options.filter(visible) : []);
  // Options courantes d'abord ; les autres dans « Options avancées ».
  const common = $derived(shown.filter((o) => isCommonOption(o.name)));
  const advanced = $derived(shown.filter((o) => !isCommonOption(o.name)));
  // Une option avancée modifiée ouvre la section.
  const advancedChanged = $derived(advanced.some((o) => o.name in (engine?.options ?? {})));
  /** Profil d'analyse par défaut de ce moteur (équilibrée si non choisi). */
  const profile = $derived<ReviewProfile>(engine?.profile ?? "balanced");
  function setProfile(p: ReviewProfile) {
    if (engine) engine.profile = p;
  }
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

{#snippet option(o: UciOption)}
  <label class="row" class:modified={o.name in (engine?.options ?? {})} title={t(optionHelp(o.name))}>
    <span>
      {o.name}
      <span class="help" role="button" tabindex="0" title={t(optionHelp(o.name))} aria-label={t(optionHelp(o.name))}>?</span>
    </span>
    {#if o.kind === "spin"}
      <input type="number" min={o.min} max={hashCap(o)} value={value(o)} onchange={(e) => setNumber(o, e.currentTarget.value)} />
      <span class="range muted tabular">{o.min ?? ""} – {hashCap(o) ?? ""}</span>
      {#if overCap(o) !== null}<span class="warn">{t("engine.hashReduced", { mb: overCap(o) ?? 0 })}</span>{/if}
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
{/snippet}

<Dialog title={t("engine.dialog.title")} bind:open width="46rem" closeLabel={t("common.cancel")} closeVariant="secondary">
  <div class="layout">
    <div class="side">
      <ul class="list" role="listbox" aria-label={t("engine.dialog.title")}>
        {#each draft as e, i (i)}
          <li>
            <button role="option" aria-selected={i === index} class:on={i === index} onclick={() => (index = i)} title={e.path}>{e.name || t("engine.dialog.unnamed")}</button>
          </li>
        {:else}
          <li class="empty">{t("engine.noEngine")}</li>
        {/each}
      </ul>
      <div class="buttons">
        <Button compact onclick={add} disabled={busy}>{t("engine.dialog.add")}</Button>
        <Button compact variant="ghost" onclick={remove} disabled={!engine || busy}>{t("common.remove")}</Button>
      </div>
    </div>

    <div class="detail">
      {#if engine}
        <label class="row">
          <span>{t("engine.dialog.name")}</span>
          <input type="text" bind:value={engine.name} spellcheck="false" />
        </label>
        <div class="row">
          <span>{t("engine.dialog.program")}</span>
          <span class="path" title={engine.path}>{engine.path}</span>
          <Button compact variant="ghost" onclick={changePath}>{t("engine.dialog.change")}</Button>
        </div>
        <div class="row profile-row">
          <span>{t("engine.dialog.profile")}</span>
          <div class="seg" role="radiogroup" aria-label={t("engine.dialog.profile")}>
            {#each PROFILES as p (p)}
              <label class="seg-item" class:on={profile === p}>
                <input type="radio" name="{uid}-profile" value={p} checked={profile === p} onchange={() => setProfile(p)} />
                {t(PROFILE_LABELS[p])}
              </label>
            {/each}
          </div>
        </div>
        <p class="advice" class:warning={profile === "deep"}>{t(PROFILE_HELP[profile])}</p>
        {#if typeof info === "object"}
          <p class="muted">{info.name}{#if info.author}&nbsp;· {info.author}{/if}</p>
          <div class="options-head">
            <h3>{t("engine.dialog.options")}</h3>
            <Button compact variant="ghost" onclick={() => engine && (engine.options = {})} disabled={!changed}>{t("engine.dialog.defaults")}</Button>
          </div>
          <div class="options">
            {#each common as o (o.name)}{@render option(o)}{/each}
          </div>
          {#if advanced.length}
            <details class="advanced" open={advancedChanged}>
              <summary>{t("engine.dialog.advanced", { count: advanced.length })}</summary>
              <p class="hint muted">{t("engine.dialog.advancedHint")}</p>
              <div class="options">
                {#each advanced as o (o.name)}{@render option(o)}{/each}
              </div>
            </details>
          {/if}
          <p class="hint muted">{t("engine.dialog.linesHint")}</p>
        {:else if typeof info === "string"}
          <p class="warn">{info}</p>
        {:else}
          <p class="muted">{t("engine.dialog.reading")}</p>
        {/if}
      {:else}
        <p class="muted">{t("engine.dialog.pickHint")}</p>
      {/if}
      {#if error}<p class="warn">{error}</p>{/if}
    </div>
  </div>
  {#snippet actions()}
    <Button variant="primary" onclick={save} disabled={busy}>{t("common.save")}</Button>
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
  .profile-row > span:first-child {
    white-space: normal;
  }
  .seg {
    display: flex;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .seg-item {
    position: relative;
    padding: var(--space-1) var(--space-2);
    color: var(--text-secondary);
    cursor: pointer;
  }
  .seg-item + .seg-item {
    border-left: 1px solid var(--border);
  }
  .seg-item.on {
    background: var(--bg-selected);
    color: var(--text-primary);
    font-weight: var(--weight-medium);
  }
  .seg-item input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .seg-item:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .advice {
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
  }
  .advice.warning {
    border-color: var(--warning);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
  }
  .help {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.1em;
    height: 1.1em;
    margin-left: var(--space-1);
    border: 1px solid var(--text-muted);
    border-radius: 50%;
    color: var(--text-muted);
    font-size: 0.75em;
    line-height: 1;
    cursor: help;
  }
  .help:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .advanced summary {
    margin-top: var(--space-2);
    color: var(--text-secondary);
    cursor: pointer;
  }
  .advanced .hint {
    margin: var(--space-1) 0;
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
  .warn {
    font-size: var(--text-xs);
    color: var(--warning);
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
