# Plan d'essai — chaîne « bitcode → `llc` épinglé » et banc 68000

Décision : ADR 0007. But : prouver que la chaîne qui remplace la génération de code de rustc pour le 68000 donne
une ROM hybride exacte, puis rendre le banc 68000 permanent. Rédigé le 2026-12-20.

## 1. Point de départ (mesures du diagnostic)

- Nightly `nightly-2026-11-20` (rustc 1.102, LLVM 23.1.6) : correctif #168485 absent.
- `make check` vert ; `make partie68k` rouge (36 parties divergentes, plantage) ; banc 68000 jetable de `effects`
  rouge (`/tmp/claude-1000/s/621406689111/scratchpad/banc68k/run.sh`, ~15 s, à recopier : le dossier est jetable).
- Trois motifs CCR connus dans `mp_core::effects::sim_apply_effect` (ADR 0007, Contexte).
- `llc` : construction en cours sur OVH (`~/other/opt/llvm-m68k/build.sh`), 1 908 étapes `ninja`, 4 cœurs.

## 2. Recette de `llc` (à versionner dans `cargo xtask llvm-m68k`)

Commit `a3d24e4a4eb6066c4f3cb0cab31c452994c1c635` de `llvm/llvm-project`, CMake + Ninja :
`CMAKE_BUILD_TYPE=Release`, `LLVM_ENABLE_ASSERTIONS=ON`, `LLVM_TARGETS_TO_BUILD=""`,
`LLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k` (ou `LLVM_TARGETS_TO_BUILD=M68k` selon la version), sans projets
(`LLVM_ENABLE_PROJECTS` vide), cibles `llc llvm-dis llvm-objdump llvm-as`. Sortie : `bin/` + `LLVM_COMMIT`.
Les options réellement employées sont recopiées ici depuis `build.sh` à la fin de la construction.

## 3. Étapes et critères de réussite

| # | Étape | Réussite (mesurable) |
|---|---|---|
| C0 | Outils disponibles là où tourne `make core68k` | `llc --version` affiche la cible m68k ; `LLVM_COMMIT` = commit épinglé ; s'il ne tourne pas dans le conteneur de développement (bibliothèques), `core68k` passe par `ovh-other` |
| C1 | rustc émet un seul module bitcode (LTO complète, `-Zbuild-std=core`) | un seul `.bc` ; `llvm-dis` montre les exports de `mp-ffi` définis ; symboles indéfinis limités à la libgcc et à la libmd de SGDK (liste consignée) |
| C2 | `llc` épinglé produit l'objet 68000, archivé en `out/libmpcore.a` | aucune assertion ; scanner des `BRA.L` propre ; **0 motif CCR** |
| C3 | Contre-épreuve du scanner | sur la `libmpcore.a` de la nightly : les 3 motifs de `sim_apply_effect` sont trouvés |
| C4 | Banc jetable `effects` | `run.sh <nouvelle libmpcore.a>` : **VERDICT GREEN** |
| C5 | ROM hybride | `make rom` puis `make partie68k` : 36 parties, écrans finaux identiques au C |
| C6 | Non-régression | `make check` vert |
| C7 | Coût | taille de `.text` de `libmpcore.a` ≤ 110 % de celle de la nightly ; durée de `make core68k` consignée |

C1 à C7 et leurs valeurs vont dans `docs/research/mesures.md`. Repli si C1 échoue (rustc n'émet pas le module
après LTO) : `-C linker-plugin-lto` et `llvm-link` des bitcodes des rlibs, puis `llc` ; si C2 échoue (lecture du
bitcode de LLVM 23) : épingler un commit de LLVM plus proche de la branche de rustc qui contient le correctif.

## 4. Scanner du motif CCR (outil Rust)

Outil Rust (`tools/scan68k` ou `cargo xtask scan68k`), sur le désassemblage de `llvm-objdump` ou de
`m68k-elf-objdump -m68000`. Il remplace `scripts/scan_long_branches.sh` et garde ses deux règles (`0x6xFF`,
instruction non décodée). Règle CCR, par fonction et par bloc de base (un bloc s'arrête à une cible de branchement
ou après un branchement) :

- **lecteur** : `Bcc` (hors `BRA`, `BSR`), `Scc`, `DBcc`, `ADDX`, `SUBX`, `NEGX`, `ROXL`, `ROXR`,
  `MOVE from SR/CCR` ;
- **poseur voulu** : instruction arithmétique, logique, de comparaison ou de test (`ADD`, `SUB`, `CMP`, `TST`,
  `AND`, `OR`, `EOR`, `NEG`, décalages…) ;
- **copie qui écrase** : `MOVE` vers un registre de données ou la mémoire, `MOVEQ`, `CLR`, `EXT`, `SWAP`.
  `MOVEA` et `EXG` ne touchent pas les drapeaux et ne comptent pas ;
- **motif** : poseur voulu, puis au moins une copie qui écrase, puis un lecteur, sans autre poseur voulu entre eux.
  Signature observée : la copie écrase le registre de destination du poseur (`subb #24,%d0 ; movel %d1,%d0`).

Le scanner liste chaque motif (fonction, adresse, trois instructions) et sort en erreur. Pas de liste
d'exceptions : un faux positif mesuré se traite en affinant la règle, avec la mesure dans
`docs/research/mesures.md`.

## 5. Banc différentiel 68000 permanent

Exigence et emplacement : ADR 0007, section « Banc différentiel 68000 par module ». Réalisation après C4, en
reprenant `main.c` et `ref_effects.c` du banc jetable, traduits en Rust (`crates/mp-bench68k`), et le pilote
`run.sh` en `cargo xtask banc68k`. Critères :

- `effects` et `regions` verts avec la chaîne `llc` ;
- contre-épreuves : référence modifiée → rouge ; `libmpcore.a` de la nightly → `effects` rouge ;
- durée ≤ 30 s par module ; verdict lu en RAM, sans ImageMagick ;
- `make banc68k` ajouté au « terminé » d'un module (ADR 0004 amendé).
