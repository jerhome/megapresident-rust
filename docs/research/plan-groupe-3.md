# Plan du groupe 3 du palier 1, et ordre des modules restants

Rédigé le 2026-12-22 par `architecte-rust`, sur la branche `groupe3` (partie de `lot4`). Référence : mega-president
`v4.1`, `src/sim/`. Les renvois `fichier:ligne` visent cette référence. Rien n'a été compilé ni passé au banc pour ce
plan : les tailles sont calculées à la main, à confirmer par `layout.py`.

**Résumé.** Groupe 3 : `events` et `laws` en parallèle, puis `cohab` et `actions` en parallèle. Groupe 4 :
`institutions`, `election`, `budget`. Groupe 5 : `sim`. `events` peut être traduit tout de suite. Aucun module n'est
fusionné avant un banc 68000 vert avec le `llc` corrigé.

## 1. Graphe d'appels réel

Relevé par script sur les `.c` (fonctions et tables d'un autre module), relu à la main. Entre parenthèses : ce qui
manque encore en Rust dans `lot4`.

| Module | Appelle | Manque en Rust |
|---|---|---|
| `events` | `effects`, `rng`, `sim_popularity`, table `event_defs` | la table (générée en C) |
| `laws` | `effects`, `sim_law_sovereign` (`laws.c:215`) | `sim_law_sovereign` (une ligne, `cohab.c:9`) |
| `cohab` | `laws`, `sim_in_bloc`, `parl_affinity`, `rng`, `sim_law_adopt` | `laws`, `sim_law_adopt` |
| `actions` | `laws`, `effects`, `parl_affinity`, `rng`, cinq fonctions et une table de `sim` | `laws`, `sim_law_adopt`, `sim_mandate_over`, `sim_change_pm` |
| `institutions` | `cohab_start`, `cohab_end`, `senate`, `effects`, `rng`, quatre fonctions de `sim` | `cohab`, `sim_mandate_over`, `sim_change_pm` |
| `election` | `rng`, `sim_popularity`, `sim_pillar_progress`, `sim_theme_bonus` | ces deux dernières |
| `budget` | `parliament`, `senate`, `effects`, `sim_cohab_camp`, `sim_player_orientation`, `sim_mandate_over`, `sim_quarter` | `cohab`, `sim_player_orientation`, `sim_mandate_over`, `sim_quarter` |
| `sim` | tous, sauf `events` et `actions` | tous les précédents |

- `laws` et `cohab` se citent l'un l'autre, mais pas en boucle : `sim_law_sovereign` ne lit que la table des lois.
- `sim` est au centre : presque tous les modules lui prennent de petites fonctions, et il les appelle en retour.
  Aucun ordre de fichiers n'évite donc les feuilles.
- `sim_end_turn` n'appelle pas `events` : le tirage et le choix sont faits par les écrans et par la partie de référence.

## 2. Décisions

### Ordre retenu

| Groupe | Étape | Modules | Fonctions préalables, écrites dans le même lot |
|---|---|---|---|
| 3 | A, en parallèle | `events` | aucune |
| 3 | A, en parallèle | `laws` | `law_mask_set`, `sim_law_sovereign`, puis `sim_law_adopt`, `sim_mandate_over`, `sim_change_pm` |
| 3 | B, en parallèle | `cohab`, `actions` | aucune (tout vient de `laws`) |
| 4 | en parallèle | `institutions`, `election`, `budget` | un premier lot : `sim_quarter`, `sim_pillar_progress`, `sim_theme_bonus`, `sim_player_orientation` |
| 5 | seul | `sim` | aucune |

`cohab` passe du groupe 4 au groupe 3 : court (73 lignes), il ne dépend que de `laws` et d'une fonction de `sim`, et il
débloque `institutions` et `budget`.

Écartés :

- **garder l'ordre de la feuille de route** (`cohab` au groupe 4) : `institutions` et `budget` attendraient `cohab` dans
  leur propre groupe, sans rien simplifier au groupe 3 ;
- **`sim` en premier** : il appelle presque tout, donc il faudrait une dizaine de liaisons Rust vers C jetables.

### Dépendance non traduite : une feuille Rust, pas un appel au C

On prolonge le procédé de `lot4` : la fonction est traduite dans son module définitif, comparée par `make diff`
(`crates/mp-diff/tests/leaves.rs`), mais pas exportée. Le C la fournit encore au reste de la ROM. Elle est exportée
quand son module est complet.

Écarté, appeler la fonction C depuis Rust : `mp-core` n'a pas d'`unsafe`, il faudrait donc passer des fonctions en
paramètre, puis tout retirer. Coût du choix retenu : quelques centaines d'octets en double dans la ROM, provisoires.

### Données

**Lois : pas générées.** `law_defs` est écrite à la main dans `laws.c:8-175` ; le générateur ne produit que les textes
(`content_laws.c`). Elle disparaît avec `laws.c` : elle est donc traduite en `pub static LAW_DEFS` dans `mp-core`, et
`mp-ffi` en exporte une copie `law_defs`, comme `region_profiles`. `cohab.c` la lit jusqu'à l'étape B, et
`tests/test_sim_v1.c:453` ensuite. Copie : 40 × 27 = 1 080 octets de ROM.

**Événements : générés** (`events_data.c`, `events_ids.h`). Le fichier de données reste compilé en C ; `mp-ffi` le
déclare `extern "C" { static event_defs: EventDefs; }` et passe une référence à `mp-core`, dont les fonctions reçoivent
la table en paramètre.

| Option | Coût | Risque | Indicateur |
|---|---|---|---|
| **Table C lue par `mp-ffi`, passée en paramètre** (retenue) | un bloc `unsafe`, un paramètre sur quatre fonctions | premier symbole C lu par `mp-ffi` : liaison à vérifier | neutre (fichier généré, non compté) |
| Table Rust générée maintenant | un générateur Rust, avancé du palier 2 | deux sources à garder égales | neutre |
| Table Rust recopiée à la main | 51 événements, 153 choix | erreur de copie, copie à jeter au palier 2 | gonflé par des données |

Au palier 2, la table devient une `static` Rust et seul `mp-ffi` change. L'ADR 0003 laisse déjà le contenu généré en C ;
l'ADR 0006 interdit d'appeler le C du jeu, pas de lire une table constante. Pas de nouvel ADR : le choix se défait en
quelques lignes.

### `event_get` et `law_get` rendent un pointeur au C

Leurs appelants sont `scr_event.c:33`, `evt_art.c:93`, `scr_game.c:460`, `:642` et `:729`. L'ADR 0006 impose de rendre
l'adresse comme un entier, pour qu'elle passe par `d0`. **Le type à employer est `usize`, pas `u32`** : c'est le même
sur 68000, mais `make test-hybrid` et `make partie` relient ces fonctions sur un PC 64 bits, où `u32` couperait
l'adresse. Valeur 0 pour un identifiant invalide.

## 3. Modules du groupe 3

### Structures à ajouter à la table de disposition

| Structure C | Chemin Rust | Taille attendue sur 68000 | Avec |
|---|---|---|---|
| `EventCond` | `mp_core::events::EventCond` | 4, alignement 2 | `events` |
| `EventChoice` | `mp_core::events::EventChoice` | 13, alignement 1 | `events` |
| `EventDef` | `mp_core::events::EventDef` | 46, alignement 2 | `events` |
| `LawDef` | `mp_core::laws::LawDef` | 27, alignement 1 | `laws` |
| `RefResult` | `mp_core::actions::RefResult` | 14, alignement 2 (un octet de remplissage) | `actions` |

`cohab` n'en ajoute aucune. Le test `layout_table` de `mp-ffi` échoue tant qu'une structure `#[repr(C)]` manque à la
table : c'est normal entre la traduction et le passage de `frontiere`.

### `events`

Dépendances toutes en Rust. Consigne complète en section 4.

### `laws`

- Remplacer les `LOI_*` privées de `regions.rs` par celles de `laws.rs`.
- `law_delay_turns` (`laws.c:189`) : le test « nul » porte sur le `u16`, avant la coupe en `u8`. 256 rend donc 0, pas 1.
- `law_can_propose` : ordre des refus ID, STATE, ADOPTED, COHAB, CP, FULL.
- `law_process_pending` : une loi inconnue est retirée et écrite dans `out`, sans effet. Le retrait décale la file mais
  **laisse l'ancienne dernière entrée en place** : ne pas l'effacer, l'état est comparé octet par octet.
- Export de `law_process_pending` : n'écrire que les `n` premiers octets de `out`, comme le C (`TurnReport` non
  initialisé, `sim.c:373`).
