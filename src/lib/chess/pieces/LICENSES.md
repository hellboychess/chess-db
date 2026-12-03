# Figurines

| Jeu   | Auteur        | Source                                 | Licence                                   |
|-------|---------------|----------------------------------------|-------------------------------------------|
| Alpha | Eric Bentzen  | lichess-org/lila, `public/piece/alpha` | « free for personal non commercial use » |
| Merida | Armando Hernandez Marroquin | lichess-org/lila, `public/piece/merida` | GPLv2 ou ultérieure |

La licence d'Alpha interdit l'usage commercial. Pour distribuer l'application
(même gratuitement hors cadre personnel), il faudra soit obtenir l'accord de
l'auteur, soit proposer par défaut un jeu sous licence libre comme Merida.
Merida étant sous GPL, une application distribuée qui l'intègre doit elle-même
respecter la GPL (sources fournies) ; à trancher avant toute diffusion.

# Polices d'impression (`src-tauri/fonts/`)

Embarquées dans l'exécutable pour les PDF et les fichiers Word ; les textes de licence sont à côté des polices.

| Police | Fichiers | Licence |
|--------|----------|---------|
| EB Garamond | `EBGaramond.ttf`, `EBGaramond-Italic.ttf` (variables) | SIL OFL 1.1, `OFL-EBGaramond.txt` |
| EB Garamond Print | `EBGaramondPrint-{Regular,Italic,Bold}.ttf`, instances statiques tirées d'EB Garamond (`make_static_garamond.py`), pour Word | SIL OFL 1.1, `OFL-EBGaramond.txt` |
| Noto Sans Math | `NotoSansMath-Regular.ttf` | SIL OFL 1.1, `OFL-NotoSansMath.txt` |
| DejaVu Sans | `DejaVuSans.ttf` | Bitstream Vera / DejaVu, `LICENSE-DejaVu.txt` |

Les diagrammes de l'impression utilisent les pièces Merida (GPLv2 ou ultérieure, voir plus haut).
