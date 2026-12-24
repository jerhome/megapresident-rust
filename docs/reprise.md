# Point de reprise

État au 2026-12-24, 13:55. À vérifier avec `git log` et `gh issue list` avant de travailler.

## Fait

- Palier 1 terminé : les 15 modules du cœur sont en Rust, fusionnés dans `socle` (2873f69) et validés sur OVH
  (`make check`, `make banc68k`, `make partie68k` à 0 pixel). Part de Rust : 31,8 %. `socle` est
  fusionné dans `main` (PR #11, CI verte).
- `llc` épinglé corrigé de trois bugs (ADR 0007), `tools/llvm-commit` finit par `+pr233572+extload`.
- Ticket #3 fermé : la CI (`core68k.yml`) construit le `llc` épinglé (30 min) ou le sort du cache (1 min en tout).
- Ticket #5 fermé : `cargo xtask core68k` remplace les scripts shell de la compilation 68000.
- Ticket #7 fermé : question posée à LLVM sur la branche 23.x (llvm/llvm-project#168485), réponse à surveiller avant le
  2027-01-12.
- Ticket #6 fermé : chaque poste autorisé lance le banc sur OVH (marche à suivre dans `CLAUDE.md`) ; vérifié depuis le
  Mac, 15 modules verts en 262 s.
- Ticket #10 : un tour du cœur Rust dure 110 % du temps du C (160 % avant), le plus lourd 112 % ; `opt-level = 2`,
  nouvelle mesure `make vitesse` (`docs/research/mesures.md`).
- `make partie68k` et `make banc68k` accélérés (`docs/research/mesures.md`).

## Prochaine action

1. Essai SGDK (branche `essai-sgdk`, `essai/sgdk/REPRISE.md`) : étape A réussie le 2026-12-24 ; l'étape B attend
   l'accord de l'utilisateur.
2. PR #12 (`socle` vers `main`, brouillon, CI verte) : fusion à décider par l'utilisateur.

## À savoir

- `make core68k` refuse les anciens `llc`. Le nouveau est sur OVH, dans `~/other/opt/llvm-m68k-ext-load/bin`, et sur le
  Mac (construit nativement, `make core68k` propre) ; la copie de l'autre poste est à mettre à jour.
- Sur le Mac, `make partie68k` ne tourne pas (ImageMagick absent, BlastEm seulement en version Linux) : le lancer sur
  OVH, et comparer les vitesses avec `make vitesse` (temps émulé), pas en secondes.

## Décisions qui attendent l'utilisateur

- Signaler à LLVM le bug des chargements étendus.
- Étape 4, premier lot (`gamesave`, `scores`, `settings`, `game_sanitize`) : demander avant de commencer.
