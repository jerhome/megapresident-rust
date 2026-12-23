# Étude et plan d'essai : Rust → SGDK

Rédigé le 2026-11-22 par `architecte-rust`, pour préparer le palier 3 (ADR 0005). Référence : mega-president
`v4.1` (commit `bf34e435`), SGDK 2.09 de l'image épinglée (GCC 13.2.0), toolchain `nightly-2026-11-20`.
Décision d'architecture : projet d'[ADR 0006](../adr/0006-liaisons-sgdk-et-ordre-du-palier-3.md).

**Résumé.** La coquille de v4.1 appelle 42 fonctions SGDK (166 appels), n'utilise ni sprite, ni rappel, ni
interruption, et **aucune fonction SGDK qui rend un pointeur**, hors `strcat` qui ne sera pas liée. Les liaisons
s'écrivent donc à la main, sans intermédiaire C. L'essai porte sur l'écran d'aide.

## 1. Inventaire mesuré

### Méthode

- Périmètre : `src/screens/`, `src/ui/`, `src/audio/`, `src/game/`, `src/main.c`, `src/save/sram*.c` (63 fichiers
  `.c` et `.h`).
- La ROM de référence a été construite en gardant les objets. Les fonctions SGDK **réellement liées** sont les
  symboles non définis (`m68k-elf-nm`, type `U`) des objets de la coquille que `libmd.a` définit. Les appels sont
  comptés dans les sources (commentaires et chaînes retirés). Les macros, types et variables viennent des en-têtes
  `/sgdk/inc`.
- Les deux comptages se recoupent : 166 appels, soit `ui` 105, `save` 29, `audio` 28, `game` 4.

### Fonctions SGDK appelées : 42 fonctions, 166 appels

