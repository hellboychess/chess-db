// Menu « Fenêtre », commun à toutes les fenêtres : la liste des fenêtres ouvertes
// du programme (accueil, bases, parties), la fenêtre courante cochée. Choisir une
// entrée ramène cette fenêtre devant.
//
// La liste est rafraîchie à l'ouverture du menu, quand la fenêtre reprend le
// focus, et quand une fenêtre s'ouvre, se ferme ou change de titre.

import { focusWindow, listWindows, onWindowsChanged, showHome, type WindowInfo } from "$lib/api";
import type { Menu, MenuItem } from "$lib/components/shell/MenuBar.svelte";
import { t } from "$lib/i18n/index.svelte";

let open = $state<WindowInfo[]>([]);
let started = false;

export async function refreshWindows() {
  try {
    open = await listWindows();
  } catch {
    /* liste indisponible : le menu garde la précédente */
  }
}

/** Passe à la fenêtre suivante (`1`) ou précédente (`-1`), dans l'ordre du menu. */
export async function cycleWindow(delta: number) {
  await refreshWindows();
  if (open.length < 2) return;
  const i = open.findIndex((w) => w.current);
  const next = open[(i + delta + open.length) % open.length];
  if (next.kind === "main") await showHome();
  else await focusWindow(next.label).catch(refreshWindows);
}

/** Ctrl+Tab, Ctrl+Maj+Tab : fenêtre suivante, précédente (même dans une boîte de dialogue). */
function onKeydown(e: KeyboardEvent) {
  if (e.key !== "Tab" || !(e.ctrlKey || e.metaKey) || e.altKey) return;
  e.preventDefault();
  e.stopPropagation();
  cycleWindow(e.shiftKey ? -1 : 1);
}

function start() {
  if (started || typeof window === "undefined") return;
  started = true;
  refreshWindows();
  window.addEventListener("focus", refreshWindows);
  window.addEventListener("keydown", onKeydown, { capture: true });
  onWindowsChanged(refreshWindows);
}

const MAX_TITLE = 70;
const short = (s: string) => (s.length > MAX_TITLE ? `${s.slice(0, MAX_TITLE - 1)}…` : s);

function entry(w: WindowInfo): MenuItem {
  const title =
    w.kind === "main"
      ? t("menus.window.home")
      : short(w.title || t(w.kind === "base" ? "menus.window.untitledBase" : "menus.window.untitledGame"));
  return {
    label: title,
    checked: w.current,
    run: () => (w.kind === "main" ? showHome() : focusWindow(w.label).catch(refreshWindows)),
  };
}

/** Le menu « Fenêtre » (réactif : à placer dans un `$derived` de menus). */
export function windowMenu(): Menu {
  start();
  const several = open.length > 1;
  const items: MenuItem[] = [
    { label: t("menus.window.next"), shortcut: "Ctrl+Tab", run: () => cycleWindow(1), disabled: !several },
    { label: t("menus.window.previous"), shortcut: t("menus.window.previousShortcut"), run: () => cycleWindow(-1), disabled: !several },
    "separator",
  ];
  for (const kind of ["main", "base", "game"] as const) {
    const group = open.filter((w) => w.kind === kind);
    if (group.length === 0) continue;
    if (items.at(-1) !== "separator") items.push("separator");
    items.push(...group.map(entry));
  }
  if (!open.some((w) => w.kind === "main")) {
    items.splice(3, 0, { label: t("menus.window.home"), run: showHome }, "separator");
  }
  return { label: t("menus.window.label"), items, onopen: refreshWindows };
}
