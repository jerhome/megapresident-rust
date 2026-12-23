# Reprise : essai « Rust → SGDK », étape A

Arrêté le 2026-12-23, rien n'est commité. Plan : `docs/research/plan-essai-sgdk.md`.

## Fait

- `sgdk-sys/` : liaisons directes, sans intermédiaire C ; `banc/` : côté Rust ; `rom/src/` : côté C ; `pilote/` :
  génère les 320 ressources, fait contrôler 49 déclarations par GCC, construit et compare deux ROM.
- fmt, clippy (PC et 68000) et 5 tests du pilote : verts (lancer `generer` avant clippy).

## Exécuté, tout en PROVISOIRE (`llc` a3d24e4a4eb6, sans le correctif #233572)

- `verifier` : **ROUGE**. Mémoire vidéo, couleurs, registres et 23 valeurs sur 27 identiques ; 4 valeurs fausses
  (bug LLVM ci-dessous). Avec un contournement temporaire, retiré depuis : 0 écart.
- 100 `bench_draw` : Rust à 117,5 % du C (critère : 125 %). `VDP_setTileMapXY` seul : 206,8 %, car GCC l'intègre.
- RAM statique : -4 octets. scan68k propre, 0 `R_68K_PC16`, 0 symbole de `compiler_builtins`.
- `contre-epreuve` : VERT, 5 fautes sur 5 avec le résultat attendu.

## Découverte : troisième bug LLVM M68k

Une lecture `u16` élargie en `u32` puis aussitôt rangée en mémoire devient un seul `move.l` : valeur fausse. Exemple
minimal : `ext-load-store.ll`. Vu aussi avec le `llc` de rustc, et en signé, 8 vers 16 et 8 vers 32 bits. #233572 ne
semble pas le corriger (correctif lu, pas essayé) ; scan68k ne le voit pas. Recherche approximative dans le bitcode de
`mp-ffi` (3cb9adb) : aucune occurrence ; dans celui du banc de wt12 : 7 candidats, non examinés.

## Reste pour l'étape A

1. Relancer avec le `llc` corrigé ; sans doute encore rouge tant que le troisième bug n'est pas traité.
2. Captures (3 C, 3 Rust) : aucune obtenue (Xvfb absent du Mac ; essai en conteneur interrompu, X `BadWindow`).

Depuis la racine, avec `LLC`, `BLASTEM` et `REF_DIR` (arbre de `make ref`) définis :

    cargo run --release --manifest-path essai/sgdk/Cargo.toml -p pilote -- verifier

Puis la même avec `contre-epreuve`, et `captures`. `--provisoire` avant la commande accepte un autre `llc`.

## Pièges

- Mac : `realpath` manque aux scripts ; en mettre un dans le `PATH`, hors du dépôt, qui ignore `-m`.
- Un argument `u16` déclaré `u32` ne se voit pas à l'exécution (emplacement de 4 octets) : seul le contrôle le voit.