| Famille | Fonctions | Appels | Détail (nombre d'appels) |
|---|---|---|---|
| `VDP_*` | 13 | 54 | `fillTileMapRect` 10, `clearTileMapRect` 8, `setTileMapXY` 7, `loadTileSet` 6, `setTileMapEx` 5, `clearPlane` 4, `setBackgroundColor` 4, `setEnable` 3, `loadTileData` 2, `setTileMapDataRow` 2, `setPlaneSize` 1, `setScreenWidth320` 1, `fillTileMapRectInc` 1 |
| `PAL_*` | 7 | 38 | `setPalette` 12, `setColors` 9, `isDoingFade` 8, `getColors` 4, `fade` 2, `interruptFade` 2, `fadeOut` 1 |
| `SRAM_*` | 5 | 32 | `disable` 10, `writeByte` 8, `enable` 6, `enableRO` 4, `readByte` 4 |
| `XGM2_*` | 11 | 20 | `playPCMEx` 3, `stopPCM` 3, `isProcessingFade` 3, `fadeOutAndStop` 2, `setFMVolume` 2, `setPSGVolume` 2, `isPlayingPCM` 1, `fadeIn` 1, `load` 1, `playTrack` 1, `stop` 1 |
| Divers | 6 | 22 | `getTick` 16, `SYS_doVBlankProcess` 2, `JOY_readJoypad` 1, `Z80_loadDriver` 1, `memset` 1, `memsetU32` 1 |

Hors de ces 42 fonctions :

- `strcat` (SGDK, `string.h`) : 87 appels, tous dans `src/screens/` (ex. `scr_budget.c:62`). C'est la seule
  fonction SGDK liée qui **rend un pointeur** (`char *`). Sa valeur rendue n'est jamais utilisée, et Rust
  construira ses textes sans elle : elle ne sera pas liée.
- `getSubTick` : 2 appels, seulement sous `MP_DEBUG_PERF` (`ui/screen.c:169` et `:181`).
- `SYS_die` : 1 appel, dans `src/boot/stack_guard.c:11` (garde-fou de pile de GCC, hors périmètre).
- `src/screens/` et `src/main.c` n'appellent **aucune** fonction `VDP_*`, `PAL_*`, `JOY_*` ou `XGM2_*` : tout
  passe par `src/ui/` et `src/audio/`.

### Points d'ABI

| Sujet | Mesure |
|---|---|
| Fonctions SGDK qui rendent un pointeur | 0 parmi les 42 (1 avec `strcat`, non liée) |
| Fonctions qui rendent `bool` (`u8`) | 6 : `PAL_isDoingFade`, `XGM2_isProcessingFade`, `XGM2_playPCMEx`, `VDP_setTileMapEx`, `SYS_doVBlankProcess`, et `XGM2_isPlayingPCM` (`u8`) |
| Énumérations passées en argument | `VDPPlane`, `TransferMethod`, `SoundPCMChannel` : 4 octets chacune (mesuré avec GCC m68k) |
| Plus grand nombre d'arguments | 10 (`VDP_setTileMapEx`, `ui/ui_art.c:130`) |
| Fonctions à arguments variables | 0 (`sprintf`, `KLog` non liés) |
| Fonctions du jeu qui rendent un pointeur à du C | 3 : `ui_text_wrap_line` (`ui/ui.h:144`), `game_month_name` (`game/game.h:34`), `ui_map_region_name` (`ui/ui_map.h:62`) |
| Pointeurs de fonction du jeu | `Screen` (4 champs, `ui/screen.h:35`), `screen_set_enter_hook` (`ui/screen.h:48`), `ui_list_set_enabled_by` (`ui/ui.h:205`) |

Mesure de compilation faite pour cette étude (Rust `m68k-unknown-none-elf`, `-C target-cpu=M68000`, assembleur
lu) :

- un `u8` rendu par le C est testé sur l'octet bas de `d0` seulement (`cmpi.b #0, %d0`) ;
- un argument `u16` est poussé dans un emplacement de 4 octets, étendu par des zéros ;
- une fonction C déclarée en Rust `-> *const u8` est lue dans `a0` (**le piège de l'ADR 0003 existe aussi dans le
  sens Rust → C**), mais déclarée `-> u32` elle est lue dans `d0`, comme GCC la rend ;
- une fonction Rust exportée `-> u32` rend dans `d0` : elle convient à un appelant C qui attend un pointeur ;
- un tableau `static` d'adresses de ressources produit `.long ts_ui_font` (référence absolue de 32 bits).

Ces points restent à confirmer à l'exécution : c'est l'objet de l'essai.

### Structures, types et variables partagés

| Élément | Taille (GCC m68k) | Usage dans la coquille |
|---|---|---|
| `Image` (`Palette *`, `TileSet *`, `TileMap *`) | 12 octets | `ui/ui_art.c` seulement : 19 accès aux champs |
| `TileSet` (`compression`, `numTile`, `tiles`) | 8 octets | `numTile` 8 accès, `tiles` 1 (`ui/ui.c:240`) |
| `Palette` (`length`, `data`) | 6 octets | `data` 19 accès |
| `TileMap` (`compression`, `w`, `h`, `tilemap`) | 10 octets | `w` et `h` : 6 accès (`ui/ui_art.c`) |
| Sprites (`Sprite`, `SPR_*`) | — | 0 usage |
| `palette_black` (`const u16 *const`) | 4 octets | 2 usages (`ui/ui.c:160` et `:163`) |
| `userTileMaxIndex` (`u16`, variable de SGDK) | 2 octets | 2 usages, par la macro `TILE_USER_MAX_INDEX` (`ui/ui_art.c:77` et `:98`) |

### Rappels et interruptions

- **Aucun.** Pas de `SYS_setVIntCallback`, `SYS_setHIntCallback`, `hintCaller`, `JOY_setEventHandler` ni
  d'attribut d'interruption dans la coquille. Le jeu est une boucle unique (`ui/screen.c:139`) qui finit chaque
  tour par `SYS_doVBlankProcess` (`ui/screen.c:154` et `:195`).
- Conséquence : aucune fonction Rust n'est appelée depuis une interruption. L'état du jeu est modifié par un seul
  fil d'exécution.
- Attention à `DMA_QUEUE` (3 appels : `ui/ui.c:219`, `ui/ui.c:240`, `ui/ui_hemi.c:81`) : SGDK garde le pointeur
  jusqu'au VBlank suivant. La donnée doit être `static` (voir aussi `blink_col`, `ui/ui_map.c:25`).

### Macros et `inline` d'en-tête

Aucune fonction `inline` de SGDK n'est utilisée. Macros :

| Macro | Usages | Équivalent Rust |
|---|---|---|
| `IS_PAL_SYSTEM` (lit le port `0xC00004`) | 8 (`ui/input.c:21`, `ui/ui.c:37`, `audio/music.c:51`, `audio/sfx.c:28`, 4 sous `MP_DEBUG_PERF`) | lecture volatile dans `sgdk-sys` |
| `TILE_ATTR_FULL` | 1 (`ui/ui_internal.h:13`, macro `UI_ATTR`) | `const fn` |
| `RGB3_3_3_TO_VDPCOLOR` | 2 (`ui/ui.c:47` et `:48`) | `const fn` |
| `TILE_USER_MAX_INDEX` | 2 | lecture de `userTileMaxIndex` |
| `min`, `max` | 17 | `core::cmp` |
| Constantes (`PAL0`…`PAL3`, `BUTTON_*`, `JOY_1`, `TILE_USER_INDEX`, `Z80_DRIVER_XGM2`, `SOUND_PCM_CH3_MSK`) | 16 noms | constantes Rust |
| Énumérations (`BG_A`, `BG_B`, `CPU`, `DMA`, `DMA_QUEUE`, `SOUND_PCM_CH2`, `SOUND_PCM_CH3`) | 7 noms, 86 mentions | constantes ou `enum` `#[repr(u32)]` |

### Ressources `rescomp`

| Type | Nombre | Déclaration générée par `rescomp` | Référencées par |
|---|---|---|---|
| `IMAGE` | 267 | `extern const Image art_title;` | `ui/ui_art.c` (table `art_images`, `ui/ui_art.c:12`) |
| `TILESET` | 6 | `extern const TileSet ts_ui_font;` | `ui/ui.c`, `ui/ui_art.c`, `ui/ui_map.c` |
| `PALETTE` | 5 | `extern const Palette pal_ui_text;` | `ui/ui.c`, `ui/ui_art.c`, `ui/ui_map.c` |
| `WAV` (pilote XGM2) | 41 | `extern const u8 sfx_ok[3072];` | `audio/sfx.c`, `audio/voice.c`, `audio/voice_chb_data.h` |
| `XGM2` | 1 | `extern const u8 xgm2_music[71424];` | `audio/music.c:68` |

- 320 ressources dans 5 fichiers `.res`. Les 278 symboles graphiques sont référencés par 3 fichiers de `src/ui/`.
- La taille d'un échantillon n'existe que dans l'en-tête généré (`sizeof(snd_forsure)`, `audio/voice.c:12` et
  `:32`) : Rust doit la recevoir avec la déclaration.

