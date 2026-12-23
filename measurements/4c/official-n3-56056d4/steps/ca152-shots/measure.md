| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-152 | [Saturne] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-152 | [Saturne] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [Saturne] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-152 | [Saturne] gitCommit sans « -dirty » | 56056d48df0f75c64f73a877bef8d82c656d3ee0 | arbre propre |  | PASS |  |
| CA-152 | [Saturne] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-152 | [Saturne] build | release | release |  | PASS |  |
| CA-152 | [Saturne] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-152 | [Saturne] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-152 | [Saturne] capture plein écran conservée | 644 ko | > 0 |  | PASS | D:\Projects\Pandora\measurements\4c\official-n3-56056d4\raw\ca152-shots\saturne\capture.png |
| CA-152 | [Saturne] passe planètes, médiane GPU, plein écran avec ombres (consigné) | 0.5934 ms | consigné | défaut de la validation 003 § 7 | INFO | mesure « produit » à présenter à l'owner (la spec ne fixe pas de seuil au produit) |
| CA-152 | [Saturne] temps GPU total, médiane (consigné) | 3.575 ms | consigné |  | INFO |  |
| CA-152 | [Saturne] fps médian et p99 (consigné) | 165.0 i/s ; p99 6.22 ms | consigné |  | INFO |  |
| CA-152 | [Saturne] fenêtre mesurée | 25.3 s | >= 8 s |  | PASS |  |
| CA-152 | [Saturne] la caméra est près de la planète (recherche réussie) | altitude 2.48e+08 à 2.48e+08 m (4.1 à 4.1 rayons) | <= 6.03e+08 m (10 rayons) | IAU 2015 B3 | PASS | altitude de la fenêtre mesurée ; sinon la recherche n'a pas cadré la planète : relire la capture |
| CA-150 | [Saturne] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-152 | [Jupiter] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-152 | [Jupiter] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [Jupiter] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-152 | [Jupiter] gitCommit sans « -dirty » | 56056d48df0f75c64f73a877bef8d82c656d3ee0 | arbre propre |  | PASS |  |
| CA-152 | [Jupiter] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-152 | [Jupiter] build | release | release |  | PASS |  |
| CA-152 | [Jupiter] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-152 | [Jupiter] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-152 | [Jupiter] capture plein écran conservée | 661 ko | > 0 |  | PASS | D:\Projects\Pandora\measurements\4c\official-n3-56056d4\raw\ca152-shots\jupiter\capture.png |
| CA-152 | [Jupiter] passe planètes, médiane GPU, plein écran avec ombres (consigné) | 0.1164 ms | consigné | défaut de la validation 003 § 7 | INFO | mesure « produit » à présenter à l'owner (la spec ne fixe pas de seuil au produit) |
| CA-152 | [Jupiter] temps GPU total, médiane (consigné) | 3.202 ms | consigné |  | INFO |  |
| CA-152 | [Jupiter] fps médian et p99 (consigné) | 165.1 i/s ; p99 6.22 ms | consigné |  | INFO |  |
| CA-152 | [Jupiter] fenêtre mesurée | 29.4 s | >= 8 s |  | PASS |  |
| CA-152 | [Jupiter] la caméra est près de la planète (recherche réussie) | altitude 2.98e+08 à 2.98e+08 m (4.2 à 4.2 rayons) | <= 7.15e+08 m (10 rayons) | IAU 2015 B3 | PASS | altitude de la fenêtre mesurée ; sinon la recherche n'a pas cadré la planète : relire la capture |
| CA-150 | [Jupiter] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-152 | captures à présenter à l'owner | raw/ca152-shots/<planète>/capture.png | consigné |  | INFO | la capture montre-t-elle les ombres (anneaux sur Saturne ; lunes sur Jupiter selon la date) ? |
