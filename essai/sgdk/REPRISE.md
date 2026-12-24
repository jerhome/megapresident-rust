# Essai « Rust → SGDK » : étape A réussie

Terminée le 2026-12-24 (`socle` 801bbe6, `llc` `a3d24e4a4eb6…+pr233572+extload`, `opt-level = 2`). Plan et critères :
`docs/research/plan-essai-sgdk.md`. Suite : étape B (saisie, texte et écran d'aide en Rust dans la vraie ROM), à
lancer avec l'accord de l'utilisateur.

## Contenu

`sgdk-sys/` : liaisons directes, sans intermédiaire C ; `banc/` : côté Rust ; `rom/src/` : côté C ; `pilote/` : génère
les 320 ressources, fait contrôler 49 déclarations par GCC, construit et compare deux ROM.

## Résultats

| Critère | Résultat |
|---|---|
| Valeurs, mémoire vidéo, couleurs, registres | 27 valeurs sur 27 et 65 536 octets : 0 écart |
| Captures (3 C, 3 Rust, 12 s après le lancement, sur OVH) | les 6 identiques, 0 pixel |
| 100 `bench_draw` (125 % du C au plus) | 118,4 % |
| RAM statique (C + 64 octets au plus) | -4 octets |
| Liens | scan68k propre, 0 `R_68K_PC16`, 0 symbole de `compiler_builtins` |
| Signatures et structures contre `/sgdk/inc` | conformes ; contre-épreuve : 5 fautes sur 5 avec le résultat attendu |

- Code : 2 832 octets de plus que le C (`_etext`), pas de critère à cette étape.
- Hors critère, `VDP_setTileMapXY` seul : 206,8 % du C, car GCC l'intègre (`libmd.a` est en LTO) et pas Rust. À
  l'étape B, écrire les tuiles par ligne (`VDP_setTileMapDataRow`) plutôt qu'une par une.
- Le troisième bug LLVM trouvé par cet essai (lecture `u16` élargie puis rangée, exemple minimal : `ext-load-store.ll`)
  est corrigé dans le `llc` épinglé (`tools/llvm/m68k-extending-load.patch`) : c'était la cause des 4 valeurs fausses.

## Rejouer

Depuis la racine, avec `LLC`, `BLASTEM` et `REF_DIR` (arbre de `make ref`) définis :

    cargo run --release --manifest-path essai/sgdk/Cargo.toml -p pilote -- verifier

Puis la même avec `contre-epreuve`, et `captures` (Xvfb et ImageMagick, donc OVH ; seules les deux ROM sont à y
copier). `--provisoire` avant la commande accepte un autre `llc`. Lancer `generer` avant clippy.

## Pièges

- Un argument `u16` déclaré `u32` ne se voit pas à l'exécution (emplacement de 4 octets) : seul le contrôle le voit.
- `verifier` après `contre-epreuve` était rouge à tort : Cargo reprenait le `sgdk-sys` de la copie fautive. Le pilote
  nettoie maintenant les deux crates avant chaque construction.

## Étape B : découpage proposé (pas encore accepté par l'utilisateur)

1. Un agent prépare le socle : crate avec trois modules vides, déclarations C communes (`sfx`, `ui`, `scr_kit`,
   `strbuf`), ROM hybride et gel d'image dans `pilote`. Il essaie d'abord de lier une deuxième bibliothèque Rust à côté
   de `libmpcore.a` : risque de symboles en double, non vérifié.
2. Trois traducteurs en parallèle, un worktree et un fichier chacun : `ui/input.c`, `ui/ui_text.c`,
   `screens/scr_help.c`. Seul l'agent du socle modifie `lib.rs` et `sgdk-sys`.
3. Vérification et relecture de l'ensemble. Mesures en temps émulé ; une partie des compilations sur OVH.
