# Questions ouvertes

Décisions non bloquantes prises par défaut, à relire par l'utilisateur quand il le souhaite.

## 2026-12-20 — bug LLVM du motif CCR (ADR 0007)

- ~~**Proposer le rétroportage du correctif à `rust-lang/llvm-project` ?**~~ **Tranché le 2026-12-24** (ticket #7) :
  aucune demande chez Rust. L'utilisateur a demandé en commentaire de llvm/llvm-project#168485 si le correctif ira dans
  la branche 23.x de LLVM ([commentaire](https://github.com/llvm/llvm-project/pull/168485#issuecomment-8029963115)).
  Le contournement de l'ADR 0007 reste en place.
- ~~**`llc` épinglé dans la CI**~~ **Tranché le 2026-12-23** : construit dans la CI et gardé dans le cache de GitHub
  Actions (accord de l'utilisateur) ; aucune archive de binaires publiée.
- ~~**`unsafe` dans le banc 68000**~~ **Tranché le 2026-12-21** : exception accordée par l'utilisateur à
  `crates/mp-bench68k`, comme à `mp-diff` ; inscrite dans CLAUDE.md, « Contraintes ».
- **Où tourne `llc`** : par défaut, binaires recopiés d'OVH vers le conteneur de développement au même chemin
  (`~/other/opt/llvm-m68k/bin`, variable du Makefile) ; s'ils n'y tournent pas, `make core68k` passe par
  `ovh-other`.

## 2026-12-22 — données des événements pendant le palier 1

- **Garder `events_data.c` en C jusqu'au palier 2 ?** Par défaut, oui : ce fichier est généré, et le Rust lit sa table
  sans la recopier (`docs/research/plan-groupe-3.md`, section 2). Autre choix : écrire dès maintenant le générateur Rust
  prévu au palier 2, ce qui retarderait le groupe 3 sans changer le jeu.
