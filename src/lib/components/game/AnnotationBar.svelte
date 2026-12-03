<script lang="ts">
  // Barre des signes d'annotation de la fenêtre Partie (sous la barre d'outils) : les
  // appréciations du coup et les évaluations de la position en boutons, les autres
  // signes dans le menu « ▾ », puis commentaire et retouches des variantes. Les signes
  // portent sur le coup affiché ; un bouton enfoncé = signe déjà posé (un second clic
  // le retire). Mêmes règles que le menu de la notation (session.toggleNag).
  import ContextMenu, { type ContextEntry, type PaletteButton } from "$lib/components/ui/ContextMenu.svelte";
  import ToolButton from "$lib/components/ui/ToolButton.svelte";
  import { MOVE_NAG_CODES, nagSign, OTHER_NAG_CODES, POSITION_NAG_CODES, type FigurineStyle } from "$lib/chess/notation";
  import type { GameSession } from "$lib/game/session.svelte";
  import Signs from "./Signs.svelte";
  import { t } from "$lib/i18n/index.svelte";

  type Props = {
    session: GameSession;
    style: FigurineStyle;
    /** Commentaire après le coup affiché (fenêtre de la notation). */
    oncomment: () => void;
  };
  let { session, style, oncomment }: Props = $props();

  const n = $derived(session.current);
  const nags = $derived(session.nodes[n]?.nags ?? []);
  /** Pas de signe avant le premier coup. */
  const noMove = $derived(!session.game || n <= 0);
  const diagram = $derived(session.hasDiagram(n));
  const has = (code: number) => nags.includes(code) || (code === 8 && nags.includes(7));

  const sign = (code: number) => {
    const s = nagSign(code, style);
    return { code, text: s.text, title: s.title ?? t("notation.nag.unknown", { n: code }), cb: !!s.cb, cls: s.kind ? `nag-${s.kind}` : "" };
  };
  const moveSigns = $derived(MOVE_NAG_CODES.map(sign));
  const positionSigns = $derived(POSITION_NAG_CODES.map(sign));
  /** Autres signes posés sur le coup : le bouton « ▾ » est enfoncé. */
  const otherActive = $derived(OTHER_NAG_CODES.some(has));

  // --- Menu « ▾ » : les autres signes, en rangées ; il reste ouvert pour en poser plusieurs ---
  let menu = $state<{ x: number; y: number } | null>(null);
  const menuEntries = $derived.by((): ContextEntry[] => {
    const palette = (codes: number[]): PaletteButton[] =>
      codes.map((code) => {
        const s = sign(code);
        return { text: s.text, title: s.title, cb: s.cb, cls: s.cls || undefined, active: has(code), run: () => session.toggleNag(n, code) };
      });
    return [
      { palette: palette(OTHER_NAG_CODES.slice(0, 6)), label: t("notation.signs.other"), keepOpen: true },
      { palette: palette(OTHER_NAG_CODES.slice(6)), label: t("notation.signs.otherSuite"), keepOpen: true },
      "separator",
      { label: t("notation.signs.clear"), run: () => session.clearNags(n), disabled: !nags.length },
    ];
  });
  function openMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 2 };
  }

  const start = $derived(session.game ? session.variationStart(n) : null);
  const hasNext = $derived(!!session.nodes[n]?.children.length);
</script>

<div class="toolbar annotation-bar" role="toolbar" aria-label={t("notation.signs.label")}>
  <span class="group" role="group" aria-label={t("notation.signs.move")}>
    {#each moveSigns as s (s.code)}
      <button
        type="button"
        class="tool sign {s.cls}"
        class:cb={s.cb}
        disabled={noMove}
        aria-pressed={has(s.code)}
        aria-label={s.title}
        title={t("notation.sign.withSymbol", { title: s.title, sign: s.text })}
        onclick={() => session.toggleNag(n, s.code)}>{s.text}</button
      >
    {/each}
  </span>
  <span class="tool-sep" aria-hidden="true"></span>
  <span class="group" role="group" aria-label={t("notation.signs.position")}>
    {#each positionSigns as s (s.code)}
      <button
        type="button"
        class="tool sign"
        class:cb={s.cb}
        disabled={noMove}
        aria-pressed={has(s.code)}
        aria-label={s.title}
        title={s.title}
        onclick={() => session.toggleNag(n, s.code)}>{s.text}</button
      >
    {/each}
  </span>
  <button
    type="button"
    class="tool sign diagram"
    disabled={noMove}
    aria-pressed={diagram}
    title={t("notation.diagram")}
    onclick={() => session.toggleDiagram(n)}
    ><Signs parts={[{ text: "", diagram: true, title: t("notation.diagram") }]} />{t("notation.diagram")}</button
  >
  <button
    type="button"
    class="tool more"
    disabled={noMove}
    aria-pressed={otherActive}
    aria-haspopup="menu"
    aria-expanded={!!menu}
    title={t("notation.signs.otherTitle")}
    onclick={openMenu}
  >
    {t("notation.signs.more")}<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 6.5 8 10l3.5-3.5" /></svg>
  </button>
  <span class="tool-sep" aria-hidden="true"></span>
  <ToolButton
    icon="comment"
    label={n > 0 ? t("notation.comment.after") : t("notation.comment.before")}
    short={t("notation.comment.short")}
    text="wide"
    shortcut={t("notation.shortcut.comment")}
    disabled={!session.game}
    onclick={oncomment}
  />
  <ToolButton icon="clearSigns" label={t("notation.signs.clear")} disabled={noMove || !nags.length} onclick={() => session.clearNags(n)} />
  <span class="tool-sep" aria-hidden="true"></span>
  <ToolButton
    icon="promote"
    label={t("notation.variation.promote")}
    title={t("notation.variation.promoteTitle")}
    disabled={start === null}
    onclick={session.promoteVariation}
  />
  <ToolButton icon="cutVariation" label={t("notation.variation.delete")} disabled={start === null} onclick={session.deleteVariation} />
  <ToolButton
    icon="cutRest"
    label={t("notation.remaining.delete")}
    title={t("notation.remaining.deleteTitle")}
    disabled={!hasNext}
    onclick={session.deleteRemaining}
  />
</div>

{#if menu}
  <ContextMenu entries={menuEntries} x={menu.x} y={menu.y} label={t("notation.signs.other")} onclose={() => (menu = null)} />
{/if}

<style>
  .annotation-bar {
    height: 32px;
  }
  .group {
    display: inline-flex;
    gap: 1px;
  }
  .sign {
    min-width: 26px;
    height: 26px;
    padding: 0 var(--space-1);
    color: var(--text-primary);
    font-size: var(--text-md);
    font-weight: 600;
    line-height: 1;
  }
  .sign:disabled {
    color: var(--text-disabled);
  }
  .sign[aria-pressed="true"] {
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .more {
    gap: var(--space-0-5);
    padding: 0 var(--space-1-5) 0 var(--space-2);
  }
  .more svg {
    width: 12px;
    height: 12px;
  }
  .nag-good:not(:disabled) { color: var(--nag-good); }
  .nag-mistake:not(:disabled) { color: var(--nag-mistake); }
  .nag-brilliant:not(:disabled) { color: var(--nag-brilliant); }
  .nag-blunder:not(:disabled) { color: var(--nag-blunder); }
  .nag-interesting:not(:disabled) { color: var(--nag-interesting); }
  .nag-dubious:not(:disabled) { color: var(--nag-dubious); }
</style>
