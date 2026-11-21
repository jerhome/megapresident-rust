# ADR 0001 — Approche hybride : cœur en Rust, coquille en C/SGDK

Statut : accepté (2026-11-21)

## Contexte

Mega Président compte environ 15 000 lignes de C. Le cœur (`src/sim/`, ~3 900 lignes) est déjà portable : sans
SGDK, sans float, sans malloc, sans stdio, et compilé aussi sur PC pour les tests. La coquille (~9 300 lignes
d'écrans, d'interface et de son, plus la sauvegarde) dépend entièrement de SGDK : VDP, DMA, pilote son XGM2 sur
le Z80, `rescomp` pour les ressources, SRAM.

Il n'existe pas d'équivalent de SGDK en Rust : les crates connus (`megadrive-sys`, `rust-mega-drive`, `mdrs`,
`ages`) sont des démonstrations, abandonnés ou vides (voir [la recherche](../research/toolchain.md)).

## Décision

- Seul le **cœur** est traduit en Rust `no_std`. Il est compilé pour le 68000 en bibliothèque statique (`.a`) et
  relié à la ROM par l'éditeur de liens de SGDK.
- La **coquille** reste en C, avec SGDK, sans modification autre que l'appel à la frontière.
- La traduction se fait **module par module** (ordre dans la [feuille de route](../roadmap.md)) : à chaque étape, la
  ROM contient des modules en C et des modules en Rust, et reste jouable.
- Les outils Python de mega-president (graphismes, musique, voix, contenu) sont réutilisés tels quels.

## Options écartées

- **Tout traduire en Rust, sans SGDK** : il faudrait réécrire l'accès au VDP, le DMA, un pilote son pour le Z80 et
  un compilateur de ressources. Des mois de travail, sans gain pour le joueur, sur une chaîne d'outils de Tier 3.
- **Cœur Rust seulement pour un futur portage PC (Giga Président)** : reste la position de repli si l'essai échoue
  (voir la feuille de route). Rust ne pourra de toute façon pas servir à une version SNES : LLVM n'a pas de
  backend 65816.

## Conséquences

- La coquille et la sauvegarde voient les mêmes structures qu'avant : la disposition des structures partagées doit
  être identique au bit près (ADR 0003).
- La version C de chaque module reste disponible comme référence (ADR 0004).
