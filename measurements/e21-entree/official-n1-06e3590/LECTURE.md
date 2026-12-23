# Campagne n° 1 du banc d'entrée d'E2.1 (2026-12-23, `06e3590`) : NON RECEVABLE

- **Scène de référence** : trois passes complètes, seuils D151 tenus (170 i/s, p99 14,2 à 14,3 ms, 1,000 an/s, 0 recul).
- **Variante serrée : non mesurée.** Le produit ne s'est pas fermé en 30 s, 3 passes sur 3 : aucune sortie écrite. Les FAIL de `summary.md`
  disent « pas de mesure », pas « seuil manqué ».
- **Cause** : défaut du banc. `ProductSource::finish` relisait le journal par `HostHandle::event_log`, qui attend le verrou du monde ; le fil de
  simulation d'un monde en retard le reprend sans pause. Le produit sans `--e21-scene` n'utilise pas ce chemin. Corrigé par `HostHandle::events`.
- **Preuve** : même scène, arrêt de la source en 6,6 s et 29,0 s avant (répétitions), 0,19 s après.
- Campagne rejouée en entier : une campagne = un commit. Le coût d'un pas (`e21-cost`) n'est pas touché par le défaut.
