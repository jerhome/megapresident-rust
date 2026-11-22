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

## Matériel

**Disposition** :
La taille, l'alignement et le décalage de chaque champ d'une structure partagée, tels que le 68000 les voit
(gros-boutiste, alignement 2).
_À éviter_ : layout, format mémoire
