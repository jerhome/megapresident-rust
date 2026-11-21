# Table de disposition

Source unique de la disposition des structures partagées entre la coquille C et le cœur Rust (ADR 0003), pour le
68000. La vérité vient de **GCC m68k** (image Docker SGDK) : `layout.py` extrait les en-têtes du tag de référence
de mega-president (`git archive`, sans toucher au dépôt), les compile pour le 68000 avec les options de SGDK
(`-m68000 -DSGDK_GCC`), puis lit tailles et décalages dans le DWARF et l'alignement par `_Alignof`.

Python 3.11 et sa bibliothèque standard suffisent (`tomllib`) : l'outil ne fait que piloter GCC et formater du
texte, comme `tools/content/gen_content.py` de mega-president. Un outil Rust demanderait un lecteur DWARF externe
(`gimli`) pour le même résultat.

## Fichiers

| Fichier | Rôle |
|---|---|
| `tools/layout/layout.toml` | la table : taille, alignement et champs (noms C et Rust, décalage, taille) |
| `crates/mp-ffi/src/layout_check.rs` | généré : assertions `const` compilées pour `target_arch = "m68k"` |
| `generated/layout_check.c` | généré : `_Static_assert` à compiler dans la ROM SGDK |

Une structure sans clé `rust` est « C seulement » : elle est vérifiée côté C, sans assertion Rust. À la main, on ne
modifie que les clés `rust` et la liste des structures ; le reste est réécrit par `--update`.

## Commandes

```bash
python3 tools/layout/layout.py --list                  # structures de src/sim/*.h et game/game_state.h
python3 tools/layout/layout.py --show Country Game     # disposition d'une structure, trous compris
python3 tools/layout/layout.py --add Country --rust mp_core::sim_state::Country
python3 tools/layout/layout.py --update                # relit GCC, réécrit la table et les fichiers générés
python3 tools/layout/layout.py --gen                   # régénère depuis la table seule (sans Docker)
python3 tools/layout/layout.py --check                 # échoue si table, fichiers générés et GCC divergent
```

`--check` compare la table au DWARF de GCC, les fichiers générés à ce que donnerait `--gen`, et compile
`generated/layout_check.c` avec `m68k-elf-gcc`. Le côté Rust est vérifié par le build 68000 de `mp-ffi`.

Variables : `MP_REF_REPO` (défaut `../mega-president`), `MP_SGDK_IMAGE` (défaut `ghcr.io/stephane-d/sgdk:latest`),
`MP_M68K_DIRECT=1` pour appeler `m68k-elf-gcc` directement (tâche de CI qui tourne déjà dans l'image SGDK).

## Traduire une structure

1. `--show Nom` donne les champs, leurs types et les trous de remplissage de GCC.
2. Écrire la structure `#[repr(C)]` dans `mp-core`, champs dans le même ordre.
3. `--add Nom --rust mp_core::module::Nom` (ou ajouter la clé `rust` si la structure est déjà dans la table),
   renommer au besoin les champs Rust dans la table, puis `--gen`.
4. Le build 68000 échoue sur tout écart. Le test `layout_table` de `mp-ffi` échoue si une structure `#[repr(C)]`
   de `mp-core` manque à la table.
