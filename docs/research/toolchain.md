# Rust sur 68000 et Megadrive : état des lieux

Recherche du 2026-11-21. À relire avant de changer de toolchain ou d'adopter un crate tiers.

## Compilateur

- `m68k-unknown-none-elf` : cible **Tier 3**, ajoutée par la PR rust-lang/rust #135085 (janvier 2025).
  Pas de `std` (`std: false`), pas d'outils hôtes, pas de tests du compilateur pour cette cible. Recommandation
  officielle : `-Zbuild-std` pour construire `core` (et `alloc` si besoin).
- L'éditeur de liens prévu par la cible est `m68k-linux-gnu-ld` : LLD ne gère pas le 68000. Pour une bibliothèque
  statique reliée par SGDK, rustc n'a pas besoin d'éditeur de liens (ADR 0002).
- `m68k-unknown-linux-gnu` existe aussi (Tier 3), sans intérêt ici.
- Dans le conteneur le 2026-11-21 : rustc 1.100.0 stable seulement, aucune nightly ; les deux cibles m68k
  apparaissent dans `rustc --print target-list`. Aucun binutils m68k installé ; l'image `ghcr.io/stephane-d/sgdk`
  est présente localement.

## Crates et projets Megadrive

| Projet | État |
|---|---|
| `megadrive-sys` | Une seule version (0.1.0, février 2021) ; exige une version modifiée de LLVM et de Rust |
| `rust-mega-drive` (ricky26) | Preuve de concept ; chaîne d'outils sur mesure via Docker |
| `mdrs` (SpacePython12) | Démo bare metal en nightly ; le README juge le support m68k « très instable » |
| `ages` | Nom réservé, rien d'utilisable |
| `moa`, `r68k` | Émulateurs (Genesis, 68000) en Rust : pas pour produire une ROM |

Conclusion : aucun crate à reprendre pour le matériel. La coquille reste en C avec SGDK (ADR 0001).

## Points à vérifier pendant l'essai

- Le code objet produit par LLVM pour le 68000 de base (sans instructions 68020+) est accepté par
  `m68k-elf-ld` de SGDK.
- Convention d'appel GCC ↔ LLVM : arguments sur la pile, registre de retour des entiers et des pointeurs,
  registres préservés par l'appelé.
- Disposition `#[repr(C)]` identique à celle de GCC pour `Country` et `Game`.
- Taille et vitesse : `rng`, puis un module de calcul (`budget`), en Rust et en C (`-Os`), comparés dans la ROM.
- Absence d'appels implicites à des fonctions absentes (`memcpy`, `memset`, division 32 bits `__divsi3`…) : les
  fournir par `compiler_builtins` ou par la libgcc de SGDK.

## Sources

- [rustc : m68k-unknown-none-elf](https://doc.rust-lang.org/rustc/platform-support/m68k-unknown-none-elf.html)
- [PR rust-lang/rust #135085](https://github.com/rust-lang/rust/pull/135085)
- [megadrive-sys](https://docs.rs/crate/megadrive-sys/latest)
- [rust-mega-drive](https://awesome.ecosyste.ms/projects/github.com%2Fricky26%2Frust-mega-drive)
- [mdrs](https://github.com/SpacePython12/mdrs)
- [ages](https://github.com/underlogic/ages)
- [moa](https://github.com/transistorfet/moa)
