# megapresident-rust — instructions projet

Mega Président en Rust, **au maximum** (ADR 0005) : d'abord le **cœur** (`../mega-president/src/sim/`), puis la
logique et les données, puis les écrans, au-dessus de SGDK. Le C restant : SGDK, démarrage, intermédiaires d'ABI.
Vocabulaire : `GLOSSARY.md`. Décisions : `docs/adr/` (elles font autorité).
Étape en cours et suivantes : `docs/roadmap.md`.

Avant de travailler ici, lis `../agents-home/AGENTS.md` (règles communes, identité git) et, avant d'écrire ou de
relire du Rust, `../agents-home/docs/rust/CONVENTIONS.md`. Les écarts à ces conventions sont listés dans
l'ADR 0002 ; ce fichier et les ADR priment.

## Autonomie (accord de l'utilisateur, 2026-11-22)

Enchaîner sans demander : modules, lots, fusions et **push** quand `make check` est vert et la relecture conforme
(`make partie68k` à la fin de chaque lot). Question bloquante ou qui accélérerait : notification mobile. Autres
questions et décisions par défaut : `docs/questions-ouvertes.md`, puis continuer. Tag et release : feu vert de
l'utilisateur. La manette n'est pas testée à la main : on se fie aux scripts de manette simulée.

## État

Socle terminé (étape 2), palier 1 en cours (étape 3), essai « Rust → SGDK » en parallèle (ADR 0006).

## Contraintes non négociables

- **Exactitude** : un module Rust donne les mêmes états que sa référence C (tag `v4.1` de mega-president), au tirage
  aléatoire et à l'arrondi près. La preuve est un test différentiel (ADR 0004).
- **Disposition** : les structures partagées ont au bit près la disposition de GCC sur 68000, vérifiée des deux côtés
  pour cette cible (ADR 0003). Les sauvegardes SRAM existantes restent lisibles.
- **Matériel du 68000** : entiers et point fixe uniquement, pas de tas (`core` sans `alloc`), RAM statique ≤ 32 Ko,
  ROM ≤ 2 Mo, données constantes en ROM.
- **`unsafe`** : seulement dans les crates de frontière (`mp-ffi`, `sgdk-sys`) et, par exception, dans les bancs de
  test `mp-diff` et `mp-bench68k` (jamais liés à la ROM du jeu) ; un commentaire `// SAFETY:` par bloc.
