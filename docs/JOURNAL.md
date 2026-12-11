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
- **La vérification formelle n'est pas un objectif.** Le modèle objets+handles
  de Zircon rend la preuve plus difficile, car l'état est réparti dans des
  tables par processus et des objets à comptage de références plutôt que dans
  un arbre de capabilities explicite. Revenir vers les CNodes de seL4
  impliquerait :
  - remplacer les tables de handles plates par des CNodes hiérarchiques
    adressées par des chemins de bits ;
  - ajouter un *capability derivation tree* (CDT) pour révoquer
    récursivement les dérivés ;
  - passer la gestion mémoire du noyau aux *Untyped* (l'espace utilisateur
    fournit la mémoire de chaque objet noyau, sans allocateur noyau) ;
  - changer l'ABI de tous les syscalls qui prennent un handle.
  Pour garder cette porte ouverte à moindre coût, la résolution des handles
  sera centralisée en un seul point (`object::lookup(handle, type, rights)`),
  et la révocation sera pensée dès la phase 5.

## 2026-12-11 — Phase 0 : outillage

- **Toolchain nightly épinglée par date** (`nightly-2026-12-01`). `build-std`
  (recompiler `core`/`alloc` pour notre cible) et `custom_test_frameworks`
  n'existent que sur nightly. La date fixe garantit la reproductibilité entre
  la CI et les postes. On la met à jour volontairement, dans un commit dédié.
- **Cible JSON personnalisée** plutôt que `x86_64-unknown-none` :
  - noyau statique non-PIE à `0xffffffff80000000` (`code-model: kernel`) :
    les adresses tiennent en 32 bits signés, ce qui donne un code plus compact ;
  - `disable-redzone` : sinon une interruption écrase les 128 octets
    sous `rsp` que le compilateur s'autorise à utiliser ;
  - soft-float, SSE désactivé : le noyau n'aura pas à sauvegarder l'état FPU à
    chaque interruption (on le fera paresseusement pour l'espace utilisateur) ;
  - `frame-pointer: always`, pour avoir des backtraces simples au panic plus tard.

  Un avertissement « future-incompat » apparaît pendant le build : il vient
  du code AVX2 de `core::simd` compilé sans SSE. Il est dans la bibliothèque
  standard, pas dans KVX, et sans effet pour nous.
- **Segments ELF séparés** (R-X, R, RW) dès maintenant : Limine les mappe avec
  ces droits, on a donc W^X sur le noyau sans effort.
- **Noyau = lib + binaire mince.** Chaque test d'intégration est un noyau
  complet qui réutilise le vrai chemin d'init.
- **Protocole de test texte sur la série** plutôt que le seul code de sortie :
  le runner sait *quel* test échoue ou bloque. Le délai par test court entre
  `START` et `PASS`, le délai global couvre aussi le démarrage. La sous-commande
  `selfcheck` prouve en CI que les échecs et les blocages sont détectés.
- **Limine épinglé par commit + SHA-256 par fichier**, vérifiés à chaque
  utilisation (y compris depuis le cache CI, qui n'est jamais cru sur parole).
  Le commit (SHA-1 git) seul ne suffit pas : SHA-1 est cassé en collision et
  l'objet est servi par un tiers. Les empreintes du lock ont été calculées sur
  le commit `5be26a7` (tag `v11.4.1-binary`), récupéré en HTTPS depuis GitHub
  le 2026-12-11 : c'est de la confiance au premier usage.
- **ISO hybride** : El Torito BIOS + image EFI + `limine bios-install`.
  Un même artefact est testé en BIOS et en UEFI (OVMF) dans la CI.
- **Port série : pilote dans le noyau, temporaire.** Il ne sert qu'au
  débogage. Le chemin de panic peut forcer le verrou de l'UART (sûr tant
  qu'on est mono-cœur, à revoir avec le SMP).
- **Actions GitHub épinglées par SHA de commit**, jeton en lecture seule.
