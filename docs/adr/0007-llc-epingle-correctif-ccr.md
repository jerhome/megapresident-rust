# ADR 0007 — Objet 68000 produit par un `llc` de LLVM main épinglé, tant que Rust n'embarque pas le correctif CCR

Statut : accepté (2026-12-20, choix de l'utilisateur : option « llc à jour »). Amende l'ADR 0002 (chaîne d'outils)
et l'ADR 0004 (« terminé » d'un module). Plan d'essai et critères mesurables : `docs/research/plan-essai-llc.md`.

**Amendement du 2026-12-22** (ticket #4) : le `llc` épinglé reçoit un correctif, celui de llvm/llvm-project#233572, pas
encore fusionné par LLVM. Voir « Second bug » ci-dessous.

**Amendement du 2026-12-23** : second correctif, écrit pour ce dépôt, pour les chargements étendus. Voir « Troisième
bug » ci-dessous.

## Contexte

Après la traduction de `effects` et `regions`, `make check` est vert (tests différentiels sur PC : 6,1 millions de
cas pour `effects`), mais `make partie68k` échoue : la ROM hybride diverge dès la première partie (total
`0A424377` contre `0D4CB572` en C, 1 191 tours contre 1 411), puis plante. Le code est juste sur PC et faux sur
68000 : c'est le générateur de code.

**Cause** : bug LLVM #152816, « [M68k] Miscompile: COPY and copyPhysReg() do not respect live CCR register ».
LLVM insère une copie de registre (`MOVE`) entre l'instruction qui pose les drapeaux et le branchement
conditionnel ; sur 68000, `MOVE` réécrit N et Z et remet V et C à zéro. Trois occurrences lues dans le
désassemblage de `mp_core::effects::sim_apply_effect` (`out/libmpcore.a`) :

| Séquence | Effet |
|---|---|
| `subb #24,%d0 ; movel %d1,%d0 ; bhis` | contrôle de bornes de la table de saut jamais pris, saut hors table, plantage |
| `subl #2500,%d1 ; movel %d0,%d1 ; bcss` | chômage mal borné |
| `addl %d0,%d4 ; movew %d2,%d4 ; bmis` | borne basse de l'opinion fausse |

Pistes écartées par mesure : ABI des arguments `u8`/`s8` (les exports lisent bien l'octet de poids faible du mot
de pile) ; `__mulsi3` (absent : multiplications en décalages).

**Correctif amont** : llvm/llvm-project#168485, fusionnée le 2026-08-02 (commit `e7dd336e0f78`), complétée
par la PR #171703. La nightly épinglée (`nightly-2026-11-20`, rustc 1.102) embarque LLVM 23.1.6, branche
`rust-lang/llvm-project` `rustc/23.1-2026-07-22`, antérieure au correctif : il en est absent (vérifié dans
`M68kInstrInfo.cpp`).

Banc 68000 jetable du diagnostic (référence C de `effects` renommée `ref_*` contre Rust, appelés depuis du C,
~15 s) : **rouge** avec la chaîne actuelle.

## Décision

1. **`llc` de LLVM main épinglé par commit.** Commit `a3d24e4a4eb6066c4f3cb0cab31c452994c1c635` (2026-12-20), avec les
   correctifs `tools/llvm/m68k-frame-index.patch` (llvm/llvm-project#233572, non fusionné au 2026-12-22 : registre
   d'indice des tableaux locaux perdu) et `tools/llvm/m68k-extending-load.patch` (chargements étendus), cible M68k
   seule, `Release` avec assertions activées. Construit **hors du dépôt**, installé sur le poste
   (`~/.local/opt/llvm-m68k/bin`, défaut de `LLC`) et sur OVH (`~/other/opt/llvm-m68k/bin`) ; outils fournis : `llc`,
   `llvm-dis`, `llvm-objdump`, `llvm-as`, et un fichier `LLVM_COMMIT`. Le commit attendu (`<sha>+pr233572+extload`)
   est écrit dans un fichier du dépôt, `tools/llvm-commit` (un seul endroit, lu par `make core68k`) ; `make core68k`
   refuse un `llc` dont `LLVM_COMMIT` est absent ou diffère. La recette de construction est `cargo xtask llvm-m68k
   DOSSIER` : elle n'écrit `LLVM_COMMIT` que si `llc` garde un accès indexé dans les deux fonctions de
   `tools/llvm/frame-index.ll` et lit la bonne largeur dans les 27 fonctions de `tools/llvm/extending-load.ll`
   (contrôle seul : `--check LLC`).
2. **On garde la nightly épinglée** (ADR 0002) pour tout le reste : analyse, optimisation du code intermédiaire,
   tests sur PC.
3. **Chaîne de `make core68k`** : rustc produit **un seul module LLVM en bitcode** (LTO complète, `core` compris
   par `-Zbuild-std=core`, gardé par `-C save-temps`), `opt -passes='lto<O2>'` de la nightly (`llvm-tools`)
   rejoue la LTO de rustc, `llc` épinglé en fait l'objet 68000 (`-mtriple=m68k-unknown-none-elf -mcpu=M68000 -O2
   -filetype=obj -function-sections -data-sections`), archivé en `out/libmpcore.a` (`scripts/core68k.sh`, variable
   `LLC`). Le modèle de code `medium` et la relocation statique sont exigés de l'objet : passés à `llc`
   (`-code-model=medium -relocation-model=static`) ou repris du bitcode, que rustc produit avec
   `-C code-model=medium` ; dans les deux cas l'archive ne contient aucune relocation `R_68K_PC16` (mesuré le
   2026-12-20 sans les options explicites : 74 `R_68K_32`, aucune `R_68K_PC16`). La génération de code de rustc
   n'est plus utilisée pour le 68000 ; `LLC=` (vide) la garde pour la contre-épreuve, sans contrôle de
   `LLVM_COMMIT`.
4. **Scanner du motif CCR**, en Rust, dans `make core68k` : toute séquence « instruction qui pose les drapeaux,
   puis copie de registre, puis lecteur des drapeaux » fait échouer la construction (règles précises dans le plan
   d'essai). Le scanner des `BRA.L` (`scripts/scan_long_branches.sh`) est réécrit dans le même outil, qui
   remplace le script (`tools/scan68k`, lancé par `scripts/scan68k.sh`).
5. **Exception d'homogénéité, temporaire** : `scripts/core68k.sh` et `scripts/scan68k.sh` restent en shell. Ce
   sont des enveloppes de commandes (cargo, `opt`, `llc`, `llvm-ar`, objdump dans l'image SGDK), sans logique : la
   logique d'analyse est en Rust (`tools/scan68k`). Les réécrire maintenant retarderait le lot qui débloque le
   palier 1. Elles passent en `cargo xtask core68k` dans le lot du pilote `cargo xtask banc68k`, qui a besoin de la
   même construction pour le banc (ticket #5) ; aucun autre shell n'est ajouté à cette chaîne d'ici là.
6. **Banc différentiel 68000 par module**, exigé dans le « terminé » de chaque module du cœur (section suivante).

## Second bug : indice perdu dans les tableaux locaux (2026-12-22)

Avec `economy`, `parliament` et `senate`, `make partie` est identique sur PC mais `make partie68k` diverge dès la
première partie. **Cause** : pour un accès `tableau[i]` à un tableau sur la pile, la sélection d'instructions M68k
(`SelectARID`) oublie le registre d'indice, et tous les accès touchent la case 0. Le `llc` épinglé, LLVM main et celui
de rustc (23.1.6) sont touchés, y compris en `-O0`. `rng`, `effects`, `regions` et `opinion` n'ont pas ce motif.

**Décision** : appliquer au commit épinglé le correctif de #233572 (un fichier, `tools/llvm/m68k-frame-index.patch`).
`LLVM_COMMIT` et `tools/llvm-commit` portent le suffixe `+pr233572`, si bien que `make core68k` refuse un `llc` sans le
correctif. `tools/llvm/frame-index.ll` est l'exemple minimal qui vérifie le `llc` construit. On retire le correctif
quand le commit épinglé le contient.

- **Écarté : contourner dans le Rust** (`black_box`, tableaux déroulés), pour la raison déjà donnée plus bas : le motif
  peut revenir dans chaque module, y compris dans le banc.
- **Le scanner ne voit pas ce bug** : un accès à la case 0 est une instruction valide. Seul le banc 68000 le détecte.
- Le banc est compilé par le même `llc` : après un changement de `llc`, tous les modules sont rejoués.

## Troisième bug : chargement étendu lu trop large (2026-12-23)

Trouvé par l'essai « Rust → SGDK ». Une valeur lue en 8 ou 16 bits, étendue (signée ou non) puis aussitôt rangée en 16
ou 32 bits devient un seul `move` de la grande largeur, de mémoire à mémoire : l'extension disparaît, et les octets
voisins sont copiés à sa place.

**Cause** (`llvm/lib/Target/M68k/M68kInstrInfo.td`) : les motifs `Mxstoreloadi8_safe`, `Mxstoreloadi16_safe` et
`Mxstoreloadi32_safe` acceptent tout `unindexedload`, donc aussi un chargement étendu. C'est une régression de
llvm/llvm-project#175457 (`a6032d293c43`, 2026-01-31) : les motifs d'avant excluaient les extensions signées et non
signées. Tous les modes d'adressage et `-O0` sont touchés.

**Défaut voisin, même fichier** : `Mxloadi16` et `Mxloadi32` élargissent un chargement `volatile` aligné dont les bits
hauts sont sans importance. C'est faux sur une machine gros-boutiste : la valeur se retrouve dans les octets de poids
fort. Une lecture de registre matériel peut avoir cette forme.

**Décision** : `tools/llvm/m68k-extending-load.patch` réserve ces cinq motifs aux chargements non étendus. LLVM main a
les deux défauts au 2026-12-23, et aucun ticket ni PR n'a été trouvé ; rien n'a été signalé à LLVM. Le suffixe
`+extload` s'ajoute à `tools/llvm-commit`.

**Le cœur n'est pas touché** (mesuré le 2026-12-23, `trad-sim` 3cb9adb, 15 modules) : l'objet de `mp-ffi` est identique
octet pour octet avec et sans le correctif. Celui du banc change à un seul endroit, dans `cases::events::cond_ok` : la
première des trois entrées notées pour le rapport d'écart était fausse, pas les arguments des fonctions comparées.

**Le scanner ne voit pas ce bug** : le `move` large est une instruction valide.

## Banc différentiel 68000 par module (exigence du processus)

Les tests sur PC ne voient pas les erreurs du générateur de code 68000, et la partie de référence dans l'émulateur
les voit trop tard et sans désigner de coupable. Le banc 68000 comble ce trou.

**Ce qu'il prouve** : pour chaque module traduit, et pour chaque fonction exportée de ce module, la version Rust
compilée par la chaîne de la ROM (objet de `llc`, même `out/libmpcore.a`) et la référence C compilée par le GCC
de SGDK, exécutées **sur le 68000 émulé**, donnent le même résultat et le même état, octet par octet, sur les mêmes
entrées : valeurs aux bornes de chaque argument, puis au moins 10 000 cas pseudo-aléatoires par fonction (graine
fixe, même générateur que `mp-diff`). Le premier écart est rapporté : module, fonction, numéro du cas, entrées,
décalages des octets différents avec valeur initiale, référence et Rust.

**Où il vit** :

- crate `crates/mp-bench68k` : programme de test `no_std` en Rust, compilé pour le 68000 par la même chaîne que
  le cœur ; il appelle la référence C renommée `ref_*` (comme `mp-diff`, renommage reçu de son `build.rs`) et
  les exports de `mp-ffi`. Jamais lié à la ROM du jeu. `unsafe` y est permis par exception, comme dans `mp-diff`
  (appels à la référence C), avec un commentaire `// SAFETY:` par bloc ;
- pilote : `cargo xtask banc68k [MODULE…]` (Rust) : construit la ROM du banc dans l'image SGDK épinglée (démarrage
  SGDK, référence C, `libmpcore.a`, programme de test), la lance dans BlastEm sous Xvfb, lit le verdict ;
- verdict lisible par la machine : le programme écrit un bloc de résultat à une adresse fixe de la RAM (mot
  magique, verdict, compteurs, premier écart), relu par le pilote (vidage mémoire ou capture), et l'affiche aussi à
  l'écran (fond vert : égalité, rouge : écart). Pas de lecture de pixel par ImageMagick ;
- cible `make banc68k` : tous les modules de `TRANSLATED` ; durée visée ≤ 30 s par module.

**Précisions de réalisation** (2026-12-21, ticket #2 ; écarts avec le texte ci-dessus) :

- BlastEm est lancé **sans écran** (`-b`) et piloté par son protocole GDB (`-D`) sur l'entrée et la sortie standard :
  ni Xvfb, ni capture, ni affichage vert ou rouge. Le verdict est lu en RAM toutes les 64
  interruptions verticales (`mp_bench_tick`, un arrêt coûtant plus que l'émulation d'une image) ; un processus par
  module, deux à la fois.
- Horloge du 68000 émulé multipliée par 7 (`m68k_divider 1`, configuration écrite par le pilote) : mêmes instructions,
  moins de vidéo et de son à émuler. Le banc compare des résultats, il ne mesure pas de vitesse.
- Générateur des entrées : xorshift 32 bits, et non celui de `mp-diff`, dont les produits de 64 bits seraient lents
  sur 68000.
- Le banc est toujours compilé par le `llc` épinglé, même quand la bibliothèque testée ne l'est pas (`--lib`,
  contre-épreuve) : un banc mal compilé ne prouverait rien.
- La même comparaison tourne aussi sur PC (`cargo test -p mp-bench68k`), pour valider le banc lui-même.

**Quand** : dans le « terminé » d'un module du cœur (avant la relecture finale) et à la fin de chaque lot, avec
`make partie68k`. Il n'entre pas dans `make check` (Xvfb et BlastEm), comme `make partie68k`.

**Contre-épreuves exigées** : `REF_DIR=<copie modifiée de out/ref> make banc68k` échoue ; la `libmpcore.a`
produite par la génération de code de la nightly actuelle rend `effects` **rouge**.

## Options écartées

- **Contourner dans le code Rust** (réécrire les fonctions fautives, `black_box`, autres formes) : le motif dépend
  de l'allocation des registres et peut réapparaître dans chaque module ; rien ne garantit la correction.
- **Intermédiaire C pour les fonctions fautives** : contraire à l'ADR 0005, et la faute n'est pas à la frontière.
- **Option LLVM qui évite le motif** (`-O0`, autre ordonnancement) : aucune n'est connue pour supprimer la copie
  fautive ; `-O0` grossit le code et ne corrige pas `copyPhysReg`.
- **Toolchain Rust maison** (rustc reconstruit avec le correctif rétroporté) : plusieurs heures de construction par
  mise à jour, une toolchain entière à maintenir, pour un seul passage de LLVM.
- **Attendre LLVM 24 dans Rust** : bloque le palier 1 pendant des mois.
- **Garder le C pour les modules touchés** : le bug touche tout code Rust compilé pour le 68000 ; le cap « Rust
  maximal » tomberait.
- **Demander le rétroportage à `rust-lang/llvm-project`** : non décidé, rien n'est publié sans l'accord de
  l'utilisateur (`docs/questions-ouvertes.md`). Il n'empêche pas cette décision et pourrait l'abréger.

## Conséquences

- **Épinglage de LLVM à maintenir** : un second numéro de version de la chaîne d'outils, à côté de la nightly. Le
  changer est volontaire, avec `make check`, `make banc68k` et `make partie68k` relancés. Reconstruire `llc`
  coûte environ 1 h à 1 h 30 sur OVH (4 cœurs).
- **Compatibilité du bitcode** : `llc` de LLVM main lit le bitcode de LLVM 23 (LLVM garantit la lecture du bitcode
  des versions antérieures). Une mise à jour de la nightly qui produirait un bitcode plus récent que le `llc`
  épinglé échoue à la lecture : on met alors à jour l'épinglage de LLVM.
- **Machines** : `make core68k` exige le `llc` épinglé partout où il tourne (poste, OVH, CI). En CI
  (`.github/workflows/core68k.yml`, ticket #3), il est construit par `cargo xtask llvm-m68k` et gardé dans le cache de
  GitHub Actions, indexé par le commit, le correctif et la recette ; aucun binaire n'est publié.
- `compiler_builtins` ne participe pas à la LTO : mesuré le 2026-12-20, l'objet de `llc` ne contient que le code
  atteint depuis les exports (`out/libmpcore.a` : 6 760 octets, un objet). `scripts/strip_builtins.sh` ne sert plus
  qu'au chemin rustc seul (`LLC=`).
- Le générateur de code de LLVM main peut avoir d'autres régressions : le banc 68000 et `make partie68k` les
  détectent ; les assertions de `llc` aussi.

## Critères de sortie (retour au rustc seul)

On revient à la génération de code de rustc, et cet ADR passe à « remplacé », quand **toutes** ces conditions
tiennent :

1. la nightly retenue embarque un LLVM qui contient `e7dd336e0f78`, le complément de #171703, le correctif de #233572
   et un équivalent de `m68k-extending-load.patch` (LLVM 24 ou rétroportage dans la branche `rustc/*` de
   `rust-lang/llvm-project`) ;
2. `make core68k` sans `llc` (génération de code de rustc) passe le scanner du motif CCR et celui des `BRA.L` ;
3. `make banc68k` est vert pour tous les modules traduits et `make partie68k` donne des écrans identiques.

**Détection** : à chaque mise à jour de la nightly, et au moins une fois par mois, `make core68k LLC=` compile
le cœur par rustc seul et applique le scanner du motif CCR ; le résultat va dans `docs/research/mesures.md`. Le
contrôle lit aussi `rustc -vV` (version de LLVM). Le scanner rendant zéro motif ne suffit pas : les critères 2 et 3
sont exigés.
