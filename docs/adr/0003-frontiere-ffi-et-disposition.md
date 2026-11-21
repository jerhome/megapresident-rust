# ADR 0003 — Frontière FFI et disposition des structures partagées

Statut : accepté (2026-11-21), après l'essai (`docs/research/essai.md`)

## Contexte

La coquille C manipule directement l'état du pays (`Country`, dans `sim/sim_state.h`) et la sauvegarde
(`save/gamesave.h`) écrit en SRAM une **copie brute des octets** de la struct `Game`. Toute différence de
disposition entre C et Rust casse donc à la fois l'affichage et les sauvegardes existantes.

Sur 68000, GCC et LLVM annoncent la même disposition (gros-boutiste, entiers de 32 bits alignés sur 2 octets),
et les arguments passent par la pile. L'essai a mesuré l'appel croisé GCC ↔ LLVM : arguments sur la pile dans
des emplacements de 4 octets, entiers rendus dans `d0`, disposition identique.
Seule différence : **LLVM rend les pointeurs dans `a0`, GCC les attend dans `d0`.**

## Décision

- **Les en-têtes C de mega-president restent la source de vérité** de la frontière tant que des modules C
  subsistent. Les structures Rust partagées sont `#[repr(C)]` et écrites à la main.
- La disposition est vérifiée **des deux côtés, pour le 68000** : assertions de compilation en Rust
  (`size_of`, `offset_of!`) et `_Static_assert` en C, générées à partir d'une même table par un outil du repo.
  Une vérification sur PC ne suffit pas : l'alignement y est différent.
- La frontière n'utilise que des entiers, des pointeurs vers des structures `#[repr(C)]` et des pointeurs vers des
  données constantes. **Aucune fonction ne rend de pointeur** (on rend un indice, ou on remplit un paramètre de
  sortie), aucune structure passée ou rendue par valeur, aucun pointeur de fonction en premier jet.
- Tout le code `unsafe` vit dans un seul crate de frontière ; le reste du cœur est `forbid(unsafe_code)`, et chaque
  bloc `unsafe` porte un commentaire `// SAFETY:`.
- Les noms des fonctions exportées restent ceux du C (`sim_*`, `rng_*`, `law_*`…) : la coquille ne change pas.

## Conséquences

- Une modification d'une structure partagée se fait en même temps dans l'en-tête C, la structure Rust et la table
  de disposition ; l'outil refuse la compilation sinon.
- Les données constantes du contenu (`events_data.c`, lois, régions) restent générées par
  `tools/content/gen_content.py` ; leur passage en Rust est une décision à prendre plus tard.