- `sim_law_adopt` (`sim.c:196`) : loi du gouvernement, valeur d'opinion divisée par deux vers zéro. Suppose
  `n_pending < 8` et un identifiant valide.

### `cohab`

- `cohab_start` : à égalité de sièges, le premier groupe reste choisi (`>` strict).
- `sim_cohab_next_law` : même règle, premier identifiant gardé.
- `cohab_government_quarter` : un seul tirage, et aucun hors cohabitation ou partie finie.

### `actions`

- Référendum, ordre des refus : ID, STATE, USED, ADOPTED, FULL, CP. Remaniement : STATE, COHAB, YEAR, PM, CP.
- `sim_referendum` : `out` peut être nul ; en cas de refus, il n'est pas touché et rien n'est tiré.
- Divisions vers zéro sur des négatifs : confiance (`actions.c:44`).
- Remaniement vers le Rassembleur : +5 borné, puis +2 borné, dans cet ordre.
- Export : écrire `RefResult` champ par champ, sans toucher au remplissage, comme `parl_vote`.

## 4. Consigne pour `traducteur-logique` : `events`

**Oui, `events` peut être traduit tout de suite, seul.** Les trois fonctions Rust dont il a besoin (`sim_popularity`,
`sim_apply_effects`, `Rng::below`) sont dans `lot4`. La fusion attend, elle, le banc 68000.

