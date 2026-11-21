# megapresident-rust — instructions projet

Traduction en Rust `no_std` du **cœur** de Mega Président (`../mega-president/src/sim/`), relié à la **coquille**
C/SGDK qui reste inchangée. Vocabulaire : `GLOSSARY.md`. Décisions : `docs/adr/` (elles font autorité).
Étape en cours et suivantes : `docs/roadmap.md`.

Avant de travailler ici, lis `../agents-home/AGENTS.md` (règles communes, identité git) et, avant d'écrire ou de
relire du Rust, `../agents-home/docs/rust/CONVENTIONS.md`. Les écarts à ces conventions sont listés dans
l'ADR 0002 ; ce fichier et les ADR priment.

## État

Essai terminé et concluant (`docs/research/essai.md`), code jetable dans `essai/`. Prochaine étape : le socle
(roadmap, étape 2), seulement avec le feu vert explicite de l'utilisateur.

## Contraintes non négociables

- **Exactitude** : un module Rust donne les mêmes états que sa référence C (tag `v4.1` de mega-president), au tirage
  aléatoire et à l'arrondi près. La preuve est un test différentiel (ADR 0004).
- **Disposition** : les structures partagées ont au bit près la disposition de GCC sur 68000, vérifiée des deux côtés
  pour cette cible (ADR 0003). Les sauvegardes SRAM existantes restent lisibles.
- **Matériel du 68000** : entiers et point fixe uniquement, pas de tas (`core` sans `alloc`), RAM statique ≤ 32 Ko,
  ROM ≤ 2 Mo, données constantes en ROM.
- **`unsafe`** : seulement dans le crate de frontière, un commentaire `// SAFETY:` par bloc.
- **mega-president** : lecture seule depuis ce repo. Un besoin de changement côté C est décrit à l'utilisateur.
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
| `toolchain` | build 68000, retrait de `compiler_builtins`, scanner, ROM hybride, Makefile, CI, mesures | Sonnet | Haiku : reconstructions et mesures de routine |
| `frontiere` | crate FFI (seul `unsafe`), table de disposition, vérifications C et Rust | Opus | Sonnet : ajout de champs après l'étape 2 |
| `traducteur` | traduit un module du cœur depuis sa référence C, en Rust sûr | Sonnet | Opus : `budget`, `institutions`, `sim` |
| `differentiel` | tests différentiels PC et émulateur ; rend un `VERDICT` | Sonnet | Haiku : relancer le banc et résumer |
| `relecteur` | relit chaque traduction ; rend `RELECTURE : CONFORME` ou `BLOQUÉE` ; lecture seule | Sonnet | Opus : étape 3, groupes 3 à 5 |
| `triage` | échec → consignes par agent, finit par `ORDRE : …` ; lecture seule | Haiku | Sonnet : échec d'ABI ou écart différentiel |

- Le changement ponctuel passe par le paramètre `model` au lancement, sans modifier la définition de l'agent.
- **Fable 5.2** (2× le prix d'Opus) : modèle de base d'aucun agent. La session principale l'emploie ponctuellement,
  à son jugement, quand le gain le justifie : typiquement un diagnostic resté bloqué en Opus (écart différentiel
  inexpliqué, bug du générateur de code 68000). Chaque emploi est signalé à l'utilisateur, avec sa raison.
- Traduction d'un module : `traducteur`, puis `differentiel` et `relecteur` en parallèle, puis `triage` si échec.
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
- `make core68k` : compilation 68000, retrait du code inutilisé et de `compiler_builtins`, scanner de `BRA.L`.
- `make rom-c` / `make rom` : ROM 100 % C (`out/rom_c.bin`) / hybride (`out/rom.bin`, avec `layout_check.c`).
- `make demos shots` : ROM de démo C et hybrides, captures BlastEm comparées. Les captures tombent en secondes
  réelles : elles ne prouvent pas l'égalité (curseurs animés), seule la comparaison d'état le fait.
- `make check` : test + test-hybrid + layout-check + core68k + rom. **Terminé = `make check` vert.**

Ajouter un module traduit : l'ajouter à `TRANSLATED` (Makefile ; un module = `src/sim/<nom>.c`). Une structure
partagée écrite en Rust : `tools/layout/layout.py --add <C> --rust mp_core::<chemin>`, puis `make layout-gen`.
Une hypothèse sur la chaîne d'outils se mesure ; les mesures vont dans `docs/research/mesures.md`.
