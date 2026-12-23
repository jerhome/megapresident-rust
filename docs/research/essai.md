# Essai : Rust pour 68000 avec SGDK

Mené le 2026-11-21. Toolchain `nightly-2026-11-20` (rustc 1.102.0-nightly), image `ghcr.io/stephane-d/sgdk:latest`
(GCC 13.2.0), BlastEm 0.6.2 sous Xvfb. Code et scripts dans `essai/`.

**Verdict : viable**, avec quatre règles de compilation et une règle de frontière, toutes reportées dans les
ADR 0002 et 0003.

## Résultats

| Point | Résultat |
|---|---|
| Compilation `no_std` pour `m68k-unknown-none-elf` avec `-Zbuild-std=core` | ✅ en 10 s |
| Édition de liens dans une ROM SGDK | ✅ après les corrections ci-dessous |
| Arguments 8, 16 et 32 bits, signés ou non, valeurs rendues | ✅ identiques à GCC (pile, emplacements de 4 octets, retour dans `d0`) |
| Division et multiplication 32 bits | ✅ via `__divsi3`/`__mulsi3` de la libgcc de SGDK |
| Disposition d'une structure à champs mixtes (`u8`, `u32`, `i8`, `i16`, `[u8; 3]`, `i32`) | ✅ taille et décalages identiques à GCC |
| Structure modifiée par pointeur | ✅ |
| **Pointeur rendu par une fonction** | ❌ LLVM le rend dans `a0`, GCC l'attend dans `d0` |
| `rng` traduit, 1 000 `rng_next` puis 2 000 × 3 tirages `rng_below`/`rng_range` sur 68000 | ✅ identiques au C |
| Tests C de mega-president v4.1 sur PC avec `rng` en Rust (utilisé par 10 fichiers du cœur) | ✅ 139 893 vérifications, 0 échec |
| ROM v4.1 complète avec `rng` en Rust | ✅ construite, démarre, démos jouables |
| Captures de 4 démos, ROM C contre ROM hybride | 3 identiques ; démo 5 : écart dû à un curseur animé (voir plus bas) |
| Taille | `.text` de la ROM hybride plus petit de 3 828 octets : GCC intégrait `rng` à chaque appel |

## Pièges trouvés et corrections

1. **La cible vise le 68010 par défaut** (`"cpu": "M68010"`). Il faut `-C target-cpu=M68000`, sinon LLVM peut
   émettre des instructions que le 68000 ne connaît pas.
2. **Références relatives 16 bits vers `.rodata`** (`R_68K_PC16`, ici une table de `match`) : refusées à l'édition
   de liens (« relocation truncated to fit »), car les constantes sont à plus de 32 Ko du code dans la ROM.
   Correction : `-C code-model=medium` (références absolues 32 bits). Plus aucune `R_68K_PC16` dans l'archive.
3. **`compiler_builtins` contient du code 68020** : ses 92 alias (`__divsi3`, `__mulsi3`, `memcpy`, `sin`…) sont des
   sauts `BRA.L` (opcode `0x60FF`), lus par un 68000 comme un saut court vers une adresse impaire → Address Error
   au premier appel. `-C llvm-args=-disable-tail-calls` ne change rien. Correction : retirer `compiler_builtins`
   de l'archive (`essai/strip_builtins.sh`, devenu une étape de `cargo xtask core68k`, inutile avec la chaîne `llc` de
   l'ADR 0007) ; la libgcc et la libmd de SGDK fournissent ces fonctions. Notre propre
   code ne contenait aucun `BRA.L`, mais la règle du point 4 le surveille.
4. **Garde-fou** (remplacé depuis par l'outil Rust `tools/scan68k`, ADR 0007) : `essai/scan_long_branches.sh`
   désassemble avec `objdump -m68000` et signale tout `0x6xFF` (Bcc/BRA/BSR longs) et toute instruction non
   décodable. Il doit passer sur chaque archive avant l'édition de liens.
5. **Retour de pointeur** : `a0` côté LLVM, `d0` côté GCC. La frontière ne rend jamais de pointeur (ADR 0003).
6. Outillage : le point d'entrée de l'image SGDK (`sh -c "make … $@"`) découpe les arguments contenant des espaces ;
   on appelle `make` directement (`--entrypoint make`), comme le fait déjà le Makefile de mega-president.
   La bibliothèque Rust est passée par `LIBMD="/src/libsim.a /sgdk/lib/libmd.a"`.

## Points ouverts (étape 2)

- ~~**Démo 5**~~ **Expliqué le 2026-11-22 : artefact de capture, pas un défaut de Rust.** La zone d'écart (8×8 px en
  x=8, y=61) est un curseur animé. La même ROM 100 % C, capturée à 6 s puis à 6,3 s, y diffère déjà de 51 px ; une
  ROM 100 % C où `rng` n'est pas intégré diffère de la ROM C normale (102 px) ; une ROM hybride reconstruite a donné
  0 px contre la ROM C. Comme la capture tombe à un instant en secondes réelles, la phase de l'animation varie.
  Conséquence : les captures ne prouvent pas l'égalité ; la comparaison d'état en RAM (partie de référence) le fait.
- Vitesse : non mesurée. À faire sur un module de calcul (`budget`) avec `MP_DEBUG_PERF`.
- `opt-level` `"s"` contre `"z"` : différence non mesurée sur un module aussi petit que `rng`.
- `../mega-president` ou sous-module : l'essai a extrait le tag par `git archive v4.1`, sans toucher au dépôt ;
  ça suffit pour une référence figée. Recommandation : garder `git archive` du tag, piloté par le Makefile.
