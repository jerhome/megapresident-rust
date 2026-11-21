# megapresident-rust

Traduction progressive en Rust du cœur de simulation de [Mega Président](https://github.com/jerhome/mega-president),
jeu de gestion présidentielle pour **Megadrive d'origine**.

La ROM reste construite avec SGDK : l'affichage, le son, la manette et la SRAM restent en C. Seul le cœur de
simulation (`src/sim/` de mega-president, environ 3 900 lignes) passe en Rust `no_std`, compilé pour le 68000
et relié à la coquille C. Chaque module traduit doit donner exactement les mêmes résultats que sa version C.

> **État : cadrage.** Aucun code pour l'instant. La première étape est un essai qui dira si la chaîne d'outils
> Rust pour 68000 est viable : voir [docs/roadmap.md](docs/roadmap.md).

## Documents

- [docs/adr/](docs/adr/) : décisions d'architecture (elles font autorité).
- [docs/research/toolchain.md](docs/research/toolchain.md) : état de Rust sur 68000 et Megadrive, avec sources.
- [docs/roadmap.md](docs/roadmap.md) : étapes, de l'essai à la traduction complète du cœur.
- [GLOSSARY.md](GLOSSARY.md) : vocabulaire du projet.

## Licence

MIT, comme mega-president.
