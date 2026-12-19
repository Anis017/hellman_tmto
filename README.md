# hellman_tmto

Générateur de tables **Time-Memory Trade-Off (TMTO) de Hellman** écrit en Rust.
Il construit des tables de chaînes pour inverser **SHA-256** sur un espace de clés de **38 bits**
(`2^38` valeurs, soit `0 ..= 274 877 906 943`).

Le binaire produit s'appelle `htmto`.

> ⚠️ Ce projet ne fait que la **génération** des tables (phase de précalcul).
> Il n'inclut pas de phase de recherche/inversion d'un haché.

## Principe

Une table de Hellman est composée de `m` chaînes de `t` colonnes. Pour chaque chaîne :

```
x0  --f-->  h0  --R_n-->  x1  --f-->  h1  --R_n-->  x2  ...  x_t
```

- `f(x)` : SHA-256 de `x` encodé sur 8 octets little-endian ;
- `R_n(h)` : fonction de réduction qui ramène un haché de 256 bits dans l'espace de 38 bits.

Seuls le **point de départ** `x0` et le **point d'arrivée** `x_t` de chaque chaîne sont stockés ;
c'est ce qui permet de échanger de la mémoire contre du temps de calcul.

### Fonction de réduction

`R_n` est définie par :

1. lecture du haché de 32 octets comme un entier de 256 bits en little-endian ;
2. **rotation à droite de `n` bits** (`n` dans `1..=255`) ;
3. conservation des **38 bits de poids fort**.

Chaque table utilise une valeur de `n` différente (tirée aléatoirement, sans doublon), d'où la limite
de **255 tables** au maximum.

### Points de départ

Pour chaque table, une base aléatoire de 38 bits est tirée (via `RandomState` de la bibliothèque
standard, graine fournie par l'OS). Les points de départ des chaînes sont **consécutifs** à partir de
cette base : `base, base+1, base+2, ...` (modulo `2^38`).

## Prérequis

- Rust **1.85 ou plus récent** (le projet utilise l'édition 2024)
- `cargo`

Dépendances : [`clap`](https://crates.io/crates/clap) (CLI) et [`sha2`](https://crates.io/crates/sha2) (SHA-256).

## Compilation

```bash
cargo build --release
```

Le binaire se trouve alors dans `target/release/htmto`.

## Utilisation

```
htmto [OPTIONS] <NCHAINS> <NCOLUMNS> [PATH]
```

| Argument / option | Description | Défaut |
|---|---|---|
| `<NCHAINS>` | Nombre de chaînes par table | requis |
| `<NCOLUMNS>` | Nombre de colonnes (sans compter les extrémités) | requis |
| `[PATH]` | Dossier où écrire les tables | `./tables` |
| `-n, --ntables <N>` | Nombre de tables à générer (1 à 255) | `1` |
| `-h, --help` | Affiche l'aide | |
| `-V, --version` | Affiche la version | |

> `PATH` est un argument positionnel placé **après** `NCHAINS` et `NCOLUMNS`.

### Exemples

Une table de 16 384 chaînes de 4 096 colonnes, dans `./tables` :

```bash
cargo run --release -- 16384 4096
```

Quatre tables, écrites dans un dossier personnalisé :

```bash
./target/release/htmto -n 4 16384 4096 ./mes_tables
```

> 💡 Repère classique pour Hellman : `m · t² ≈ N` avec `N = 2^38`. Par exemple
> `m = 2^14` et `t = 2^12`, avec de l'ordre de `t` tables pour une bonne couverture.
> À ajuster selon la couverture souhaitée.

## Format de sortie

Une table = un fichier, **nommé d'après le paramètre de réduction `n`** (ex. `./tables/137`).

```
nchains :16384 , ncolumn :4096 , redu :137
<point_de_départ> , <point_d_arrivée>
<point_de_départ> , <point_d_arrivée>
...
```

- 1ʳᵉ ligne : en-tête avec les paramètres de la table ;
- lignes suivantes : une chaîne par ligne, au format `départ , arrivée` (entiers décimaux).

Le dossier de sortie est créé s'il n'existe pas ; les fichiers existants de même nom sont écrasés.

## Implémentation

- **Parallélisme** : le travail est découpé en tâches `(table, chaîne)` distribuées dynamiquement
  à autant de threads que `available_parallelism()` en renvoie (compteur atomique partagé).
  Les threads renvoient les points d'arrivée par un canal `mpsc`.
- **Mémoire** : seuls les points d'arrivée sont gardés en RAM pendant le calcul
  (`ntables × nchains × 8` octets), les points de départ étant recalculables à partir de la base.
- **Aléa** : uniquement la bibliothèque standard, aucune dépendance de type `rand`.
  Ce n'est pas une source cryptographique, ce qui est suffisant ici.

## Limites connues

- Pas de phase de recherche (inversion d'un haché à partir des tables).
- Pas de dédoublonnage ni de détection de fusion de chaînes.
- Pas de tri des points d'arrivée (utile pour une recherche efficace ultérieure).
- Espace fixé à 38 bits (constantes `BITS` et `MAX_DOMAIN` dans `src/main.rs`).

## Structure du projet

```
hellman_tmto/
├── Cargo.toml
├── Cargo.lock
└── src/
    └── main.rs
```
