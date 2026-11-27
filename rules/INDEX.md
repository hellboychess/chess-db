<!-- Rules index. One line per rule, written by tools/rules_add.py. Grep by id or tag; the full text is rules/<id>.md. Sunset rules stay listed, marked. -->
<!-- <id> | <headline> | <tags> | active | superseded-by:<id> | sunset | <origin: seed-2.0 or Phase <N>> -->

L1 | Annotations are never dropped (comments, variations, NAGs) | storage,pgn | active | pa2 memory chess-db-roadmap

L2 | Opening names: lichess classification only, translated at display, ECO in parentheses | openings,eco,i18n | active | pa2 memory chess-db-roadmap

L3 | Every game write bumps content_version or is tracked in edits/deletions | storage,index | active | pa2 memory chess-db-roadmap

L4 | No lila (AGPL) code copied: methods rewritten, styles read for look only | licence,lichess | active | pa2 memory chess-db-roadmap

L5 | Every user-visible string is translated (fr reference, en, tr); check:i18n green | i18n | active | pa2 memory chess-db-roadmap

L6 | Settled product choices (gauge right, NAG 1-6 glyphs, no auto forced moves...) | ui,product | active | pa2 memory chess-db-roadmap

L7 | Never write to the developer's real bases to test, bench or capture: use a copy | data,testing | active | pa2 memory chess-db-roadmap, chess-db-captures
