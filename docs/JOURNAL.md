# Journal des décisions de conception

Format : date — décision — raison — alternatives écartées.

## 2026-12-11 — Création du projet
- **Micronoyau à capabilities, modèle objets+handles (Zircon) plutôt que CSpace
  seL4.** Raison : plus simple à implémenter et à expliquer, bien adapté aux
  syscalls asynchrones ; garde la propriété essentielle (pas d'autorité
  ambiante, droits réductibles). Écarté : CNodes seL4 (puissant mais complexe,
  utile surtout pour la vérification formelle).
- **Code en anglais, documentation en français.**
- **Logique pure dans des crates `libs/` testables sur l'hôte**, en plus des
  tests sous QEMU : retour rapide et tests exhaustifs (proptest éventuel côté
  hôte uniquement).
