<script lang="ts">
  // Section « Intelligence artificielle » des réglages : fournisseurs d'IA, clés, modèles, test.
  // Rien ici ne passe par localStorage ni par settings.svelte.ts : la liste vit dans le Rust
  // (ai.json) et les clés dans le gestionnaire d'identifiants du système, jamais renvoyées à l'interface.
  import { onMount } from "svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import { aiClaudeStatus, aiDeleteKey, aiListModels, aiListProviders, aiSaveProviders, aiSetKey, aiTest } from "$lib/api";
  import type { AiReply, ClaudeStatus, ModelInfo, ProviderConfig, ProviderKind, ProviderView } from "$lib/chess/types";
  import { fmt, locale, t } from "$lib/i18n/index.svelte";

  type Preset = { id: string; name: string | null; kind: ProviderKind; baseUrl: string };
  // `name` vide : nom traduit (« Autre », « Claude (abonnement) »).
  const presets: Preset[] = [
    { id: "anthropic", name: "Anthropic", kind: "Anthropic", baseUrl: "https://api.anthropic.com" },
    { id: "openai", name: "OpenAI", kind: "OpenAiCompatible", baseUrl: "https://api.openai.com/v1" },
    { id: "mistral", name: "Mistral", kind: "OpenAiCompatible", baseUrl: "https://api.mistral.ai/v1" },
    { id: "openrouter", name: "OpenRouter", kind: "OpenAiCompatible", baseUrl: "https://openrouter.ai/api/v1" },
    { id: "gemini", name: "Gemini", kind: "OpenAiCompatible", baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai" },
    { id: "other", name: null, kind: "OpenAiCompatible", baseUrl: "" },
    { id: "claude-code", name: null, kind: "ClaudeCode", baseUrl: "" },
  ];
  const presetName = (p: Preset) => p.name ?? (p.id === "claude-code" ? t("settings.ai.preset.claudeCode") : t("settings.ai.preset.other"));

  let views = $state<ProviderView[]>([]);
  // Le fournisseur en cours de modification (copie) ; `id` vide : pas encore enregistré.
  let draft = $state<ProviderConfig | null>(null);
  let error = $state("");

  let keyInput = $state("");
  let keyBusy = $state(false);
  let models = $state<ModelInfo[]>([]);
  let modelsBusy = $state(false);
  let claude = $state<ClaudeStatus | null>(null);
  let claudeBusy = $state(false);
  let testBusy = $state(false);
  let reply = $state<AiReply | null>(null);
  let testError = $state("");

  const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));
  const saved = $derived(draft ? views.find((v) => v.config.id === draft!.id) : undefined);
  // Modifié mais pas enregistré (l'état « actif » se règle ailleurs, il ne compte pas).
  const dirty = $derived(!!draft && !!saved && JSON.stringify({ ...draft, active: false }) !== JSON.stringify({ ...saved.config, active: false }));

  onMount(() => {
    aiListProviders()
      .then((v) => (views = v))
      .catch((e) => (error = errText(e)));
  });

  async function persist(list: ProviderConfig[]): Promise<boolean> {
    try {
      views = await aiSaveProviders(list);
      error = "";
      return true;
    } catch (e) {
      error = errText(e);
      return false;
    }
  }

  function resetPanels() {
    keyInput = "";
    models = [];
    reply = null;
    testError = "";
    claude = null;
  }

  function startAdd(id: string) {
    const p = presets.find((x) => x.id === id);
    if (!p) return;
    resetPanels();
    draft = { id: "", name: presetName(p), kind: p.kind, preset: p.id, baseUrl: p.baseUrl, model: null, active: false };
  }

  function startEdit(v: ProviderView) {
    resetPanels();
    draft = { ...v.config };
    if (v.config.kind === "ClaudeCode") void checkClaude();
  }

  async function saveDraft() {
    if (!draft || !draft.name.trim()) return;
    const configs = views.map((v) => v.config);
    const known = new Set(configs.map((c) => c.id));
    const d = { ...draft, name: draft.name.trim() };
    const list = d.id ? configs.map((c) => (c.id === d.id ? { ...d, active: c.active } : c)) : [...configs, d];
    if (!(await persist(list))) return;
    // Un nouveau fournisseur reste ouvert : on peut tout de suite lui donner sa clé.
    const now = d.id ? views.find((v) => v.config.id === d.id) : views.find((v) => !known.has(v.config.id));
    draft = now ? { ...now.config } : null;
  }

  const setActive = (id: string) => persist(views.map((v) => ({ ...v.config, active: v.config.id === id })));

  async function remove(v: ProviderView) {
    if (v.hasKey) await aiDeleteKey(v.config.id).catch(() => {});
    if (await persist(views.filter((x) => x.config.id !== v.config.id).map((x) => x.config)) && draft?.id === v.config.id) draft = null;
  }

  async function saveKey() {
    if (!draft?.id) return;
    const key = keyInput;
    keyInput = ""; // la clé ne reste pas dans l'interface, succès ou échec
    keyBusy = true;
    try {
      await aiSetKey(draft.id, key);
      views = await aiListProviders();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      keyBusy = false;
    }
  }

  async function deleteKey() {
    if (!draft?.id) return;
    keyBusy = true;
    try {
      await aiDeleteKey(draft.id);
      views = await aiListProviders();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      keyBusy = false;
    }
  }

  async function refreshModels() {
    if (!draft?.id) return;
    modelsBusy = true;
    try {
      models = await aiListModels(draft.id);
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      modelsBusy = false;
    }
  }

  async function checkClaude() {
    claudeBusy = true;
    try {
      claude = await aiClaudeStatus();
    } catch (e) {
      claude = null;
      error = errText(e);
    } finally {
      claudeBusy = false;
    }
  }

  async function runTest() {
    if (!draft?.id) return;
    testBusy = true;
    reply = null;
    testError = "";
    try {
      reply = await aiTest(draft.id, locale());
    } catch (e) {
      testError = errText(e);
    } finally {
      testBusy = false;
    }
  }

  // --- Affichage ---
  const aliases = ["default", "sonnet", "opus", "haiku"];
  const answer = (r: AiReply) => {
    const j = r.json as { reponse?: unknown } | null;
    return j && typeof j === "object" && typeof j.reponse === "string" ? j.reponse : r.text;
  };
  function priceText(m: ModelInfo): string {
    if (m.priceSource.kind === "subscription") return t("settings.ai.model.included");
    if (m.priceInPerMtok === null && m.priceOutPerMtok === null) return t("settings.ai.model.priceUnknown");
    const f = (n: number | null) => (n === null ? "?" : fmt(n, { maximumFractionDigits: 2 }));
    return t("settings.ai.model.price", { input: f(m.priceInPerMtok), output: f(m.priceOutPerMtok) });
  }
  function modelLabel(m: ModelInfo): string {
    const parts = [m.displayName ? `${m.displayName} (${m.id})` : m.id];
    if (m.contextTokens) parts.push(t("settings.ai.model.context", { n: fmt(m.contextTokens, { notation: "compact" }) }));
    parts.push(priceText(m));
    return parts.join(" · ");
  }
  const claudeText = $derived.by(() => {
    if (!claude) return "";
    if (!claude.found) return `${t("backend.ai.claudeNotInstalled")} ${t("settings.ai.claude.installHint")}`;
    if (claude.loggedIn === false) return t("backend.ai.claudeLoggedOut");
    if (claude.loggedIn === null) return t("backend.ai.claudeUnknown");
    return t("settings.ai.claude.ok", { version: claude.version ?? "?" });
  });
