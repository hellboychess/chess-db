## Répartition des modèles
- Opus (session principale, effort high) : architecture, plans, choix techniques, débogage complexe, revue finale.
- Tâche mécanique (recherche, renommage, formatage) → sous-agent exec-low.
- Modification avec logique (correction, tests, petite fonctionnalité) → sous-agent exec-medium.
- Après deux échecs d'un sous-agent, Opus reprend la tâche lui-même.
- Ne délègue jamais une décision d'architecture.

## Commits
- Un commit atomique par tâche déléguée, message en français au format « type: description ».
- Ne commite jamais sans que les tests passent.