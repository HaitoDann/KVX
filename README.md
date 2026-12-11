# KVX — Kernel VinX

Micronoyau à capabilities en Rust, futur noyau de VinX OS.
Voir [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) pour la conception,
[`docs/JOURNAL.md`](docs/JOURNAL.md) pour l'historique des décisions et
[`CLAUDE.md`](CLAUDE.md) pour les conventions.

**État : phase 0** — le noyau démarre sous QEMU (BIOS et UEFI), écrit sur le
port série et s'arrête. Toute la chaîne de build et de test est en place.

## Prérequis (Debian / Ubuntu)

```bash
sudo apt install qemu-system-x86 xorriso ovmf gdb git build-essential
```

Plus [rustup](https://rustup.rs) : la toolchain nightly épinglée dans
`rust-toolchain.toml` est installée automatiquement au premier `cargo`.

## Commandes

| Commande               | Effet |
|------------------------|-------|
| `make run`             | Construit l'ISO et démarre QEMU (BIOS). Série sur le terminal, Ctrl-A X pour quitter. |
| `make run FW=uefi`     | Idem avec le firmware UEFI (OVMF). |
| `make debug`           | QEMU en pause (`-s -S`) + gdb attaché, point d'arrêt sur `kmain`. Série dans `build/serial.log`. |
| `make test`            | Tests du noyau sous QEMU (`FW=uefi` possible). |
| `make selfcheck`       | Vérifie qu'un test en échec et un test bloqué sont bien signalés. |
| `make check`           | `fmt`, `clippy -D warnings`, tests unitaires hôte. |
| `make limine`          | Télécharge et vérifie Limine (fait automatiquement au besoin). |
| `make clean`           | Nettoie. |

Journaux : QEMU tourne avec `-d int,cpu_reset` ; la trace est dans
`qemu.log` (ou `<test>.qemu.log` à côté de chaque binaire de test).

Variables : `KVX_TEST_TIMEOUT` (délai par test, 10 s par défaut),
`KVX_GLOBAL_TIMEOUT` (délai global, 120 s), `OVMF_CODE`/`OVMF_VARS`
(chemins du firmware UEFI si votre distribution diffère).

## Comment marchent les tests

Chaque binaire de test est un noyau complet. Il affiche un protocole ligne à
ligne sur le port série (`KVX-TEST START <nom>`, `PASS`, `FAIL`, `DONE`), puis
termine QEMU via le périphérique `isa-debug-exit` (code 33 = succès, 35 =
échec). `tools/runner` lit ce flux, applique un délai **par test** (un test
bloqué est nommé) et un délai global, et vérifie le code de sortie.

## Chaîne d'amorçage vérifiée

Limine n'est pas versionné dans le dépôt. `tools/limine.lock` épingle un
**commit** (pas une branche ni un tag) et le SHA-256 de chaque fichier
utilisé. Le runner vérifie ces empreintes après téléchargement **et avant
chaque utilisation**, y compris depuis un cache, et échoue au moindre écart.
L'outil hôte `limine` est recompilé à partir de la source vérifiée.

## Dépendances

Noyau (`no_std`) :

| Crate   | Pourquoi |
|---------|----------|
| `limine` | Structures du protocole de démarrage Limine (requêtes/réponses). Les réécrire n'apporterait rien et risquerait des erreurs de format. |
| `spin`   | `Mutex` à attente active, sans OS ni allocation (seule fonctionnalité activée : `spin_mutex`). Nécessaire tant qu'il n'y a pas d'ordonnanceur. |

Outil hôte (`tools/runner`, std) :

| Crate | Pourquoi |
|-------|----------|
| `sha2` (RustCrypto) | Vérification SHA-256 des binaires Limine. Implémentation de référence et largement auditée ; ne jamais écrire sa propre crypto. |

Prévues plus tard, à justifier au moment de leur ajout : `x86_64` (structures
GDT/IDT/tables de pages, phase 2), `bitflags` (droits des handles, phase 5).

Outils externes : QEMU, xorriso (construction de l'ISO), OVMF (UEFI), gdb,
un compilateur C (outil hôte de Limine).
