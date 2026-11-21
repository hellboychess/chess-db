// Types des catalogues de traduction (sans dépendance, pour éviter les imports circulaires).

/** Texte au pluriel : forme choisie d'après `count` (catégories de Intl.PluralRules). */
export type Plural = {
  readonly zero?: string;
  readonly one?: string;
  readonly two?: string;
  readonly few?: string;
  readonly many?: string;
  readonly other: string;
};
export type Message = string | Plural;

/**
 * Une section du catalogue français : toutes ses clés commencent par son préfixe
 * (« home. »…), ce qui empêche deux sections de définir la même clé.
 */
export type Section<P extends string> = { readonly [k in `${P}.${string}`]: Message };