- **mega-president** : lecture seule depuis ce repo. Un besoin de changement côté C est décrit à l'utilisateur.
- **Homogénéité** (objectif de l'utilisateur, 2026-11-22) : le maximum en Rust, le minimum de Python et de C, y
  compris pour l'outillage (outils, générateurs, scripts, pilotes de test). Tout nouvel outil s'écrit en Rust
  (`cargo xtask` ou crate dans `tools/`) ; un outil Python, C ou shell existant se réécrit en Rust quand on y touche
  vraiment, ou dans un lot dédié. Exceptions justifiées par écrit : SGDK, démarrage, intermédiaires d'ABI, et un outil Python
  important dont la réécriture coûterait cher ou ferait courir un risque (accord de l'utilisateur) : on le garde.
- Docs et rapports en français ; code, identifiants et commentaires en anglais.

## Environnement

Conteneur sans écran ni son : la ROM se vérifie dans BlastEm sous Xvfb (`../mega-president/tools/shots.sh`).
La ROM se construit avec l'image Docker SGDK (démon `dind`). Disque presque plein : `docker image prune` et
`cargo clean` des essais après usage.

## Agents

Agents dans `.claude/agents/`. Chacun reste dans son périmètre ; un besoin hors périmètre va dans son résumé final.
Les sous-agents ne commitent jamais.

| Agent | Rôle | Modèle de base | Changement ponctuel |
|---|---|---|---|
| `architecte-rust` | cap « Rust maximal » : décisions, plans d'essai, ADR, roadmap, indicateur, refus du C injustifié | Opus | Fable : décisions structurantes, blocages |
| `toolchain` | build 68000, ROM hybride, scanner, Makefile, CI, ressources SGDK depuis Rust, mesures | Sonnet | Haiku : routine |
| `frontiere` | exports Rust → C (`mp-ffi`), liaisons Rust → SGDK (`sgdk-sys`), intermédiaires C, disposition | Opus | Sonnet : ajouts courants |
| `traducteur-logique` | traduit le cœur, puis `save/` et la logique de `game/` | Sonnet | Opus : `budget`, `institutions`, `sim` |
| `traducteur-ecrans` | réécrit écrans, interface et son en Rust sur `sgdk-sys`, rendu identique | Sonnet | Opus : écrans complexes |
| `differentiel` | tests différentiels (PC, émulateur), tests d'écrans ; rend un `VERDICT` | Sonnet | Haiku : relancer le banc |
| `relecteur` | relit chaque traduction (exactitude, `unsafe`, Rust idiomatique) ; lecture seule | Sonnet | Opus : gros lots |
| `triage` | échec → consignes par agent, finit par `ORDRE : …` ; lecture seule | Haiku | Sonnet : ABI, écart différentiel |

- Le changement ponctuel passe par le paramètre `model` au lancement, sans modifier la définition de l'agent.
- **Fable 5.2** (2× le prix d'Opus) : modèle de base d'aucun agent. La session principale l'emploie dès que c'est
  plus prudent (décision structurante, erreur coûteuse, blocage), directement sur un agent si ça vaut le coup.
  Chaque emploi est signalé à l'utilisateur, avec sa raison ; le quota hebdomadaire est surveillé.
- Avant chaque palier et après chaque lot : `architecte-rust` (plan, puis contrôle et indicateur).
- Traduction d'un module : `traducteur-logique` ou `traducteur-ecrans`, puis `differentiel` et `relecteur` en parallèle,
  puis `triage` si échec.
- Boucle d'échec : celle de `../agents-home/docs/rust/CONVENTIONS.md` (au plus 3 cycles, puis l'utilisateur).
- **3 agents simultanés au maximum** ; un 4e temporaire si le gain de temps le justifie, avec notification mobile
  (PushNotification). Un agent Opus lancé est signalé à l'utilisateur.
- Agents en parallèle qui modifient des fichiers : chacun dans son worktree `../megapresident-rust-wtNN`.
  Agents qui s'enchaînent : dossier principal.

## Vérification

Markdown : `npx --yes markdownlint-cli2@0.18.1` (config `.markdownlint-cli2.jsonc`).

Rust et ROM (Makefile racine ; la ROM exige Docker, les captures Xvfb et BlastEm) :

- `make test` : `cargo fmt --check`, `clippy -D warnings`, `cargo test`.
- `make test-hybrid` : tests C de la référence (extraite dans `out/ref`), modules traduits remplacés par Rust.
- `make layout-check` : table de disposition conforme à GCC m68k, fichiers générés à jour (`tools/layout/README.md`).
- `make core68k` (`cargo xtask core68k`) : compilation 68000 (ADR 0002, 0007) → `out/libmpcore.a`. rustc garde le
  module LTO fusionné (`-C save-temps`), `opt` de la nightly (composant `llvm-tools`) rejoue la LTO, le `llc` épinglé
  (variable `LLC`) fait l'objet : seul le code atteint depuis les exports, sans `compiler_builtins`. Puis le scanner
  Rust `tools/scan68k` : `BRA.L`, mots non décodables, drapeaux écrasés par une copie (bug LLVM #152816). `LLC=`
  (vide) : génération de code de rustc seule, `compiler_builtins` retiré, pour la contre-épreuve (le scanner doit y
  échouer).
- `make rom-c` / `make rom` : ROM 100 % C (`out/rom_c.bin`) / hybride (`out/rom.bin`, avec `layout_check.c`).
- `make demos shots` : ROM de démo C et hybrides, captures BlastEm comparées. Les captures tombent en secondes
  réelles : elles ne prouvent pas l'égalité (curseurs animés), seule la comparaison d'état le fait.
- `make diff` : banc différentiel par module (`crates/mp-diff`, dans `make test`) : référence C du module (symboles
  renommés `ref_*`) contre `mp-core`, bornes puis millions d'appels, état comparé champ par champ après chaque appel.
  Ajouter un module : `MODULES` de `build.rs`, liaisons dans `refc.rs`, `tests/<module>.rs`.
- `make partie` : partie de référence PC (`tests/partie/`, 36 parties, 1 411 tours) en 100 % C puis en hybride ;
  traces identiques exigées. Dans `check`.
- `make partie68k` : mêmes parties dans deux ROM (C, hybride), écrans finaux comparés pixel à pixel (~2 min).
- `make vitesse` : durée émulée de chaque tour de la partie de référence, ROM C et hybride (total, moyenne, tour le plus
  lourd, `sim_end_turn` seul). Indépendante de la charge de la machine. Objectif : 125 % du C au plus. À relancer après
  un changement du cœur ou de `llc`.
- `make banc68k` : banc différentiel par module sur le 68000 émulé (ADR 0007, `crates/mp-bench68k`, pilote
  `cargo xtask banc68k [--lib LIB.a] [MODULE…]`) : référence C contre `out/libmpcore.a`, verdict lu en RAM dans BlastEm
  sans écran. Ajouter un module : `symbols.txt`, `src/cases/<module>.rs`, `src/cases/mod.rs`.
- Contre-épreuve : `REF_DIR=<copie modifiée de out/ref> make diff|partie|partie68k|banc68k` doit échouer.
- `make check` : test + test-hybrid + layout-check + core68k + rom + partie. **Terminé = `make check` vert**, et
  `make banc68k` vert pour un module du cœur (ADR 0007).

Ajouter un module traduit : l'ajouter à `TRANSLATED` (Makefile ; un module = `src/sim/<nom>.c`). Une structure
partagée écrite en Rust : `tools/layout/layout.py --add <C> --rust mp_core::<chemin>`, puis `make layout-gen`.
Une hypothèse sur la chaîne d'outils se mesure ; les mesures vont dans `docs/research/mesures.md`.

`llc` épinglé (ADR 0007) : LLVM main `a3d24e4a4eb6` (24.0.0git), cible M68k seule, assertions, fichier `LLVM_COMMIT` à
côté. Hors du dépôt : `~/.local/opt/llvm-m68k/bin` sur le poste (valeur par défaut de `LLC`),
`~/other/opt/llvm-m68k-ext-load/bin` sur OVH (à passer dans `LLC`, voir ci-dessous). Recompilation : `cargo xtask llvm-m68k
DOSSIER` (~1 h à 1 h 30), qui applique `tools/llvm/m68k-frame-index.patch` (llvm/llvm-project#233572) et
`tools/llvm/m68k-extending-load.patch` ; `--check LLC` contrôle un `llc` déjà construit. Commit attendu :
`tools/llvm-commit` (`<sha>+pr233572+extload`) ; `make core68k` refuse un `LLVM_COMMIT` absent ou différent, et échoue
si le défaut de `LLC` est introuvable (`LLC=` vide reste la contre-épreuve).

Sur OVH, depuis n'importe quel poste autorisé (accès et règles : `../agents-home/docs/ovh.md`) : copier les fichiers
suivis (`git ls-files -z | rsync -a --from0 --files-from=- ./ <OVH>:src/<copie>/`, une copie par ticket et par poste),
puis, dans la copie, en tâche détachée :

```bash
. ~/other/env.sh
export DOCKER_HOST=unix:///run/user/$(id -u)/docker.sock SGDK_DOCKER_USER=0:0
export PATH="$HOME/other/opt/mp-tools/bin:$PATH"
nice -n 10 make banc68k LLC=$HOME/other/opt/llvm-m68k-ext-load/bin/llc   # ou core68k, partie68k
```

## Agent skills

### Issue tracker

Les tickets et specs vivent dans les GitHub Issues de jerhome/megapresident-rust (via `gh`), rédigés en français.
See `docs/agents/issue-tracker.md`.

### Triage labels

Les 5 étiquettes par défaut : needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix.
See `docs/agents/triage-labels.md`.

### Domain docs

Single-context : un `GLOSSARY.md` et `docs/adr/` à la racine. See `docs/agents/domain.md`.
