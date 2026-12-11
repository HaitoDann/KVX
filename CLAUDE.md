# CLAUDE.md — KVX (Kernel VinX)

Guide de travail pour tout agent/développeur intervenant sur KVX.

## Le projet en une phrase
KVX est un **micronoyau à capabilities** écrit en Rust, destiné à porter VinX OS.
Le noyau ne fait que : ordonnancement, espaces d'adressage, IPC, routage des IRQ.
Tout le reste (pilotes, FS, réseau, affichage) vit en espace utilisateur.

## Règles non négociables
1. **Rien dans le noyau qui peut vivre en espace utilisateur.** En cas de doute :
   expliquer le compromis et demander avant de coder.
2. **Capabilities partout** : pas de root, pas d'autorité ambiante, pas d'espace
   de noms global. Toute ressource = handle explicite, transmissible par IPC,
   droits uniquement réductibles (jamais augmentables).
3. **Frontière noyau/utilisateur hostile** : valider chaque pointeur (plage
   utilisateur, alignement, mapping), chaque taille (débordements), chaque handle
   (existence, type, droits) venant du ring 3.
4. **`unsafe` minimal et isolé** dans des modules dédiés (`arch/`, `mm/raw`, …).
   Chaque bloc `unsafe` porte un commentaire `// SAFETY:` énonçant l'invariant.
   `#![deny(unsafe_op_in_unsafe_fn)]` et `clippy::undocumented_unsafe_blocks` actifs.
5. **< 30 appels système**, asynchrones, IPC par canaux + mémoire partagée (VMO).
6. **Dépendances** : uniquement des crates `no_std` reconnues (x86_64, limine,
   spin, bitflags, …), chacune justifiée dans `README.md` (section Dépendances).
7. **Une phase de la feuille de route à la fois**, validée par l'utilisateur
   avant de passer à la suivante.

## Conventions
- Langue : code, identifiants et commentaires de code en **anglais** ;
  documentation (`docs/`, README, journal) en **français**.
- Rust édition 2024, toolchain nightly épinglée dans `rust-toolchain.toml`.
- Code dépendant de l'architecture **uniquement** dans `kernel/src/arch/<arch>/`.
  Le reste du noyau n'utilise que l'interface de `arch` (trait/fonctions).
- `cargo fmt` + `cargo clippy -D warnings` doivent passer.
- Commits atomiques, messages à l'impératif : `boot: add serial logger`.
  Préfixes = sous-système (`build`, `ci`, `boot`, `mm`, `sched`, `ipc`, `cap`, `docs`…).
- Toute décision de conception non triviale → entrée dans `docs/JOURNAL.md`.
- Chaque incrément : démarre sous QEMU **et** possède au moins un test automatisé.

## Commandes
| Commande          | Effet                                                        |
|-------------------|--------------------------------------------------------------|
| `make build`      | Compile le noyau (cible `x86_64-kvx`)                         |
| `make iso`        | ISO hybride BIOS+UEFI dans `build/kvx.iso`                    |
| `make run`        | QEMU, série sur stdio (`FW=uefi` pour OVMF), Ctrl-A X        |
| `make debug`      | QEMU `-s -S` + gdb, série dans `build/serial.log`             |
| `make test`       | Tests noyau sous QEMU (`FW=uefi` possible)                    |
| `make selfcheck`  | Vérifie que les échecs/blocages de tests sont détectés        |
| `make check`      | fmt + clippy + tests unitaires hôte                           |
| `make clean`      | Nettoie                                                      |

Le Makefile reste mince : toute logique non triviale va dans `tools/runner`.
Limine : `tools/limine.lock` (commit + SHA-256), jamais de binaire non vérifié.

## Arborescence (cible)
```
kernel/           crate noyau (no_std, no_main)
  src/arch/x86_64 code spécifique x86_64 (seul endroit à unsafe matériel)
  src/...         code portable
libs/             crates no_std partagées, testables sur l'hôte (ex. kvx-abi)
tools/            outils hôte (runner QEMU, futur compilateur IDL)
targets/          cible personnalisée x86_64-kvx.json
docs/             ARCHITECTURE.md, JOURNAL.md, specs
```

## Tests
- **Tests noyau** : `custom_test_frameworks`, exécutés dans QEMU ; résultat via
  port série + `isa-debug-exit` (iobase 0xf4). Succès = code QEMU 33
  (`(0x10 << 1) | 1`), échec = 35.
- **Tests hôte** : la logique pure (allocateurs, tables de handles, parsing ELF,
  IDL) vit dans des crates sous `libs/` testées avec `cargo test` normal.
