# ADR 0005 — Rust maximal : la logique, les données puis les écrans en Rust, au-dessus de SGDK

Statut : accepté (2026-11-22). Remplace la limite « seul le cœur est traduit » de l'ADR 0001.

## Contexte

L'ADR 0001 ne traduisait que le cœur (`src/sim/`, ~3 900 lignes sur ~15 000) : le jeu serait resté aux trois quarts
en C. L'utilisateur veut le maximum du jeu en Rust. L'essai a montré que Rust pour 68000 se relie à SGDK et que
l'ABI GCC/LLVM ne diffère que sur le registre des pointeurs rendus (`docs/research/essai.md`).

## Décision

- **Objectif : tout le code du jeu en Rust.** Le C écrit à la main n'est admis que pour :
  1. SGDK lui-même (bibliothèque, pilote son XGM2 sur le Z80, `rescomp` pour les ressources) ;
  2. le démarrage de la ROM (`sega.s`, `rom_head.c`, générés par SGDK) ;
  3. les **intermédiaires d'ABI**, dans `sgdk-sys` : une fonction C par appel SGDK qui rend un pointeur (rendu par
     paramètre de sortie), ou par construction que Rust ne peut pas exprimer. Chacun est justifié.
- **Trois paliers, tous engagés** :
  1. le cœur (`src/sim/`) ;
  2. la logique et les données : `src/save/`, la logique de `src/game/`, le contenu généré directement en Rust ;
  3. les écrans, l'interface et la logique son (`src/screens/`, `src/ui/`, `src/audio/`) en Rust, au-dessus de
     liaisons SGDK (`sgdk-sys`).
- Le palier 3 dépend d'un **essai « Rust → SGDK »**, lancé tôt, en parallèle du palier 1.
- SGDK reste : le réécrire (VDP, DMA, pilote du Z80, compilateur de ressources) n'apporterait rien au joueur.
- L'agent `architecte-rust` tient le cap : indicateur de part de Rust, refus de tout C hors des trois cas.

## Conséquences

- La coquille C se réduit écran par écran ; à la fin, `main` est en Rust.
- Les tests d'écrans comparent l'écran C et l'écran Rust à des images fixées (pas en secondes réelles).
- Le code Rust devient réutilisable pour une version PC.