### Autres faits utiles

- `libmd.a` et le jeu sont compilés avec `-flto` : GCC intègre des fonctions SGDK dans le code C. Un appel venu
  de Rust reste un vrai appel. L'effet sur la vitesse est à mesurer.
- État modifiable : 211 variables `static` non constantes (`screens` 138, `ui` 56, `audio` 17). Rust n'a pas de
  `static mut` sans `unsafe` : il faut un type cellule fourni par la frontière.
- `src/ui/ui_text.c` est compilé en `-O3`, `src/screens/` en `-Os` (`tools/sgdk_os.mk`).

## 2. Options d'architecture et décision

### Liaisons : à la main ou par bindgen

| Option | Coût | Risques | Effet sur la part de Rust |
|---|---|---|---|
| **A. À la main**, limitées aux 42 fonctions, 4 structures et 2 variables utilisées | ~150 lignes de Rust, une fois | erreur de signature : couverte par un contrôle automatique contre `/sgdk/inc` | nul (frontière) |
| B. `bindgen` sur `genesis.h` | `libclang` avec cible m68k, des milliers de déclarations, disque presque plein | en-têtes écrits pour GCC (`-fms-extensions`, assembleur), disposition calculée par clang et non par GCC, macros non traduites | nul (généré) |

**Tranché : A.** La surface est petite et stable (SGDK épinglé par digest). À revoir si elle dépasse 150 fonctions.

### Intermédiaires C : systématiques ou seulement au besoin

| Option | Coût | Risques | Effet sur la part de Rust |
|---|---|---|---|
| C. Un intermédiaire C par fonction SGDK | 42 fonctions C permanentes (~150 lignes) | faible : GCC vérifie les signatures | du C écrit à la main qui reste pour toujours |
| **D. Appel direct ; intermédiaire seulement si une mesure l'impose** | 0 ligne de C | ABI des `bool`, des énumérations et des arguments de 16 bits à confirmer à l'exécution | maximal : 0 ligne de C |

