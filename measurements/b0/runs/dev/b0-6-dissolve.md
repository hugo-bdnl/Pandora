## B0-6 : dissolution

- Machine (`PANDORA_MACHINE`) : **non renseignée : mesure non officielle**
- Commit : `e8f70e4d7` (arbre modifié : mesure non officielle)
- Processeurs logiques visibles : 12
- Profil : release

### Dissolution : Jupiter (6 fil(s), 10000 masses-tests)

| Grandeur | Valeur |
|---|---|
| Débit avant dissolution (an/s) | 1.945 |
| Débit après dissolution (an/s) | 0.106 |
| Pas du global par an, avant / après | 258 / 7398 |
| Pas des sous-systèmes restants par an, avant / après | 19462 / 14620 |
| Sous-pas des masses-tests par an, avant / après | 112940 / 7300000 |
| `dt_max` des masses-tests (D61 sur l'état global seul, D110) après | 0.5 j |
| Corps du global après | 18 |
| Saut de position, de vitesse (écart de l'addition à la somme exacte) | 6.085e-5 m, 9.095e-13 m/s |
| Plus grand écart en ulp de la somme (TOL-69 : <= 0,5) | 0.500 |
| `Sigma GM` : écart entre le GM du barycentre et la somme de ses membres (TOL-69 : 0) ; somme du global avant / après | 0e0 ; 1.3289051864888882e20 / 1.328905186488888e20 |
| Verdict du saut (TOL-69) | PASS |
