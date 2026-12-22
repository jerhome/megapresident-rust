# Questions ouvertes

Décisions non bloquantes prises par défaut, à relire par l'utilisateur quand il le souhaite.

## 2026-12-20 — bug LLVM du motif CCR (ADR 0007)

- **Proposer le rétroportage du correctif à `rust-lang/llvm-project` ?** (llvm/llvm-project#168485 et #171703
  vers la branche `rustc/*`). Décision de l'utilisateur en attente ; rien n'est publié d'ici là. Un rétroportage
  accepté abrégerait l'ADR 0007 (retour au rustc seul).
- **`llc` épinglé dans la CI** : par défaut, le job qui fait `make core68k` construit `llc` avec un cache indexé
  par le commit LLVM (premier passage long). Autre choix : une archive des binaires mise à disposition de la CI
  (où ? publication à valider par l'utilisateur).
- ~~**`unsafe` dans le banc 68000**~~ **Tranché le 2026-12-21** : exception accordée par l'utilisateur à
  `crates/mp-bench68k`, comme à `mp-diff` ; inscrite dans CLAUDE.md, « Contraintes ».
- **Où tourne `llc`** : par défaut, binaires recopiés d'OVH vers le conteneur de développement au même chemin
  (`~/other/opt/llvm-m68k/bin`, variable du Makefile) ; s'ils n'y tournent pas, `make core68k` passe par
  `ovh-other`.

## 2026-12-22 — données des événements pendant le palier 1

- **Garder `events_data.c` en C jusqu'au palier 2 ?** Par défaut, oui : ce fichier est généré, et le Rust lit sa table
  sans la recopier (`docs/research/plan-groupe-3.md`, section 2). Autre choix : écrire dès maintenant le générateur Rust
  prévu au palier 2, ce qui retarderait le groupe 3 sans changer le jeu.
