// Types globaux de SvelteKit (https://svelte.dev/docs/kit/types#app.d.ts).

declare global {
  namespace App {
    /** État d'historique « superficiel » (pushState) : partie ouverte sur l'écran principal. */
    interface PageState {
      game?: { id: number; index: number };
    }
  }
}

export {};
