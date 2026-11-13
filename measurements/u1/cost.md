# U1f, § 6.1 : coût par image (sortie de `crates/navigation/tests/u1f_cost.rs`)

14 cibles, 10 000 `update` par cas après 1 000 de chauffe ; recherche : 1 000 requêtes sur 10 014 entrées. Durées en microsecondes.

| Cas | n | médiane (us) | p99 (us) | max (us) | moyenne (us) |
|---|---|---|---|---|---|
| orbit | 10000 | 4.000 | 6.200 | 126.800 | 4.195 |
| follow | 10000 | 2.400 | 2.700 | 91.000 | 2.450 |
| free | 10000 | 4.000 | 5.100 | 89.400 | 4.079 |
| flight | 10000 | 45.800 | 66.200 | 143.600 | 45.061 |
| query | 1000 | 302.400 | 601.700 | 762.700 | 289.217 |