> ORDRE : `traducteur-logique` [module `events`]. Traduire `events.c` et `events.h` (référence v4.1).
>
> **Fichiers** : créer `crates/mp-core/src/events.rs`, ajouter `pub mod events;` à `lib.rs`. Rien d'autre : ni
> `mp-ffi`, ni bancs, ni `Makefile`, ni table de disposition.
>
> **Données** : ne pas recopier `events_data.c`. Les fonctions reçoivent la table ; `mp-ffi` fournira celle du C.

```rust
pub const EVT_COUNT: u8 = 51; // events_ids.h, generated
pub const EVENT_MAX_CHOICES: usize = 3;
pub const EVENT_MAX_EFFECTS: usize = 6;
pub const EVENT_CAPACITY: u8 = 64;
// EVV_* (0..=13) and EVO_* (0..=3): u8 constants, order of events.h:18-24.

// #[repr(C)], derive Clone, Copy, Debug, Default, PartialEq, Eq; fields in the order of events.h:26-43.
pub struct EventCond { pub var: u8, pub op: u8, pub value: i16 }
pub struct EventChoice { pub n_effects: u8, pub effects: [Effect; EVENT_MAX_EFFECTS] }
pub struct EventDef {
    pub id: u8,
    pub weight: u8,
    pub cond: EventCond,
    pub n_choices: u8,
    pub choices: [EventChoice; EVENT_MAX_CHOICES],
}
pub type EventDefs = [EventDef; EVT_COUNT as usize];

pub fn event_get(defs: &EventDefs, id: u8) -> Option<&EventDef>;
pub fn events_var_value(c: &Country, var: u8) -> i16;
pub fn events_cond_ok(c: &Country, e: &EventDef) -> u8;
pub fn events_done_get(c: &Country, id: u8) -> u8;
pub fn events_done_set(c: &mut Country, id: u8);
pub fn events_eligible(defs: &EventDefs, c: &Country, id: u8) -> u8;
pub fn events_chance_pct(c: &Country) -> u8;
pub fn events_draw(defs: &EventDefs, c: &mut Country) -> i16;
pub fn events_choose(defs: &EventDefs, c: &mut Country, event_id: u8, choice: u8) -> u8;
```

Ajouter aussi `const _: () = assert!(EVT_COUNT <= EVENT_CAPACITY);` (`events.c:5`).

**Pièges de comportement** :

1. **Tirages** (`events.c:73-98`). Tour 0 : rend -1 sans tirer. Sinon un tirage `below(100)`, toujours. Le second,
   `below(total)`, n'a lieu que si `total > 0`. Un tirage de trop ou de moins décale toute la partie.
2. **Comparaisons** : refus si `roll >= chance` ; choix si `pick < weight` ; sinon `pick` perd ce poids. Les non
   éligibles sont sautés dans les deux boucles, dans l'ordre des identifiants.
3. **Marquage** : un événement conditionnel tiré est marqué lui aussi, mais seuls les événements sans condition sont
   exclus par la marque (`events.c:62`).
4. **`last_event` vaut identifiant + 1** (0 : aucun). Comparer en `i32`, sans addition en `u8`.
5. **`events_chance_pct`** : `turns_per_year` nul compte pour 4 (pas de division par zéro ici). Calcul en `i32`, puis
   `u16`, plafond 100. À 12 tours : 33.
6. **Bit « déjà tiré »** : `id < 32` dans `events_done`, sinon `events_done_hi` décalé de `id - 32`. À partir de 64, le
   C est indéfini : employer `wrapping_shr` et `wrapping_shl` pour ne pas paniquer, sans chercher l'égalité.
7. **Valeurs inconnues** : variable inconnue, 0 ; opérateur inconnu, `<=` (`events.c:28` et `:41`).
8. **`events_choose`** : 0 si l'identifiant ou le choix est invalide, sans rien modifier. Passer à `sim_apply_effects`
   la tranche `effects[..n_effects]`. Les 153 choix ont de 2 à 6 effets.
