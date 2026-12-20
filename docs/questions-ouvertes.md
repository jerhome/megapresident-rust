# Questions ouvertes

Décisions non bloquantes prises par défaut, à relire par l'utilisateur quand il le souhaite.

## 2026-12-20 — bug LLVM du motif CCR (ADR 0007)

- **Proposer le rétroportage du correctif à `rust-lang/llvm-project` ?** (llvm/llvm-project#168485 et #171703
  vers la branche `rustc/*`). Décision de l'utilisateur en attente ; rien n'est publié d'ici là. Un rétroportage
  accepté abrégerait l'ADR 0007 (retour au rustc seul).
- **`llc` épinglé dans la CI** : par défaut, le job qui fait `make core68k` construit `llc` avec un cache indexé
  par le commit LLVM (premier passage long). Autre choix : une archive des binaires mise à disposition de la CI
  (où ? publication à valider par l'utilisateur).
- **`unsafe` dans le banc 68000** : `crates/mp-bench68k` appelle la référence C ; l'exception de `mp-diff` (CLAUDE.md,
  « Contraintes ») est à étendre à ce crate, jamais lié à la ROM du jeu. Par défaut : exception accordée, à
  inscrire dans CLAUDE.md par la session principale.
- **Où tourne `llc`** : par défaut, binaires recopiés d'OVH vers le conteneur de développement au même chemin
  (`~/other/opt/llvm-m68k/bin`, variable du Makefile) ; s'ils n'y tournent pas, `make core68k` passe par
  `ovh-other`.
