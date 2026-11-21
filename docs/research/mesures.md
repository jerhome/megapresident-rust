# Mesures du socle

Mesurées le 2026-11-22 avec `make check`, `make demos shots` et les commandes indiquées. Toolchain
`nightly-2026-11-20`, image SGDK épinglée par digest (`sha256:b0bb8a71...`), référence mega-president `v4.1`
(commit `bf34e435`), seul module traduit : `rng`.

## Tailles des ROM

| ROM | Fichier | Taille du fichier | `_etext` (symbol.txt) |
|---|---|---|---|
| 100 % C (`make rom-c`) | `out/rom_c.bin` | 1 179 648 octets | `0x4f690` (325 264 octets) |
| Hybride (`make rom`) | `out/rom.bin` | 1 179 648 octets | `0x4e89c` (321 692 octets) |

- Les deux fichiers ont la même taille, car SGDK arrondit l'image : la différence se lit dans `_etext`.
- Le code de la ROM hybride est plus petit de 3 572 octets (essai : 3 828 octets). GCC intégrait `rng` dans ses
  appelants (essai), alors que la version Rust est appelée par une fonction (non intégrée entre langages).

## Code Rust dans l'archive

Archive `out/libmpcore.a` (après retrait de `compiler_builtins` et ramasse-miettes par `ld -r --gc-sections`),
mesurée par `m68k-elf-size` :

| Profil | `.text` | Fichier `.a` |
|---|---|---|
| `opt-level = "s"` (profil du dépôt) | 336 octets | 10 524 octets |
| `opt-level = "z"` (`CARGO_PROFILE_RELEASE_OPT_LEVEL=z`) | 318 octets | 10 384 octets |

- Détail en `s` : `rng_seed` 26, `rng_next` 56, `rng_below` 46, `rng_range` 56, plus `Rng::below` (70) et
  `Rng::range` (82) hors ligne, soit 336 octets.
- `z` gagne 18 octets (5 %) sur un module aussi petit : écart sans conséquence ; à remesurer sur un module de
  calcul (`budget`) avant de trancher. Le profil du dépôt reste `"s"`.
- Sans le ramasse-miettes, l'archive contient tout `core` (1,3 Mo d'objet, dont 12 fonctions inutilisées avec des
  `BRA.L`) : le scanner ne peut être exigeant que sur le code atteignable depuis les exports.
- Le scanner (`scripts/scan_long_branches.sh`) ne signale rien sur les deux archives.
- Référence C : taille de `rng.c` seul non mesurée (GCC l'intègre à ses appelants) ; l'effet global est l'écart
  d'`_etext` ci-dessus.

## Captures (`make shots`)

Démos `1 3 5 8`, script `w30 A w30 A w30 A`, 6 s après le démarrage de BlastEm, 3 captures de la ROM C et
3 de la ROM hybride par démo. Une démo est conforme si au moins une capture hybride est identique pixel à pixel
(`compare -metric AE`) à une capture C : l'émulateur tourne en temps réel et la phase d'un curseur animé fait varier
la zone 8x8 en (8, 61) d'une capture à l'autre, y compris entre deux captures de la même ROM C.

| Démo | Résultat |
|---|---|
| 1 | identique |
| 3 | identique |
| 5 | identique (l'écart de 84 px de l'essai venait de ce curseur, pas de Rust) |
| 8 | identique |

Un échec de capture (fenêtre introuvable sur machine chargée) est réessayé deux fois.

## Tests

- `make test` : `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` passent.
- `make test-hybrid` : 139 893 vérifications, 0 échec (tests C de v4.1, `rng.c` remplacé par la bibliothèque Rust).