</script>

<fieldset>
  <legend>{t("settings.ai")}</legend>
  <p class="muted hint">{t("settings.ai.intro")}</p>

  {#if views.length === 0}
    <p class="muted">{t("settings.ai.none")}</p>
  {/if}
  {#each views as v (v.config.id)}
    <div class="provider" role="group" aria-label={v.config.name}>
      <label class="name">
        <input type="radio" name="ai-active" checked={v.config.active} onchange={() => setActive(v.config.id)} />
        <span>{v.config.name}</span>
      </label>
      <Button compact variant="ghost" onclick={() => startEdit(v)}>{t("settings.ai.edit")}</Button>
      <Button compact variant="ghost" onclick={() => remove(v)}>{t("settings.ai.delete")}</Button>
    </div>
  {/each}

  <label class="row">
    <span>{t("settings.ai.add")}</span>
    <select
      value=""
      onchange={(e) => {
        startAdd(e.currentTarget.value);
        e.currentTarget.value = "";
      }}
    >
      <option value="">{t("settings.ai.preset.pick")}</option>
      {#each presets as p (p.id)}
        <option value={p.id}>{presetName(p)}</option>
      {/each}
    </select>
  </label>

  {#if draft}
    <div class="editor">
      <label class="row">
        <span>{t("settings.ai.name")}</span>
        <input type="text" bind:value={draft.name} />
      </label>

      {#if draft.kind !== "ClaudeCode"}
        <label class="row">
          <span>{t("settings.ai.baseUrl")}</span>
          <input type="text" bind:value={draft.baseUrl} spellcheck="false" />
        </label>
      {:else}
        <label class="row">
          <span>{t("settings.ai.alias")}</span>
          <select value={draft.model ?? "default"} onchange={(e) => (draft!.model = e.currentTarget.value === "default" ? null : e.currentTarget.value)}>
            {#each aliases as a (a)}
              <option value={a}>{a === "default" ? t("settings.ai.alias.default") : a}</option>
            {/each}
          </select>
        </label>
      {/if}

      <div class="actions">
        <Button compact variant="primary" disabled={!draft.name.trim() || (!!saved && !dirty)} onclick={saveDraft}>{t("settings.ai.save")}</Button>
        <Button compact variant="ghost" onclick={() => (draft = null)}>{t("settings.ai.close")}</Button>
      </div>

      {#if !draft.id}
        <p class="muted hint">{t("settings.ai.saveFirst")}</p>
      {:else}
        {#if draft.kind === "ClaudeCode"}
          <div class="row">
            <span>{t("settings.ai.claude.status")}</span>
            <span class="inline">
              <span class:warn={claude !== null && (!claude.found || claude.loggedIn !== true)}>
                {#if claudeBusy}<span class="spinner" aria-hidden="true"></span>{:else}{claudeText}{/if}
              </span>
              <Button compact variant="ghost" disabled={claudeBusy} onclick={checkClaude}>{t("settings.ai.claude.check")}</Button>
            </span>
          </div>
          <p class="muted hint">{t("settings.ai.claude.notice")}</p>
        {:else}
          <div class="row">
            <span>{t("settings.ai.key")}</span>
            <span class="inline">
              <input
                type="password"
                autocomplete="off"
                spellcheck="false"
                placeholder={t("settings.ai.key.placeholder")}
                bind:value={keyInput}
                aria-label={t("settings.ai.key")}
              />
              <Button compact variant="secondary" disabled={keyBusy || !keyInput.trim()} onclick={saveKey}>{t("settings.ai.key.save")}</Button>
            </span>
          </div>
          <div class="row">
            <span></span>
            <span class="inline">
              <span class:muted={!saved?.hasKey}>{saved?.hasKey ? t("settings.ai.key.saved") : t("settings.ai.key.none")}</span>
              {#if saved?.hasKey}
                <Button compact variant="ghost" disabled={keyBusy} onclick={deleteKey}>{t("settings.ai.key.delete")}</Button>
              {/if}
            </span>
          </div>
          <p class="muted hint">{t("settings.ai.key.hint")}</p>

          <div class="row">
            <span>{t("settings.ai.model")}</span>
            <span class="inline">
              <select value={draft.model ?? ""} onchange={(e) => (draft!.model = e.currentTarget.value || null)}>
                <option value="">{t("settings.ai.model.none")}</option>
                {#if draft.model && !models.some((m) => m.id === draft!.model)}
                  <option value={draft.model}>{draft.model}</option>
                {/if}
                {#each models as m (m.id)}
                  <option value={m.id}>{modelLabel(m)}</option>
                {/each}
              </select>
              <Button compact variant="ghost" disabled={modelsBusy || dirty} onclick={refreshModels}>
                {#if modelsBusy}<span class="spinner" aria-hidden="true"></span>{/if}{t("settings.ai.model.refresh")}
              </Button>
            </span>
          </div>
        {/if}

        <div class="row">
          <span></span>
          <span class="inline">
            <Button compact variant="secondary" disabled={testBusy || dirty} onclick={runTest}>
              {#if testBusy}<span class="spinner" aria-hidden="true"></span>{/if}{t("settings.ai.test")}
            </Button>
            {#if dirty}<span class="muted hint">{t("settings.ai.dirty")}</span>{/if}
          </span>
        </div>
        {#if reply}
          <p role="status">{t("settings.ai.test.ok", { answer: answer(reply), model: reply.model, ms: fmt(reply.ms) })}</p>
        {/if}
        {#if testError}<p class="warn" role="alert">{testError}</p>{/if}
      {/if}
    </div>
  {/if}
  {#if error}<p class="warn" role="alert">{error}</p>{/if}
</fieldset>

<style>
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
    grid-template-columns: 7rem 1fr;
    align-items: center;
    gap: var(--space-3);
  }
  .provider {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .name {
    display: inline-flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    cursor: pointer;
  }
  .editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .actions,
  .inline {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  select,
  input[type="text"],
  input[type="password"] {
    min-width: 0;
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-input);
  }
  select {
    justify-self: start;
    max-width: 100%;
  }
  .inline input {
    flex: 1;
  }
  input[type="radio"] {
    margin: 0;
    accent-color: var(--accent-solid);
  }
  .warn {
    color: var(--warning);
  }
  .hint {
    font-size: var(--text-xs);
  }
</style>
