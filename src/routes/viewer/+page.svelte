<script lang="ts">
  // Visionneuse autonome : `/viewer?id=N` ouvre la partie N (numéro interne, à partir
  // de 0) ; sans paramètre, la première partie de la base, ou la partie de
  // démonstration si la base est vide. L'écran principal (/) intègre la même vue.
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import { getDatabaseInfo, getGame, inTauri } from "$lib/api";
  import GameView from "$lib/components/game/GameView.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Input from "$lib/components/ui/Input.svelte";
  import type { Game } from "$lib/chess/types";
  import demoGame from "$lib/chess/demo-game.json";

  let game = $state<Game>(demoGame as Game);
  let isDemo = $state(true);
  let gameId = $state("0");
  let loadError = $state("");
  let loading = $state(false);

  async function openGame(id: number) {
    loading = true;
    loadError = "";
    try {
      game = await getGame(id);
      gameId = String(id + 1);
      isDemo = false;
    } catch (e) {
      loadError = String(e);
    } finally {
      loading = false;
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const id = Number(gameId) - 1;
    if (!Number.isInteger(id) || id < 0) {
      loadError = "Saisissez un numéro de partie (1, 2, 3…).";
      return;
    }
    openGame(id);
  }

  onMount(async () => {
    const requested = Number(page.url.searchParams.get("id") ?? NaN);
    if (Number.isInteger(requested) && requested >= 0) {
      await openGame(requested);
      return;
    }
    if (!inTauri) return;
    try {
      const info = await getDatabaseInfo();
      if (info.games > 0) await openGame(0);
    } catch {
      /* base indisponible : on garde la partie de démonstration */
    }
  });
</script>

<div class="page">
  <GameView {game} {loading} onback={() => goto("/")}>
    {#snippet footer()}
      {#if inTauri}
        <form class="open" onsubmit={submit}>
          <label for="game-id">Partie n°</label>
          <Input id="game-id" compact inputmode="numeric" bind:value={gameId} />
          <Button compact type="submit" disabled={loading}>Ouvrir</Button>
        </form>
        {#if loadError}<p class="error">{loadError}</p>{/if}
      {/if}
      {#if isDemo}
        <p class="muted">Partie de démonstration{inTauri ? " : la base est vide." : "."}</p>
      {/if}
    {/snippet}
  </GameView>
</div>

<style>
  .page {
    height: 100vh;
  }
  .open {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .open :global(.input) {
    width: 6rem;
  }
  .error {
    color: var(--danger);
  }
</style>
