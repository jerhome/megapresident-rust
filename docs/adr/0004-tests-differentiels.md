# ADR 0004 — Tests différentiels contre la référence C

Statut : accepté (2026-11-21) ; amendé par l'ADR 0007 (2026-12-20) : banc différentiel 68000 par module.

## Contexte

Le cœur C a des tests (`tests/test_sim*.c`, `test_events.c`…) et un générateur pseudo-aléatoire reproductible :
même graine, même partie, sur console comme sur PC. La traduction doit être exacte, y compris dans les arrondis
des calculs entiers et l'ordre des tirages aléatoires, sinon les parties divergent.

## Décision

- **Référence C figée au tag `v4.1`** de mega-president. Les évolutions ultérieures du jeu C sont traduites
  ensuite, volontairement, en changeant le tag de référence.
- Chaque module traduit est validé par des **tests différentiels** : la référence C (compilée pour le PC via le
  crate `cc`) et la version Rust reçoivent les mêmes entrées, et leurs états doivent être identiques champ par
  champ. Entrées : valeurs aux bornes, puis parties complètes pilotées par graine et suite d'actions.
- Les tests C existants de mega-president sont rejoués contre la ROM ou la bibliothèque hybride : ils doivent
  continuer à passer.
- Une partie de référence est aussi rejouée **dans l'émulateur** (BlastEm sans affichage) avec la ROM hybride,
  pour détecter les erreurs du générateur de code 68000 que les tests sur PC ne voient pas.
- Chaque module a aussi son **banc 68000** : référence C et Rust comparées fonction par fonction **sur le 68000
  émulé**, premier écart désigné (ADR 0007).

## Conséquences

- Le repo dépend d'une copie de mega-president au tag de référence (chemin `../mega-president` ou sous-module :
  à trancher pendant l'essai).
- Un module n'est **traduit** qu'une fois ses tests différentiels au vert sur PC, son **banc 68000** au vert
  (`make banc68k`, ADR 0007) et la partie de référence identique dans l'émulateur.
