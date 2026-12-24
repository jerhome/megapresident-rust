# Point de reprise

État au 2026-12-23, 22:45. À vérifier avec `git log` et `gh issue list` avant de travailler.

## Fait

- Palier 1 terminé : les 15 modules du cœur sont en Rust, fusionnés dans `socle` (2873f69) et validés sur OVH
  (`make check`, `make banc68k`, `make partie68k` à 0 pixel). Part de Rust : 31,8 %. `main` n'a pas encore reçu `socle`.
- `llc` épinglé corrigé de trois bugs (ADR 0007), `tools/llvm-commit` finit par `+pr233572+extload`.
- Ticket #3 fermé : la CI (`core68k.yml`) construit le `llc` épinglé (30 min) ou le sort du cache (1 min en tout).
- Ticket #5 fermé : `cargo xtask core68k` remplace les scripts shell de la compilation 68000.
- `make partie68k` et `make banc68k` accélérés (`docs/research/mesures.md`).

## Prochaine action

1. Ticket #10, vitesse : le cœur Rust est 37 % plus lent que le C. Mesurer le tour le plus lourd, puis essayer
   `opt-level` 2 et 3.
2. Essai SGDK (branche `essai-sgdk`, `essai/sgdk/REPRISE.md`) : relancer l'étape A avec le `llc` corrigé.

## À savoir

- `make core68k` refuse les anciens `llc`. Le nouveau est sur OVH, dans `~/other/opt/llvm-m68k-ext-load/bin` ; les copies
  des autres postes sont à mettre à jour.

## Décisions qui attendent l'utilisateur

- Fusionner `socle` dans `main` (la CI y reconstruira `llc` une fois, environ 30 min).
- Signaler à LLVM le bug des chargements étendus.
- Étape 4, premier lot (`gamesave`, `scores`, `settings`, `game_sanitize`) : demander avant de commencer.
