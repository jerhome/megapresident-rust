# ADR 0002 — Chaîne d'outils : nightly épinglée, cible m68k-unknown-none-elf

Statut : accepté (2026-11-21), après l'essai (`docs/research/essai.md`) ; amendé par l'ADR 0007 (2026-12-20) :
l'objet 68000 est produit par un `llc` de LLVM main épinglé, et le scanner est un outil Rust ; `opt-level` passé de
`"s"` à 2 (2026-12-24, ticket #10).

## Contexte

La cible `m68k-unknown-none-elf` existe dans rustc depuis janvier 2025, en **Tier 3** : sans garantie de
compilation, sans `std`, sans tests dans la CI de Rust. Elle exige `-Zbuild-std`, donc une toolchain nightly avec
`rust-src`. LLD ne gère pas le 68000.

## Décision

- **Toolchain nightly épinglée à une date** dans `rust-toolchain.toml`, avec `rust-src`. On ne la met à jour que
  volontairement, ROM et tests différentiels relancés à chaque changement.
- Options obligatoires de la cible : `-C target-cpu=M68000` (la cible vise le 68010 par défaut) et
  `-C code-model=medium` (sinon des références relatives 16 bits vers `.rodata` débordent dans la ROM), dans
  `.cargo/config.toml`. Avec `llc`, le modèle de code passe par le bitcode : mesuré le 2026-12-20, aucune relocation
  `R_68K_PC16` dans `out/libmpcore.a` (74 `R_68K_32`).
- **Chaîne de `make core68k` (depuis l'ADR 0007, `cargo xtask core68k`)** : la génération de code de rustc n'est plus
  employée pour le 68000. `cargo rustc ... -C save-temps` garde le module LLVM fusionné de la LTO complète
  (`*.lto.after-restriction.bc`, `core` compris) ; `opt -passes='lto<O2>'` (composant `llvm-tools` de la nightly,
  dans `rust-toolchain.toml`) rejoue la passe LTO de rustc ; un `llc` de LLVM main épinglé par commit (variable
  `LLC` du Makefile) fait l'objet (`-mcpu=M68000 -O2 -filetype=obj -function-sections -data-sections
  -code-model=medium -relocation-model=static`), archivé
  en `out/libmpcore.a`. Cet objet ne contient que le code atteint depuis les exports : ni `compiler_builtins`, ni
  `core` inutilisé (884 824 → 6 760 octets, `docs/research/mesures.md`). Avec le `llc` de rustc (23.1.6), la même
  chaîne donne un objet identique octet pour octet à celui de rustc : elle ne change que la version de LLVM.
- `__divsi3`, `__mulsi3`, `memcpy`… viennent de la libgcc et de la libmd de SGDK.
- **Chemin rustc seul** (`LLC=` vide), gardé pour la contre-épreuve et pour les critères de sortie de l'ADR 0007 :
  `compiler_builtins` est **retiré de l'archive** (`cargo xtask core68k`) avant l'édition de liens, car ses
  alias utilisent `BRA.L`, une instruction 68020 ; `core` en contient aussi, dans des fonctions inutilisées :
  l'archive est réduite par `ld -r --gc-sections` aux seules fonctions atteintes depuis les exports C.
- Chaque archive passe un **scanner en Rust** (`tools/scan68k`, appelé par `cargo xtask core68k` sur le désassemblage
  de `m68k-elf-objdump -d -m68000` de l'image SGDK), qui remplace `scripts/scan_long_branches.sh`. Il refuse tout
  branchement long `0x6xFF`, tout mot que le 68000 ne décode pas et, depuis l'ADR 0007, le motif CCR (copie de
  registre entre la pose et la lecture des drapeaux, sauf encadrée par `move %sr` … `move …,%ccr`).
- Le cœur est compilé avec `-Zbuild-std=core` (sans `alloc` : pas de tas, comme en C), en `crate-type = "staticlib"`.
- **L'édition de liens est faite par SGDK** (`m68k-elf-gcc` de l'image `ghcr.io/stephane-d/sgdk`), pas par rustc :
  aucun éditeur de liens m68k à installer dans le conteneur de développement.
- Profil de la cible : `panic = "abort"`, `opt-level = 2`, `lto = true`, `codegen-units = 1`. `"s"` jusqu'au
    2026-12-24 : 2 réduit de 22 % la durée des tours pour 13 Ko de plus ; 3 n'apporte rien
  (`docs/research/mesures.md`). Le gestionnaire de panique fait une boucle infinie sur un écran d'erreur fourni par la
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
  gros que celui de GCC `-Os`, bugs de compilation possibles (l'ADR 0007 en traite un, LLVM #152816). Les tests
  différentiels exécutés **dans l'émulateur** (et pas seulement sur PC) détectent les erreurs de compilation.
- Disque WSL presque plein (94 % le 2026-11-21) : nightly et `rust-src` ajoutent environ 1 Go.
