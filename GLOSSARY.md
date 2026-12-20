# megapresident-rust

Vocabulaire de la traduction en Rust du cœur de Mega Président. Le vocabulaire du jeu lui-même (mandat, jauges,
lois, cohabitation…) est celui de `../mega-president/docs/REGLES.md`.

## Les deux moitiés de la ROM

**Cœur** :
La logique de simulation du jeu, sans dépendance au matériel : état du pays, tours, votes, élections,
événements. Correspond à `src/sim/` de mega-president.
_À éviter_ : moteur, simulation (seul), logique

**Coquille** :
Tout ce qui parle au matériel ou à SGDK : écrans, interface, son, manette, SRAM, démarrage. En C aujourd'hui, elle
passe en Rust au palier 3 (ADR 0005, 0006), sauf SGDK lui-même et le démarrage.
_À éviter_ : front, UI (désigne seulement une partie de la coquille), runtime

**Frontière** :
L'ensemble des fonctions et des structures partagées par le cœur et la coquille, de part et d'autre du FFI.
_À éviter_ : bindings, glue, API (seul)

## Traduction

**Référence C** :
La version C d'un module du cœur, figée à un tag de mega-president, qui définit le comportement attendu de sa
traduction Rust.
_À éviter_ : original, ancien code, legacy

**Module traduit** :
Un module du cœur dont la version Rust remplace la version C dans la ROM, après avoir passé les tests
différentiels.
_À éviter_ : module porté, module migré

**Test différentiel** :
Un test qui exécute la référence C et la version Rust sur les mêmes entrées (graine, suite d'actions) et exige
des états identiques.
_À éviter_ : test de non-régression, test miroir

**Essai** :
Le mini-projet qui précède toute traduction et vérifie que la chaîne d'outils Rust pour 68000 produit du code
utilisable dans une ROM SGDK.
_À éviter_ : spike, POC, prototype

**Banc 68000** :
Le test différentiel d'un module exécuté sur le 68000 émulé : la référence C (compilée par GCC) et la version Rust
(compilée par la chaîne de la ROM) reçoivent les mêmes entrées dans une ROM de test ; le premier écart est désigné
(ADR 0007).
_À éviter_ : banc émulateur, test sur cible

## Matériel

**Disposition** :
La taille, l'alignement et le décalage de chaque champ d'une structure partagée, tels que le 68000 les voit
(gros-boutiste, alignement 2).
_À éviter_ : layout, format mémoire

**Motif CCR** :
Une copie de registre (`MOVE`, `MOVEQ`…) insérée par le compilateur entre l'instruction qui pose les drapeaux du
registre CCR et celle qui les lit (branchement conditionnel) : sur 68000 la copie réécrit les drapeaux, le test
porte sur la mauvaise valeur. Bug LLVM #152816 ; détecté par le scanner de `make core68k` (ADR 0007).
_À éviter_ : bug des flags, bug CCR (seul)

**`llc` épinglé** :
Le générateur de code de LLVM main, à un commit fixé, qui fait l'objet 68000 du cœur à partir du bitcode de rustc
tant que la nightly n'embarque pas le correctif du motif CCR (ADR 0007).
_À éviter_ : LLVM maison, toolchain patchée