9. **68000** : `sim_popularity` reste `inline(always)`. Si le scanner signale un `BRA.L`, voir la note de `sim.rs` sur
   les appels terminaux. Pas de tableau local : rien n'en demande.

**Tests unitaires** : une petite table fabriquée dans le test, complétée par `EventDef::default()`. Cas : tour 0 (état
de `rng` inchangé), aucun éligible (un seul tirage), chaque opérateur au seuil et à ±1, bits 0, 31, 32 et 50, dernier
événement exclu, choix invalide.

**Vérification** : `cargo fmt`, `cargo clippy -p mp-core --all-targets -- -D warnings`, `cargo test -p mp-core`. Le test
`layout_table` de `mp-ffi` échouera jusqu'au passage de `frontiere`.

### Suite, dans l'ordre

1. `ORDRE : frontiere` [`events`]. Ajouter les trois structures à la table. Écrire `mp-ffi/src/events.rs` : table
   externe, neuf exports sous leurs noms C, `event_get` en `usize`. Sous `cfg(test)`, une table locale remplace le
   symbole externe, que `cargo test -p mp-ffi` ne pourrait pas relier. Ajouter `events` à `TRANSLATED`.
2. `ORDRE : differentiel` [`events`] et `relecteur`, en parallèle : section 5.
3. `ORDRE : toolchain` : vérifier dans `out/libmpcore.a` que `event_defs` est un symbole indéfini atteint par une
   relocation `R_68K_32`, et que le scanner reste propre.

## 5. Cas à prévoir pour les bancs

Communs : bornes de chaque argument, puis un million d'appels sur PC et 10 000 par fonction sur 68000.

**Piège des générateurs actuels.** Laissés tels quels, ils n'atteignent pas l'essentiel de ces modules :

- banc 68000, `game_state` ne règle ni `status`, ni `n_pending`, ni `last_event`, ni `referendum_done`, ni
  `reshuffle_year` : avec un `status` quelconque, presque tout appel rend « partie finie » ;
- `mp-diff`, `realistic` limite `last_event` à 32 alors qu'il va jusqu'à 51 ;
- `n_pending` au-delà de 8 fait lire le C hors du tableau : à borner pour `laws`, `cohab` et `actions`.

Chaque test PC compte donc les résultats obtenus et exige que chaque code de retour ait été vu.

| Module | Domaine | Cas à exiger |
|---|---|---|
| `events` | `id < 64` pour les bits ; `turns_per_year` nul permis pour `events_chance_pct` et `events_draw` | 256 variables × 256 opérateurs, seuil à ±1 avec des `EventDef` fabriqués ; les 256 valeurs de `turns_per_year` ; chacun des 51 événements tiré ; -1 pour ses trois causes ; tous les choix, valides ou non |
| `laws` | `n_pending <= 8` ; pour `sim_law_adopt`, `n_pending < 8` et `id < 40` | table entière ; `LawDef` fabriqués (`delay_q` 255) ; les sept résultats de `law_can_propose` ; file de 0 à 8 lois, délais 0, 1, 2 et lois inconnues ; octets de `out` non écrits |
| `cohab` | `cohab_group < 5`, `n_pending <= 8` | toutes les lois adoptées sauf une ; égalités de sièges ; début et fin répétés ; compteurs à 255 |
| `actions` | `turns_per_year` non nul, `player_group < 5`, `n_pending <= 8` | tous les codes de retour ; référendum gagné et perdu ; `out` nul ; chaque Premier ministre vers chaque autre |

Points propres au banc 68000 :

- **`event_defs` n'entre pas dans `symbols.txt`** : les deux côtés lisent la même table, et `event_get` rend alors la
  même adresse. `mp-diff`, lui, la renomme (`RENAMED`) pour pouvoir la lire, et vérifie `EVT_COUNT` et `sizeof(EventDef)`
  par une fonction ajoutée à `SHIM`.
- **`law_defs[40]` entre dans `symbols.txt`** : les deux tables sont distinctes, donc `law_get` se compare en décalage
  depuis le début de sa table, pas en adresse.
- Le masque des modules a 16 bits ; le cœur complet en compte 15.
- Durée de `events_draw` (deux passages sur 51 événements par cas) : non mesurée ; repère, 14,4 s pour `regions`.
- Le trajet « appelant GCC, fonction Rust qui rend une adresse » n'est vu que par `make partie68k` (`partie.c:295`
  pour `event_get`). `law_get` n'y est pas appelé : ajouter un appel suivi d'une lecture de champ.

## 6. Fin du groupe

`laws`, `events`, `cohab` et `actions` ajoutés à `TRANSLATED`, `make check`, `make banc68k` et `make partie68k` verts
avec le `llc` corrigé, relectures conformes, indicateur relevé avant et après (`cargo xtask ratio`).
