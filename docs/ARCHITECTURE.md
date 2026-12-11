# Architecture de KVX

> Document vivant. Les sections marquées *(prévu)* décrivent l'intention, pas
> l'existant.

## 1. Principes
KVX est un micronoyau inspiré de **seL4** (capabilities, noyau minimal) et de
**Zircon** (objets noyau + handles, syscalls asynchrones, VMO).

Le noyau fournit exactement quatre services :
1. **Ordonnancement** des threads.
2. **Espaces d'adressage** (mapping de VMO dans des processus).
3. **IPC** (canaux de messages, ports d'événements).
4. **Routage des interruptions** vers des serveurs utilisateur (objets IRQ).

Tout le reste est un serveur utilisateur isolé et redémarrable.

### Pourquoi un micronoyau ?
Un bug de pilote dans un noyau monolithique compromet toute la machine. Ici, un
pilote est un processus : il plante, le gestionnaire de services le relance, et
il ne détient que les capabilities qu'on lui a données (son IRQ, sa fenêtre MMIO).
Le prix : davantage de changements de contexte. On le paie consciemment et on
l'amortit par la mémoire partagée et le batching.

## 2. Modèle de sécurité : capabilities
- Un **handle** est un entier local à un processus, index dans sa **table de
  handles**. Il désigne un **objet noyau** + un ensemble de **droits**.
- Aucune autorité ambiante : un processus ne peut agir que sur ce qu'il détient.
  Pas d'UID, pas de root, pas de chemin global.
- **Dérivation** : `handle_duplicate(h, rights)` exige `rights ⊆ droits(h)`.
  Les droits ne peuvent que décroître (propriété testée en phase 5).
- **Transfert** : les handles voyagent dans les messages de canal ; ils sont
  *déplacés* (retirés de l'émetteur) sauf duplication explicite.
- Droits envisagés : `READ, WRITE, EXECUTE, MAP, DUPLICATE, TRANSFER, SIGNAL,
  WAIT, MANAGE`.

## 3. Objets noyau *(prévu, phase 5)*
| Objet    | Rôle                                                              |
|----------|-------------------------------------------------------------------|
| Process  | Espace d'adressage + table de handles                             |
| Thread   | Contexte d'exécution ordonnancé                                   |
| VMO      | Virtual Memory Object : ensemble de pages, mappable, partageable  |
| VMAR     | (éventuel) région d'adresse pour déléguer une partie d'un espace  |
| Channel  | Paire d'extrémités bidirectionnelles : messages + handles         |
| Port     | File d'événements asynchrones (complétions, signaux, IRQ)          |
| IRQ      | Interruption matérielle déléguée à un pilote                      |
| Resource | Autorité racine sur MMIO/ports I/O, découpable (donnée à init)    |

## 4. Appels système *(prévu, budget < 30)*
Esquisse : `handle_close`, `handle_duplicate`, `handle_replace`,
`object_wait_async`, `object_signal`, `port_create`, `port_wait`,
`channel_create`, `channel_write`, `channel_read`, `vmo_create`, `vmo_read`,
`vmo_write`, `vmar_map`, `vmar_unmap`, `vmar_protect`, `process_create`,
`process_start`, `thread_create`, `thread_start`, `thread_exit`,
`task_kill`, `irq_create`, `irq_ack`, `clock_get`, `timer_set`, `debug_write`
(retiré en production). ≈ 27.

Asynchronisme : les opérations bloquantes ne bloquent pas le thread ; elles
enregistrent une attente sur un **Port**, et le thread récupère les
complétions avec `port_wait` (seul point de blocage).

## 5. Couches du noyau
```
+-------------------------------------------------------+
| syscall/   validation des entrées utilisateur (hostile)|
| object/    objets noyau, table de handles, droits      |
| ipc/ sched/ mm/   logique portable                     |
+-------------------------------------------------------+
| arch/  trait Arch : CPU, MMU, interruptions, timer     |
|   x86_64/  GDT, IDT, APIC, paging, syscall/sysret      |
|   aarch64/ (plus tard)                                 |
+-------------------------------------------------------+
```
Règle : seul `arch/` touche au matériel ; c'est là que se concentre l'`unsafe`.

## 6. Démarrage
Limine (protocole Limine, mode 64 bits, higher-half) charge le noyau ELF,
fournit carte mémoire, framebuffer, HHDM (mapping direct de la mémoire physique),
RSDP et modules (initrd). Le noyau initialise arch → mémoire → objets → lance
`init` (premier processus) en lui donnant les capabilities racines.

## 7. Espace utilisateur *(prévu)*
- `init` : gestionnaire de services, distribue les capabilities.
- Serveur de nommage : annuaire **de capabilities** (pas de chaînes globales :
  chaque client reçoit une vue restreinte).
- Pilotes (clavier, virtio-blk, …), VFS, console, affichage.
- Interfaces décrites dans un **IDL** (format proposé en phase 5/6).

## 8. Portabilité
Cible initiale : x86_64 sous QEMU. aarch64 viendra par un second
`arch/aarch64` implémentant la même interface ; aucun `cfg(target_arch)` hors
de `arch/`.
