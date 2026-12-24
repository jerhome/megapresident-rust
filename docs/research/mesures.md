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
- Le scanner (`tools/scan68k`, ex-`scan_long_branches.sh`, lancé par `cargo xtask core68k`) ne signale rien sur les
  deux archives.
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

## Bug LLVM #152816 et chaîne « llc à jour » (2026-12-20)

**Défaut.** LLVM (23.1.6, celui de la nightly épinglée) insère un `MOVE` de copie entre l'instruction qui pose les
drapeaux et le `Bcc` qui les lit ; sur 68000 le `MOVE` réécrit N, Z, V, C (LLVM #152816, corrigé par la PR
llvm/llvm-project#168485, fusionnée le 2026-08-02). Le correctif encadre la copie : `move %sr,<ea>` ...
`move <ea>,%ccr`.

**Scanner** (`tools/scan68k`, 13 tests unitaires ; remplace `scan_long_branches.sh`, branché sur `make core68k`) :
signale `BRA/Bcc.L`, mots non décodables, et toute copie (`MOVE`, `MOVEQ`, `CLR`) entre un instruction qui pose les
drapeaux et un `Bcc/Scc/DBcc` dans le même bloc, sauf si elle est entre un `move %sr` et le `move ...,%ccr`
correspondant. Heuristique : elle peut signaler une copie voulue, et ne voit pas les lecteurs du bit X.

| Archive | Constat du scanner |
|---|---|
| `out/libmpcore.a` du 2026-11-22 (rustc seul, rng+effects+regions) | 7 cas : 3 dans `effects::sim_apply_effect` (`subb #24,%d0 ; movel %d1,%d0 ; bhis`, `addl %d0,%d4 ; movew %d2,%d4 ; bmis`, `subl #2500,%d1 ; movel %d0,%d1 ; bcss`), 1 dans `sim_region_update`, 1 dans `sim_region_gap_target`, 2 dans `sim_region_popularity` ; aucun dans `rng` |
| reconstruite aujourd'hui, rustc seul (`LLC=`) | les mêmes 7 cas (adresses décalées) |
| chaîne rustc + opt + llc 23.1.6 (celui de rustc) | les mêmes 7 cas ; objet **identique octet pour octet** à celui de rustc (6 528 octets) : la chaîne reproduit rustc |
| chaîne rustc + opt + llc 24.0.0git (a3d24e4a4eb6, assertions) | **aucun** ; le code contient des `movew %sr,%sp@-` ... `movew %sp@+,%ccr` autour des copies |

**Chaîne** (`cargo xtask core68k`, `make core68k LLC=<llc>`) : `cargo rustc -Zbuild-std=core ... -C save-temps`
conserve le module fusionné d'avant l'optimisation LTO (`*.lto.after-restriction.bc`, 850 000 octets) ;
`opt -passes='lto<O2>'` (composant `llvm-tools` de la nightly, ajouté à `rust-toolchain.toml`) rejoue la passe LTO de
rustc ; `llc -mtriple=m68k-unknown-none-elf -mcpu=M68000 -O2 -filetype=obj -function-sections -data-sections` fait
l'objet. `--emit=llvm-bc` seul ne convient pas : il donne le bitcode d'avant la LTO (12 464 octets, `core` en
déclarations). `LLC=` (vide) garde l'ancien chemin (rustc seul + `strip_builtins`) pour la contre-épreuve : le
scanner y échoue.

| Mesure | Avant (rustc seul, `strip_builtins`) | Après (llc 24.0.0git) |
|---|---|---|
| `libmpcore.a` | 884 824 octets | 6 760 octets (`.text` 2 482 octets ; un seul objet : ni `compiler_builtins`, ni `core` inutilisé) |
| `.text` de l'objet rustc seul | 2 636 octets (6 528 octets de fichier) | 2 482 octets |
| ROM de la partie (hybride), `_etext` | n/d | 0x1F020 = 126 752 octets, contre 0x1FB94 = 129 940 octets pour la ROM 100 % C |

- Banc 68000 jetable (`effects`, 256 clés scale/elec, 20 000 `apply_effect`, 5 000 `apply_effects`) : **fond vert**
  avec la nouvelle bibliothèque ; avec l'ancienne : exception « attempted to execute code at unmapped or I/O address ».
  Il faut ~150 s de BlastEm (le banc a besoin de plus de 45 s ; 12 s ne suffisent pas).
- `make check` vert avec `LLC=/workspace/other/llvm-m68k/bin/llc`.
- `make partie68k` : écrans finaux atteints (96 s dans chaque ROM), **0 pixel de différence**, 325 s au total.

## Banc 68000 : essai à blanc sans le `llc` épinglé (2026-12-21, ticket #2)

Faite sur un Mac (Docker Desktop, image SGDK épinglée, BlastEm 0.6.2 Linux dans un conteneur), avec le `llc` de la
nightly, donc avec le bug #152816. But : éprouver la ROM et le pilote, pas les modules.

- Liaison SGDK correcte (référence C renommée, banc, `libmpcore.a`), symboles attendus présents, ROM de 128 Kio.
- BlastEm `-D -b` sans écran : points d'arrêt, écriture du masque et lecture du rapport en RAM fonctionnent.
- Verdicts **sans valeur** : rouge dès les premiers cas, sans octet différent. Le scanner trouve 21 motifs CCR dans le
  banc lui-même (dont ses comparaisons) et 7 dans `mp-ffi`. Aucune combinaison essayée de `opt` (`O1` à `O3`) et de `llc`
  (`-O0` à `-O2`) n'en est exempte (8 au mieux) : le banc exige le `llc` épinglé.
- Durée par module avec un banc exact : non mesurée.

## Banc 68000 avec le `llc` épinglé (2026-12-21, ticket #2)

Même Mac, `llc` épinglé (`a3d24e4a4eb6`) lancé dans Docker ; scanner propre sur le banc et sur `mp-ffi`.

| Essai | Résultat |
|---|---|
| `rng` | vert, 40 301 cas, 45,2 s |
| `effects` | vert, 41 372 cas, 51,6 s |
| `regions` | **pas de verdict** : délai de 150 s dépassé au cas 3 335 de `sim_region_init`, aucun écart jusque-là |
| Contre-épreuve : `regions.c` modifié (inertie) | rouge, `sim_region_update`, en 1,0 s |
| Contre-épreuve : `libmpcore.a` de rustc seul, `effects` | rouge, saut à une adresse invalide (BlastEm s'arrête), en 1,2 s |

La durée visée (30 s par module) n'est pas tenue sur cette machine : à réduire, `regions` d'abord (13 cibles d'écart
recalculées par cas).

## Banc 68000 accéléré (2026-12-22, ticket #2)

Même Mac, mêmes cas. Durée par module, lancement de l'émulateur compris :

| Module | Avant | Lecture toutes les 64 images | et horloge 68000 ×7, deux modules à la fois |
|---|---|---|---|
| `rng` (40 301 cas) | 45,2 s | 8,6 s | 2,3 s |
| `effects` (41 372 cas) | 51,6 s | 15,5 s | 2,8 s |
| `regions` (40 157 cas) | délai dépassé | 73,3 s, vert | 14,4 s, vert |

- Cause principale : le pilote arrêtait l'émulateur à chaque image (4 échanges GDB, plus de 6 ms) pour environ 2 ms
  d'émulation.
- Des émulateurs orphelins (conteneurs Docker survivant à leur client) doublent ou triplent ces durées : vérifier
  qu'il n'en reste pas avant de mesurer.
- Sur OVH (Linux, sans Docker autour de BlastEm, autres vérifications en parallèle) : 2,2 s, 2,4 s et 23,8 s.
- Contre-épreuves rejouées avec ce pilote : `regions.c` modifié, rouge en 2,2 s ; bibliothèque de rustc seul, `effects`
  rouge en 1,0 s.
- Vérifications complètes sur OVH le même jour : `make check` vert, `make partie68k` à 0 pixel de différence, 350 s en
  tout avec `make -j3`.

## Groupe 2 du cœur, avec le `llc` corrigé (2026-12-23, ticket #4)

Sur OVH, `llc` `a3d24e4a4eb6+pr233572` (second bug de `llc`, indice des tableaux locaux : ADR 0007), arbre 6d64841.
Scanner propre sur le banc et sur `mp-ffi`.

| Module | Cas | Durée du banc 68000 |
|---|---|---|
| `rng` | 40 301 | 3,4 s |
| `effects` | 41 372 | 5,0 s |
| `regions` | 40 157 | 24,5 s |
| `opinion` | 20 072 | 11,5 s |
| `economy` | 10 004 | 3,8 s |
| `parliament` | 70 675 | 6,0 s |
| `senate` | 100 920 | 13,2 s |

- Les sept modules sont verts ; `make check` vert ; `make partie` : traces identiques (36 parties, 1 411 tours).
- `make partie68k` : 0 pixel de différence, 248 s.
- Part de Rust (`cargo xtask ratio`) : 4,5 % avant le lot, 10,4 % après.

## Vérifications 68000 accélérées (2026-12-23)

Sur OVH, partagé avec une compilation de LLVM, cœur entier (15 modules, 3cb9adb).

- `make partie68k` : les deux ROM tournent en même temps et l'écran final est capturé dès qu'il apparaît, au lieu de
  deux attentes fixes de 110 s à la suite (242 s en tout). Résultat inchangé : 0 pixel de différence ; contre-épreuve
  (`rng.c` modifié) rouge, 9 056 pixels.
- `make banc68k` : file continue de deux émulateurs, modules les plus longs d'abord. Les 15 modules sont verts, mêmes
  nombres de cas ; 148 s compilation de xtask comprise.
- Vitesse, visible depuis que la durée est mesurée : sur OVH sans autre travail de notre part, deux essais, la ROM C
  finit en 71,1 et 71,8 s, la ROM hybride en 98,5 et 96,7 s (démarrage de l'émulateur compris, pas de 2 s). Le cœur
  Rust est donc 37 % plus lent sur cette partie, soit environ 18 ms de plus par tour en moyenne (une image) ; le tour
  le plus lourd n'est pas mesuré. Piste non essayée : `opt-level` (`"s"` aujourd'hui).
- Validation du tout avec le `llc` `+pr233572+extload` (c85fb32) : `make check`, `make banc68k` (15 modules) et
  `make partie68k` (0 pixel) verts, 253 s ensemble avec `make -j3`, compilation à froid comprise.
- Pile maximale (`make pile`, 3cb9adb) : 882 octets en hybride, 1 042 en C, pour une réserve de 2 048.
- Part de Rust (`cargo xtask ratio`) : 10,4 % avant la fusion du cœur, 31,8 % après.

## Vitesse du cœur (2026-12-24, ticket #10)

`make vitesse` : les ROM de la partie de référence se chronomètrent elles-mêmes, en lignes vidéo émulées (NTSC, 64 µs), et
`cargo xtask vitesse` relit les mesures en RAM. Résultat indépendant de la charge de la machine. Un « tour » va du budget
à l'événement, sans la somme de contrôle de l'état en fin de tour. Le reste du pilote (tirages, sommes des résultats
d'actions), identique en C et en Rust, y est compté : il rapproche un peu les rapports de 100 %. 36 parties, 1 411 tours
et 42 étapes d'élection. Le chronomètre est en C dans la ROM de test, parce qu'il fait partie du pilote de la partie, qui
doit être le même dans les deux ROM.

**L'écart de 37 % était sous-estimé** : la somme de contrôle de l'état le diluait. Sur les tours seuls, il était de 60 %.

| Cœur | `opt-level` | Tours, total | Tour moyen | Tour le plus lourd | `sim_end_turn`, total |
|---|---|---|---|---|---|
| C (GCC, `-O3`) | | 48,7 s | 33,5 ms | 49,6 ms | 38,2 s |
| Rust, avant | `"s"` | 77,8 s (160 %) | 53,6 ms | 81,3 ms (164 %) | 55,4 s (145 %) |
| Rust, avant | 2 | 63,3 s (130 %) | 43,6 ms | 62,1 ms (125 %) | 47,6 s (125 %) |
| Rust, avant | 3 | 63,3 s (130 %) | 43,5 ms | 61,8 ms (125 %) | 47,6 s (125 %) |
| Rust, calculs adaptés | `"s"` | 68,7 s (141 %) | 47,3 ms | 72,4 ms (146 %) | 48,2 s (126 %) |
| **Rust, calculs adaptés** | **2** | **53,3 s (110 %)** | **36,7 ms** | **55,5 ms (112 %)** | **38,2 s (100 %)** |
| Rust, calculs adaptés | 3 | 53,5 s (110 %) | 36,8 ms | 55,6 ms (112 %) | 38,4 s (100 %) |

Taille et pile de la ROM hybride de la partie de référence (`make pile`), calculs adaptés :

| `opt-level` | Code (`_etext`) | RAM statique | Pile maximale (réserve : 2 048) |
|---|---|---|---|
| `"s"` | 125 000 octets | 1 572 octets | 890 octets |
| **2** | 138 372 octets | 1 572 octets | 922 octets |
| 3 | 149 776 octets | 1 572 octets | 954 octets |

- ROM du jeu : code 318 264 octets en `"s"`, **331 124 en 2**, 343 808 en 3 ; fichier de 1 048 576 octets en `"s"`,
  1 179 648 en 2 et 3 (2 Mo au plus) ; RAM statique 7 960 octets dans les trois cas (32 Ko au plus).
- Marge restante : hors `sim_end_turn` (actions du joueur, événement), le Rust prend encore 15,1 s contre 10,5 s en C,
  soit 144 %. Le tour entier tient l'objectif ; c'est là qu'il faudrait chercher si un écran paraissait lent.
- Vérifications sur OVH : `make check` vert, `make banc68k` vert (15 modules), `make partie68k` à 0 pixel.
- Rejouer la LTO en `lto<O3>` au lieu de `lto<O2>` ne change rien (mesuré avec `opt-level = 3`).
- Calculs adaptés, trouvés en relevant l'instruction en cours à chaque image (profil jetable, non gardé) :
  - `regions` : la table des lois est lue une fois par tour, et non une fois par région ; pas de division pour une
    sensibilité neutre ;
  - `mul16` (`sim_state.rs`) : LLVM n'emploie `MULS` que si les deux facteurs sont visiblement des `i16` ; sinon il
    appelle `__mulsi3`. Appliqué à `regions`, `opinion` et `sim_popularity` ;
  - `events_draw` : l'éligibilité de chaque événement est évaluée une fois par tirage, et non deux.
- Le scanner refusait à tort `budget_year_close` en `opt-level` 2 : deux sauvegardes des drapeaux imbriquées, dans deux
  registres. Il suit maintenant l'emplacement de chaque sauvegarde ; la contre-épreuve (rustc seul) reste rejetée,
  avec le même nombre de cas qu'avant (165).
