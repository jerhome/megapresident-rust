# ADR 0002 — Chaîne d'outils : nightly épinglée, cible m68k-unknown-none-elf

Statut : accepté (2026-11-21), après l'essai (`docs/research/essai.md`)

## Contexte

La cible `m68k-unknown-none-elf` existe dans rustc depuis janvier 2025, en **Tier 3** : sans garantie de
compilation, sans `std`, sans tests dans la CI de Rust. Elle exige `-Zbuild-std`, donc une toolchain nightly avec
`rust-src`. LLD ne gère pas le 68000.

## Décision

- **Toolchain nightly épinglée à une date** dans `rust-toolchain.toml`, avec `rust-src`. On ne la met à jour que
  volontairement, ROM et tests différentiels relancés à chaque changement.
- Options obligatoires de la cible : `-C target-cpu=M68000` (la cible vise le 68010 par défaut) et
  `-C code-model=medium` (sinon des références relatives 16 bits vers `.rodata` débordent dans la ROM).
- `compiler_builtins` est **retiré de l'archive** avant l'édition de liens : ses alias utilisent `BRA.L`, une
  instruction 68020. `core` en contient aussi, dans des fonctions inutilisées : l'archive est réduite par
  `ld -r --gc-sections` aux seules fonctions atteintes depuis les exports C (1,3 Mo → 10 Ko).
  `__divsi3`, `__mulsi3`, `memcpy`… viennent de la libgcc et de la libmd de SGDK.
- Chaque archive passe un **scanner** (`objdump -m68000`) qui refuse tout branchement long `0x6xFF` et toute
  instruction que le 68000 ne décode pas.
- Le cœur est compilé avec `-Zbuild-std=core` (sans `alloc` : pas de tas, comme en C), en `crate-type = "staticlib"`.
- **L'édition de liens est faite par SGDK** (`m68k-elf-gcc` de l'image `ghcr.io/stephane-d/sgdk`), pas par rustc :
  aucun éditeur de liens m68k à installer dans le conteneur de développement.
- Profil de la cible : `panic = "abort"`, `opt-level = "s"` (ou `"z"` si l'essai le justifie), `lto = true`,
  `codegen-units = 1`. Le gestionnaire de panique fait une boucle infinie sur un écran d'erreur fourni par la
  coquille.
- L'image SGDK est épinglée par digest, au lieu de `:latest` comme dans mega-president.

## Écarts aux conventions communes (`../agents-home/docs/rust/CONVENTIONS.md`)

- Nightly au lieu de stable, pour la cible 68000 seulement : les tests sur PC tournent aussi en stable.
- `no_std` : `thiserror`, `tracing`, `rustls` et `anyhow` ne s'appliquent pas au cœur. Les erreurs sont des codes
  entiers, comme dans la référence C.
- « Terminé » ajoute deux vérifications aux trois commandes habituelles : compilation du cœur pour le 68000, et
  construction de la ROM.

## Risques

- Le générateur de code 68000 de LLVM est jeune (l'essai l'a confirmé : 68010 par défaut, `BRA.L`) : code plus
  gros que celui de GCC `-Os`, bugs de compilation possibles. Les tests différentiels exécutés **dans
  l'émulateur** (et pas seulement sur PC) détectent les erreurs de compilation.
- Disque WSL presque plein (94 % le 2026-11-21) : nightly et `rust-src` ajoutent environ 1 Go.
