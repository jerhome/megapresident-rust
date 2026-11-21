# rust-megapresident — instructions projet

Traduction en Rust `no_std` du **cœur** de Mega Président (`../mega-president/src/sim/`), relié à la **coquille**
C/SGDK qui reste inchangée. Vocabulaire : `GLOSSARY.md`. Décisions : `docs/adr/` (elles font autorité).
Étape en cours et suivantes : `docs/roadmap.md`.

Avant de travailler ici, lis `../agents-home/AGENTS.md` (règles communes, identité git) et, avant d'écrire ou de
relire du Rust, `../agents-home/docs/rust/CONVENTIONS.md`. Les écarts à ces conventions sont listés dans
l'ADR 0002 ; ce fichier et les ADR priment.

## État

Cadrage terminé, **aucun code**. Prochaine étape : l'essai (roadmap, étape 1). Commence-le seulement avec le feu
vert explicite de l'utilisateur.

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

| Agent | Rôle | Modèle | Créé |
|---|---|---|---|
| `toolchain` | nightly, build-std, ROM hybride, Makefile, image SGDK, CI, mesures | Sonnet | étape 1 |
| `triage` | échec → consignes par agent, finit par `ORDRE : …` ; lecture seule | Sonnet | étape 1 |
| `frontiere` | crate FFI (seul `unsafe`), table de disposition et vérifications C et Rust | Opus | étape 2 |
| `traducteur` | traduit un module du cœur depuis sa référence C, en Rust sûr | Sonnet | étape 2 |
| `differentiel` | banc de tests C/Rust, partie de référence dans l'émulateur ; rend un `VERDICT` | Sonnet | étape 2 |
| `relecteur` | relit chaque traduction : promotions entières, débordements, négatifs, ordre des tirages | Opus | étape 2 |

- Pendant l'essai, la session principale mène le travail avec `toolchain` et `triage`.
- Traduction d'un module : `traducteur`, puis `differentiel` et `relecteur` en parallèle, puis `triage` si échec.
- Boucle d'échec : celle de `../agents-home/docs/rust/CONVENTIONS.md` (au plus 3 cycles, puis l'utilisateur).
- **3 agents simultanés au maximum** ; un 4e temporaire si le gain de temps le justifie, avec notification mobile
  (PushNotification). Un agent Opus lancé est signalé à l'utilisateur.
- Agents en parallèle qui modifient des fichiers : chacun dans son worktree `../rust-megapresident-wtNN`.
  Agents qui s'enchaînent : dossier principal.

## Vérification

Markdown : `npx --yes markdownlint-cli2@0.18.1` (config `.markdownlint-cli2.jsonc`). Les commandes Rust et ROM
seront ajoutées ici à l'étape 2.
