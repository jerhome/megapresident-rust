# ADR 0006 — Liaisons SGDK écrites à la main, sans intermédiaire C, et palier 3 de bas en haut

Statut : proposé (2026-11-22). À accepter ou réviser après l'essai « Rust → SGDK »
(`docs/research/plan-essai-sgdk.md`). Précise le cas 3 de l'ADR 0005 et la règle des pointeurs de l'ADR 0003.

## Contexte

Le palier 3 (ADR 0005) met les écrans, l'interface et le son en Rust au-dessus de SGDK. L'inventaire de la
coquille de v4.1 (`docs/research/plan-essai-sgdk.md`, section 1) mesure une surface petite :

- 42 fonctions SGDK, 166 appels, tous dans `src/ui/`, `src/audio/`, `src/save/sram*.c` et `src/game/game.c` ;
- aucune de ces fonctions ne rend de pointeur ; aucun sprite, aucun rappel, aucune interruption ;
- 4 structures (`Image`, `TileSet`, `Palette`, `TileMap`), 2 variables (`palette_black`, `userTileMaxIndex`),
  4 macros utiles, 320 ressources `rescomp` ;
- 3 fonctions du jeu rendent un pointeur à du C, et LLVM lit un pointeur rendu dans `a0` aussi quand c'est Rust
  qui appelle. Une valeur déclarée `u32` passe par `d0` dans les deux sens (mesuré à la compilation).

## Décision

- **`sgdk-sys` est écrit à la main** et ne déclare que ce que le jeu utilise. Pas de `bindgen`.
- **Aucun intermédiaire C systématique.** Rust appelle SGDK directement. Un intermédiaire C n'est ajouté que si
  une mesure montre qu'un appel direct donne un résultat faux, et il est justifié un par un.
- **Pointeur rendu à travers la frontière** : déclaré `u32` côté Rust (adresse), dans les deux sens. La règle de
  l'ADR 0003 tient : aucune fonction de la frontière n'a un type de retour pointeur.
- **Macros de SGDK** : réécrites en Rust dans `sgdk-sys` (`const fn`, lecture volatile du port du VDP).
- **Contrôle automatique** : les signatures de `sgdk-sys` sont comparées aux en-têtes `/sgdk/inc` de l'image
  épinglée, et les 4 structures entrent dans la table de disposition de l'ADR 0003. Un écart fait échouer
  `make check`.
- **Ressources** : `rescomp` reste. Les déclarations Rust (`static` de type `Image`, `TileSet`, `Palette`, ou
  tableau d'octets avec sa taille) sont générées depuis les `.h` produits par `rescomp`.
- **Ordre du palier 3 : de bas en haut.** D'abord `ui`, `input`, `audio` et la SRAM, qui exportent leurs noms C
  comme le cœur ; puis les écrans ; `ui/screen.c` (la boucle) et `main` en dernier. Rust n'appelle jamais le C du
  jeu, sauf pendant l'essai.
- **`unsafe`** : `sgdk-sys` devient le second crate de frontière, avec `mp-ffi`. Il fournit des fonctions sûres
  (donnée `&'static` exigée pour `DMA_QUEUE`) et le type cellule de l'état `static` du jeu. Les crates des écrans
  sont `forbid(unsafe_code)`.

## Options écartées

- **`bindgen`** : `libclang` pour m68k, en-têtes écrits pour GCC, disposition calculée par clang, pour 42
  fonctions.
- **Un intermédiaire C par fonction SGDK** : 42 fonctions C permanentes sans besoin mesuré, contraires au cap de
  l'ADR 0005.
- **Les écrans d'abord, au-dessus du `ui` en C** : une centaine de liaisons jetables, et rien de prouvé sur SGDK
  avant la fin.
- **`main` en Rust dès le départ** : oblige à appeler 17 écrans C depuis Rust pour 258 lignes gagnées.

## Conséquences

- Le C écrit à la main visé en fin de palier 3 est nul, hors démarrage (`src/boot/`).
- Changer de version de SGDK demande de relancer le contrôle des signatures et de régénérer les ressources.
- Les appels de Rust vers SGDK ne sont pas intégrés par l'optimisation à l'édition de liens de GCC : la vitesse
  est un critère de l'essai.
- Si l'essai infirme un point (ABI d'un `bool`, adresse en `u32`, lecture des ressources), le repli prévu au
  plan s'applique à ce seul point et cet ADR est révisé avant d'être accepté.
