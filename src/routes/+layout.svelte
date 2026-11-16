<script lang="ts">
  import "@fontsource-variable/inter";
  import "../app.css";
  import { onMount } from "svelte";
  import { applyTheme, storedTheme } from "$lib/theme";

  let { children } = $props();

  onMount(() => applyTheme(storedTheme()));
</script>

{@render children()}