**Tranché : D.** Le besoin mesuré d'intermédiaires est nul : aucune fonction SGDK utilisée ne rend de pointeur, et
les 4 macros utiles s'écrivent en Rust. Pour les pointeurs rendus entre Rust et le C du jeu (3 fonctions pendant
la transition), l'adresse est déclarée `u32` côté Rust, ce qui la place dans `d0`. Si l'essai infirme ce point, le
repli est l'intermédiaire à paramètre de sortie de l'ADR 0005.

### Boucle principale, rappels et ordre de traduction

| Option | Coût | Risques | Effet sur la part de Rust |
|---|---|---|---|
| **E. De bas en haut** : `ui`, `input`, `audio`, SRAM d'abord (noms C conservés), puis les écrans, puis `screen.c` et `main` | aucune liaison jetable ; mécanisme déjà prouvé au palier 1 | les 3 fonctions qui rendent un pointeur à du C | les écrans (4 855 lignes) arrivent en second |
| F. De haut en bas : les écrans d'abord, au-dessus du `ui` en C | liaisons jetables vers ~100 fonctions `ui_*` | ne prouve rien sur SGDK avant la fin ; piège `a0`/`d0` dans le sens Rust → C | monte plus vite, mais sur une base non prouvée |
| G. `main` et la boucle en Rust dès le départ | réécrire `screen.c` avant tout | les 17 écrans C appelés par pointeur de fonction depuis Rust | négligeable (258 lignes) |

