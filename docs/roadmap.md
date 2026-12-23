# Feuille de route

## Étape 0 — Cadrage ✅

README, CLAUDE.md, glossaire, ADR 0001 à 0004, recherche sur la chaîne d'outils.

## Étape 1 — Essai ✅

Fait le 2026-11-21 : viable. Résultats et pièges dans `docs/research/essai.md`.

But : savoir si la chaîne d'outils Rust pour 68000 est utilisable avec SGDK. Terminé quand chaque point a un
résultat mesuré, consigné dans `docs/research/essai.md`, et que les ADR 0002 et 0003 passent à « accepté » ou sont
révisés.

1. Installer la nightly épinglée avec `rust-src` ; compiler une fonction `no_std` triviale pour
   `m68k-unknown-none-elf` en bibliothèque statique.
2. La relier à une ROM SGDK minimale qui l'appelle et affiche le résultat ; capture dans BlastEm sans affichage.
3. Vérifier la convention d'appel : entiers, pointeurs, pointeur vers une structure `#[repr(C)]` modifiée par Rust.
4. Traduire `rng` (29 lignes), le relier à la vraie ROM de mega-president à la place de `rng.c`, comparer taille et
   séquence de tirages.
5. Trancher : `../mega-president` ou sous-module ; `opt-level` `"s"` ou `"z"`.

**Si l'essai échoue** (code refusé à l'édition de liens, bugs de compilation bloquants, taille rédhibitoire) :
repli sur un cœur Rust natif pour PC, base d'un futur Giga Président, avec les mêmes tests différentiels.

## Étape 2 — Socle

Reprend aussi les points ouverts de l'essai (écart de la démo 5, mesure de vitesse, `opt-level`).

Workspace Cargo (crates du cœur, de la frontière et des tests différentiels), outil de table de disposition
(ADR 0003), banc de tests différentiels (ADR 0004), intégration au Makefile, partie de référence dans l'émulateur.

## Étape 3 bis — Déblocage 68000 ✅ (terminée le 2026-12-22)

`effects` est exact sur PC mais faux sur 68000 : bug LLVM #152816 (motif CCR), corrigé en amont mais absent de la
nightly. Décision : ADR 0007 ; plan et critères : `docs/research/plan-essai-llc.md`.

1. `llc` de LLVM main épinglé, construit sur OVH ✅.
2. `make core68k` en chaîne « bitcode → `llc` » ; scanner du motif CCR et des `BRA.L` en Rust ✅.
3. Banc jetable `effects` vert, `make partie68k` identique, `make check` vert (critères C0 à C7) ✅.
4. Banc différentiel 68000 permanent (`make banc68k`), vert pour `effects` et `regions` ✅ (moins de 30 s par module).

## Étape 3 — Palier 1 : le cœur (`src/sim/`), module par module ✅ (terminée le 2026-12-23)

Ordre fixé par `architecte-rust` d'après le graphe d'appels (`docs/research/plan-groupe-3.md`) :

1. `rng` ✅, `effects` ✅, `regions` ✅ (exacts sur PC et sur 68000)
2. `opinion` ✅, `economy` ✅, `parliament` ✅, `senate` ✅ (exacts sur PC et sur 68000 ; part de Rust 4,5 % → 10,4 %)
3. `events` ✅ (données encore générées en C), `laws` ✅, `cohab` ✅, `actions` ✅
4. `institutions` ✅, `election` ✅, `budget` ✅
5. `sim` ✅ (le tour de jeu) ; part de Rust 10,4 % → 31,8 %

Reste ouvert, non bloquant : le cœur Rust est 37 % plus lent que le C sur la partie de référence (environ 18 ms par
tour). Avant le palier 3 : mesurer le tour le plus lourd, puis essayer `opt-level` 2 et 3 (vitesse, taille, pile).
Objectif : 125 % du C au plus.

Une fonction dont le module n'est pas encore traduit est écrite en Rust dans son module définitif, comparée au C, mais
exportée seulement quand ce module est complet.

Chaque module est **traduit** quand ses tests différentiels passent, que son banc 68000 est vert (ADR 0007) et que
la partie de référence est identique.

**En parallèle : essai « Rust → SGDK »** (condition du palier 3, ADR 0006, plan dans
`docs/research/plan-essai-sgdk.md`), sur l'écran d'aide : étape A, banc d'appels jetable C contre Rust sur les vraies
ressources ; étape B, saisie, texte et écran d'aide en Rust dans la vraie ROM. Appels SGDK directs, une adresse rendue
est déclarée `u32` ; intermédiaire C seulement si une mesure l'impose. Critères : rendu identique sur image figée
(nombre de VBlank, pas de secondes réelles), vitesse ≤ 125 % du C, taille ≤ 130 %.

## En continu — Outillage en Rust (objectif d'homogénéité)

Le minimum de Python et de C, y compris dans les outils. À réécrire en Rust, par ordre d'intérêt :

1. `tools/layout/layout.py` (table de disposition) → outil Rust (lecture DWARF, ex. crate `gimli`).
2. Le générateur de contenu de la référence (`tools/content/gen_content.py`) → générateur Rust, au palier 2.
3. Le pilote de la partie de référence (`tests/partie/`, en C) → Rust quand tout le cœur sera traduit (le pilote
   n'appelle que l'API du cœur).
4. Les scripts shell (`scripts/`) → `cargo xtask`, quand ils grossissent ou qu'on y touche. Fait :
   `scan_long_branches.sh` → `tools/scan68k` (motif CCR et `BRA.L`, ADR 0007), le pilote du banc 68000
   (`cargo xtask banc68k`), `rust_ratio.sh` → `cargo xtask ratio`. Ensuite : `scripts/core68k.sh` et
   `scripts/scan68k.sh` (enveloppe Docker) en `cargo xtask` (#5).

Les outils Python de la référence pour les graphismes, la musique et les voix (`tools/art`, `tools/music`…)
restent utilisés tels quels tant que leurs sorties ne changent pas ; leur réécriture est à décider plus tard.

## Étape 4 — Palier 2 : la logique et les données

`src/save/` hors `sram*.c` (sauvegardes, scores, réglages), la logique de `src/game/` hors appels SGDK,
et le contenu (`events_data`, lois, textes)
généré directement en Rust par le script Python de la référence adapté.

## Étape 5 — Palier 3 : les écrans, l'interface et le son

De bas en haut (ADR 0006), au-dessus de `sgdk-sys` : SRAM (`src/save/sram*.c`) et saisie, puis texte, interface
(`ui`, `ui_art`, `ui_map`, `ui_hemi`, `ui_widgets`), son, puis les écrans, puis `ui/screen.c` et `main` en dernier.
Le C restant est limité aux trois cas de l'ADR 0005.

**Terminé**, pour un lot de n'importe quel palier : `make check` vert, relecture conforme, et la part de Rust
(`cargo xtask ratio`) donnée avant et après ; `make banc68k` et `make partie68k` à la fin de chaque lot.
