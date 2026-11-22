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

## Étape 3 — Palier 1 : le cœur (`src/sim/`), module par module

Ordre proposé, des feuilles vers le centre (dépendances à vérifier par `architecte-rust`) :

1. `rng` ✅, `effects`, `regions`
2. `opinion`, `economy`, `parliament`, `senate`
3. `laws`, `events` (données encore générées en C), `actions`
4. `budget`, `institutions`, `cohab`, `election`
5. `sim` (le tour de jeu)

Chaque module est **traduit** quand ses tests différentiels passent et que la partie de référence est identique.

**En parallèle : essai « Rust → SGDK »** (condition du palier 3). Plan par `architecte-rust` ; critères : un écran
simple de la référence réécrit en Rust, rendu identique à une image fixée, appels SGDK qui rendent un pointeur
traités par intermédiaire C, ressources `rescomp` utilisées depuis Rust, vitesse mesurée.

## Étape 4 — Palier 2 : la logique et les données

`src/save/` (sauvegardes, scores, réglages), la logique de `src/game/`, et le contenu (`events_data`, lois, textes)
généré directement en Rust par le script Python de la référence adapté.

## Étape 5 — Palier 3 : les écrans, l'interface et le son

Écran par écran, au-dessus de `sgdk-sys`, du plus simple au plus riche ; `main` en dernier. Le C restant est
limité aux trois cas de l'ADR 0005.