**Tranché : E.** `main` et la boucle (`ui/screen.c`) restent en C jusqu'au dernier lot. SGDK n'impose aucun
rappel. Les rappels du jeu (`Screen`, crochet d'entrée) sont des `extern "C" fn` pendant la transition, puis du
Rust ordinaire.

### Ressources

| Option | Coût | Risques | Effet sur la part de Rust |
|---|---|---|---|
| **H. `rescomp` inchangé ; déclarations Rust générées depuis les `.h` de `rescomp`** | un script (5 formes de ligne), fichier généré | format des `.h` lié à la version de SGDK (épinglée) | nul (généré) |
| I. Déclarations écrites à la main | 320 lignes, à tenir à jour avec les outils d'images | oubli ou taille fausse d'un échantillon | faux gain : lignes sans logique |
| J. Table de pointeurs en C | un fichier C de plus | aucun | du C en plus |
| K. Compilateur de ressources en Rust | des semaines | refaire `rescomp` | hors sujet (ADR 0005) |

**Tranché : H.** Rust voit `static ts_ui_font: TileSet` et, pour le son, la taille avec le symbole.

### État modifiable et `unsafe`

`sgdk-sys` est le second crate de frontière, avec `mp-ffi`. Il contient les déclarations `extern`, des fonctions
sûres par-dessus (par exemple `&'static` exigé pour `DMA_QUEUE`) et un type cellule pour l'état `static`,
justifié par l'absence d'interruption qui touche l'état du jeu. Les crates des écrans restent
`forbid(unsafe_code)`.

## 3. Plan d'essai « Rust → SGDK »

### Écran choisi : l'aide (`src/screens/scr_help.c`, 177 lignes dont 100 de texte)

| Écran candidat | Lignes | Pourquoi pas |
|---|---|---|
| **Aide** | 177 | retenu |
| Carte (`scr_map.c`) | 127 | dépend de l'état du pays et d'un clignotement en temps réel |
| Scores (`scr_scores.c`) | 204 | dépend de `save/scores.c` (palier 2) et de la SRAM |
| Titre (`scr_title.c`) | 365 | listes, boîte de message, voix, SRAM, curseur animé |

L'aide ne dépend ni du cœur ni de la sauvegarde, et son image est **statique** une fois dessinée. Elle exerce :

- le texte : `ui_text_wrap` sur 19 lignes de 36 colonnes, accents, alignement à droite (`ui/ui_text.c`) ;
- les tuiles et la palette : chaque ligne part par `VDP_setTileMapDataRow` avec l'attribut de palette du style ;
- la manette : `input_repeat` et `input_pressed`, donc `JOY_readJoypad`, `getTick`, `IS_PAL_SYSTEM`
  (`ui/input.c`) ;
- les ressources : police, cadre et palettes chargés par `ui_init`. Ce chargement reste en C à l'étape B ;
  l'étape A le fait depuis Rust.

### Étapes

1. **Outillage** (`toolchain`).
   - Gel d'image : option de compilation qui remplace `SYS_doVBlankProcess` par un compteur de **tours de
     boucle** ; au tour N, le jeu ne fait plus qu'attendre le VBlank. Proposition sans toucher à la référence :
     un fichier C ajouté à l'arbre extrait (`out/ref`) et `-DSYS_doVBlankProcess=mp_vblank_freeze`.
   - Capture figée : 3 captures prises après le tour N, exigées identiques entre elles.
   - Atteindre l'aide : démo 18 (électorats) puis touche C (`screens/scr_elec.c:166`), script `w10 C w10 R R`
     pour la page 3 (« LES INDICATEURS », la plus longue).
2. **Étape A — banc d'appels** (`frontiere`), jetable, dans `essai/sgdk/`. Une ROM minimale, la même fonction
   `bench_draw` écrite en C et en Rust, avec les vraies ressources de la référence :
   - `TILESET` et `PALETTE` : `VDP_loadTileSet(&ts_ui_font…)`, `PAL_setPalette(pal_ui_text.data…)` ;
   - `IMAGE` : `art_title` par `VDP_setTileMapEx` (10 arguments, `bool` rendu, 3 structures suivies) ;
   - tuiles : `VDP_fillTileMapRect`, `VDP_setTileMapXY`, `VDP_setTileMapDataRow` en `DMA_QUEUE` depuis un
     tampon `static` ;
   - `PAL_fade` puis `PAL_isDoingFade` jusqu'à la fin ; `palette_black` ; `userTileMaxIndex` ;
   - `JOY_readJoypad`, `getTick`, `IS_PAL_SYSTEM` ; `SRAM_writeByte` puis `SRAM_readByte` ; `XGM2_playPCMEx` ;
   - pointeur rendu dans les deux sens, déclaré `u32` côté Rust ; rappel `extern "C" fn` appelé par le C ;
   - contrôle automatique des signatures et de la disposition des 4 structures contre `/sgdk/inc`.
3. **Étape B — tranche verticale dans la vraie ROM** (`traducteur-ecrans`, puis `differentiel` et `relecteur`).
   `ui/input.c`, `ui/ui_text.c` et `screens/scr_help.c` (562 lignes de code) en Rust, noms C conservés, à la place
   des trois fichiers C. Le reste de `ui` reste en C. Tous les écrans du jeu passent alors par le texte et la
   manette en Rust. Le script de manette (`MP_DEBUG_SCRIPT`) est traduit avec `input`.
4. **Mesures** (`toolchain`) : vitesse, taille, scanner ; résultats dans `docs/research/mesures.md`.
5. **Verdict** (`architecte-rust`) : tableau des résultats dans un fichier `docs/research/essai-sgdk.md`,
   ADR 0006 accepté ou révisé. Le code de l'étape B est promu de `essai/sgdk/` vers `crates/` s'il réussit.

Limite : 3 cycles de la boucle d'échec par étape, puis l'utilisateur.

### Critères de réussite

| Point | Critère mesurable |
|---|---|
| Image figée | gel au tour de boucle N = 400 (8 s en PAL), capture 12 s après le lancement |
| Rendu, étape A | 3 captures C et 3 captures Rust : les 6 identiques (`compare -metric AE` = 0) |
| Rendu, étape B | aide page 3 et page 8 : 3 captures C et 3 hybrides, les 6 identiques |
| Non-régression | démos 1, 3, 5 et 8 figées : identiques ; un écart limité à un élément animé n'est admis que si le nombre d'images perdues diffère, et il est consigné |
| Manette | le script atteint la bonne page (prouvé par l'image) ; lecture réelle de la manette : essai manuel par l'utilisateur dans BlastEm |
| Liens | `scripts/scan68k.sh` : aucun `BRA.L` ; aucune `R_68K_PC16` ; aucun symbole de `compiler_builtins` |
| C ajouté | 0 ligne de C écrite à la main dans la ROM hybride, hors fichier de gel |
| `unsafe` | seulement dans `sgdk-sys` et `mp-ffi`, un `// SAFETY:` par bloc |
| Vitesse, étape A | 100 appels de `bench_draw`, durée lue par `getSubTick` : Rust ≤ 125 % du C |
| Vitesse, étape B | ROM `MP_DEBUG_PERF`, aide page 3 : maximum « M » de `update` + `draw` ≤ 125 % du C ; images perdues « L » égales ; entrée « E » ≤ C + 1 image |
| Taille | `.text` des 3 modules Rust ≤ 130 % des 13 270 octets du C (`ui_text.o` 8 233, `scr_help.o` 4 585, `input.o` 452) ; écart d'`_etext` consigné |
| RAM | `.data` + `.bss` de la ROM hybride ≤ ceux de la ROM C + 64 octets |
| Contrôles | `make check` vert ; modifier un type dans `sgdk-sys` fait échouer le contrôle des signatures |

Les valeurs de vitesse sont lues dans l'émulateur (temps émulé, donc reproductible), sur la capture figée.
Entre 125 % et 200 %, l'essai réussit avec réserve : un lot d'optimisation (`opt-level = 3` pour le crate)
précède le palier 3.

### Ce qui ferait échouer l'essai, et le repli

| Échec | Repli |
|---|---|
| Une catégorie d'appel donne un résultat faux (`bool`, énumération, 10 arguments) | intermédiaire C pour cette seule catégorie (ADR 0005, cas 3), puis l'essai reprend |
| L'adresse déclarée `u32` ne passe pas | intermédiaire C à paramètre de sortie pour les 3 fonctions concernées |
| Les ressources ne se lisent pas depuis Rust (édition de liens, section) | table d'adresses générée en C, lue par Rust |
| Vitesse du texte > 200 % du C malgré l'optimisation | `put_row` et `wrap_line` restent en C, classés « pas encore traduit » |
| Code faux ou plantage sans contournement (bogue du backend m68k de LLVM) | voir ci-dessous |

Repli général, du moins au plus coûteux pour la part de Rust :

1. Écrans en Rust au-dessus de `ui`, `audio` et SRAM gardés en C : la part de Rust plafonne à environ 74 %
   (3 051 lignes de C restent sur 11 630).
2. Palier 3 abandonné : Rust s'arrête au palier 2, environ 33 % (3 837 lignes sur 11 630).

## 4. Indicateur

`cargo xtask ratio` (option `--value` pour le seul pourcentage),
après `make ref` :

- **numérateur** : lignes de code Rust de `crates/`, hors fichiers générés, tests et bancs de test
  (`mp-diff`, `mp-bench68k`) ;
- **dénominateur** : ce numérateur plus les lignes de C de la référence non traduites (`.c` et `.h` de `src/`),
  hors fichiers générés (marqueur en tête de fichier, 1 586 lignes) et hors `src/boot/` ;
- une ligne de code est une ligne non vide qui n'est pas qu'un commentaire ;
- un module est traduit s'il figure dans `TRANSLATED` (Makefile) ou dans `TRANSLATED_FILES` (chemins, à créer
  pour les paliers 2 et 3) ; son en-tête de même nom part avec lui ;
- la colonne « avancement » (C traduit / C total) ne dépend pas de la longueur du Rust.

Valeur au 2026-11-22 (seul `rng` traduit) : **0,5 %**.

| Palier | C total | C traduit | C restant | Rust | Avancement | Part de Rust |
|---|---|---|---|---|---|---|
| 1 cœur (`sim`) | 2 662 | 32 | 2 630 | 30 | 1,2 % | 1,1 % |
| 2 logique et données | 1 175 | 0 | 1 175 | 0 | 0,0 % | 0,0 % |
| 3 écrans, interface, son | 7 793 | 0 | 7 793 | 0 | 0,0 % | 0,0 % |
| frontière (`mp-ffi`) | — | — | — | 27 | — | — |
| Total | 11 630 | 32 | 11 598 | 57 | 0,3 % | 0,5 % |

Le palier 3 pèse 67 % du C écrit à la main : `screens` 4 855 lignes, `ui` 2 440, `audio` 444, `main` 54.
`src/save/sram*.c` (167 lignes) est compté au palier 2 comme le veut l'ADR 0005, mais appelle SGDK : il ne peut
être traduit qu'après l'essai.
