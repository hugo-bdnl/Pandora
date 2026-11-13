# U1f, § 6.1 : coût par image (sortie de `crates/navigation/tests/u1f_cost.rs`)

14 cibles, 10 000 `update` par cas après 1 000 de chauffe ; recherche : 1 000 requêtes sur 10 014 entrées. Durées en microsecondes.

| Cas | n | médiane (us) | p99 (us) | max (us) | moyenne (us) |
|---|---|---|---|---|---|
| orbit | 10000 | 3.800 | 6.200 | 60.700 | 4.036 |
| follow | 10000 | 2.200 | 3.400 | 23.100 | 2.244 |
| free | 10000 | 3.800 | 4.100 | 28.200 | 3.816 |
| flight | 10000 | 47.400 | 73.200 | 281.600 | 48.169 |
| query | 1000 | 432.900 | 703.300 | 1036.300 | 353.913 |
