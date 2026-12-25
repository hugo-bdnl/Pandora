# Idée : voir l'univers dans d'autres longueurs d'onde

_Version : 2026-12-25. Demande de l'owner : pouvoir passer en infrarouge, ultraviolet, etc., « car tout ne se voit pas dans l'espace ». Statut : **calendrier du § 6
validé par l'owner le 2026-12-25**, à inscrire au journal des décisions par la session du PC ; le reste est une étude. Lue dans le code de `main` (`e0d71e0`). Aucun numéro attribué._

**Verdict : faisable, et bien préparé par ce qui existe.** À une condition : ce ne sont pas des filtres posés sur l'image, mais une autre façon de la calculer.

## 1. Pourquoi un simple filtre de couleur ne suffit pas

Un filtre sur l'image finie ne fait que reteinter la lumière visible. Il ne peut pas faire apparaître ce qui n'y est pas : la face nuit d'une planète, qui
est noire en visible, resterait noire en « infrarouge ». Il faut calculer **combien chaque astre émet et renvoie dans la bande choisie**, puis traduire en
couleurs visibles. Ces couleurs sont toujours une convention : l'écran ne montre que du visible. L'interface doit le dire.

## 2. Ce qu'on verrait

Calculs de ce document, corps noirs.

| Vue | Ce qui change | Repère chiffré |
|---|---|---|
| **Infrarouge thermique** (8 à 13 µm) | Les planètes brillent de leur propre chaleur, **face nuit comprise** ; lave et planètes brûlantes éclatantes | Terre : lumière solaire renvoyée < 1 % de ce qu'elle émet |
| **Proche infrarouge** (1 à 2,5 µm) | Les étoiles froides ressortent ; les corps incandescents aussi | 56 % du rayonnement d'une étoile de 3 000 K, contre 11 % en visible |
| **Ultraviolet** (0,1 à 0,38 µm) | Les étoiles chaudes dominent, les froides s'effacent | À surface égale, une étoile de 10 000 K émet 40 fois plus que le Soleil, une de 3 000 K 1 000 fois moins |
| **Rayons X** | Presque tout s'éteint ; restent couronnes, matière tombant sur un trou noir, supernovae jeunes | Le corps noir du Soleil ne donne rien : il faut un modèle de couronne |
| **Radio, micro-ondes** | Ciel transformé : gaz de la Voie lactée, pulsars, fond cosmologique | Cartes réelles nécessaires |
| **Gamma** | Sursauts, plan de la Voie lactée | Cartes réelles nécessaires |

**Lien avec les événements extrêmes**, qui rend l'idée plus qu'un gadget :

- éclair d'impact : à 2 500 K, seulement 5 % de sa lumière est visible, presque tout est infrarouge ;
- premier éclat d'une supernova : ultraviolet et rayons X, presque rien en visible ;
- planète reformée en fusion : éclatante en infrarouge, longtemps après avoir pâli en visible ;
- matière autour d'un trou noir : surtout en rayons X.

## 3. Ce que le code apporte déjà

| Besoin | Existant |
|---|---|
| Température de chaque étoile | Oui : catalogue et `Emission::temperature_k` (`render/src/light/mod.rs`) |
| Astres qui émettent sans être « le Soleil » | Oui : `BodyDraw::emission` (ADR-0031) |
| Température des planètes | Moyenne seulement, « d'équilibre » (`creation-astres.md` § 3) : pas de différence jour / nuit |
| Image à grande plage de luminosité, exposition automatique | Oui, mais réglée en luminance visible (cd/m²) avec planchers et plafonds |
| Réflexion des surfaces hors du visible | **Non** : les textures sont en couleurs visibles |
| Atmosphère hors du visible | **Non** : coefficients pour rouge, vert et bleu seulement |

## 4. Mise en œuvre

| Option | Pour | Contre |
|---|---|---|
| A. Filtre sur l'image finie | Très simple, sans risque | Faux et trompeur : contraire à la règle « physique réelle » |
| **B. Une bande à la fois, calculée par astre (recommandée)** | Physique ; **mêmes passes de rendu**, avec d'autres coefficients, donc coût proche de l'actuel | Touche tous les shaders ; données à trouver hors du visible |
| C. Rendu spectral complet (16 bandes ou plus) | Le plus juste, tous filtres possibles | Plusieurs fois le coût graphique ; hors budget |

Principe de l'option B :

1. **Une bande** = un intervalle de longueurs d'onde, découpé en trois tranches. La plus courte devient bleue, la moyenne verte, la plus longue
   rouge. Pour la chaleur, une palette du sombre au clair est plus lisible, avec l'échelle en kelvins.
2. **Ce qu'un astre émet** : table précalculée de l'émission selon la température, par bande. Étoiles, planètes et effets utilisent la même.
3. **Température des surfaces.** Sans atmosphère : calculée en chaque point selon la hauteur du Soleil (Lune au zénith : ≈ 386 K). La nuit demande une règle
   simple d'inertie, sinon elle tomberait à 0 K. Avec atmosphère : température plus uniforme. Vénus montre le sommet de ses nuages, pas son sol.
4. **Ce qu'un astre renvoie** : la carte visible, mise à l'échelle par un albédo de la bande, étiquetée « estimé » faute de carte réelle.
5. **Atmosphère** : une opacité par bande, d'abord très simple (transparente ou opaque), puis affinée en E4.2.
6. **Exposition** : une échelle par bande ; les seuils actuels n'ont de sens qu'en visible.
7. **Aucun effet sur la simulation** : c'est un réglage de vue. En mode visible, l'image doit rester **identique** à celle d'aujourd'hui, et c'est un test.

**À l'écran** : un sélecteur « Vue » (Visible, Proche infrarouge, Chaleur, Ultraviolet…), un raccourci pour revenir au visible, et une mention permanente, par exemple
« Chaleur, 8 à 13 µm, couleurs représentées ». Les cases sans modèle disent « non modélisé » au lieu d'afficher du noir.

**Limites à annoncer** : une étoile n'est pas un corps noir en ultraviolet (écart fort, à sourcer) et pas du tout en rayons X ; pas de carte des surfaces dans ces bandes.

**À ne pas confondre** avec des vues de choses qui ne sont pas de la lumière : champ de gravité, champ magnétique, ondes gravitationnelles. Le même sélecteur pourra les
accueillir plus tard, sous un titre séparé (« Champs »).

## 5. Le ciel de fond

Le ciel d'aujourd'hui est fait d'étoiles une à une, et chacune a sa température : infrarouge proche et ultraviolet se calculent donc directement (étoiles très poussiéreuses
exceptées). Mais le catalogue a été choisi en lumière visible : les astres brillants **seulement** en infrarouge ou en X en sont absents.

Pour radio, X et gamma, il faut des cartes réelles du ciel. Des archives publiques existent, par exemple
[LAMBDA de la NASA](https://lambda.gsfc.nasa.gov/product/foreground/fg_diffuse.html) (carte radio à 408 MHz, poussière infrarouge). **Licences non vérifiées.** Ces cartes sont prises depuis la
Terre : elles deviennent fausses en s'éloignant, et doivent s'effacer.

## 6. Quand le faire

**Calendrier validé par l'owner (2026-12-25).**

| Étape | Contenu | Pourquoi là |
|---|---|---|
| **E2.3** | Rien de visible, mais **une règle** : chaque effet décrit sa température et sa puissance, jamais une couleur fixe | Coûte presque rien maintenant ; évite de tout refaire |
| **V1, entre E2.3 et E2.4** | Visible, proche infrarouge, chaleur, ultraviolet ; étoiles, planètes, impacts, supernova | Données déjà là ; enrichit tout ce qui suit |
| **V2, avec la partie 4 d'E2.4** | Rayons X | Les trous noirs lui donnent son intérêt |
| **V3, avec E3** | Radio, micro-ondes, gamma : cartes du ciel réelles | Va avec la Voie lactée |
| **E4.2** | Atmosphères par bande | Modèle d'atmosphère revu à ce moment |

Écarté : tout reporter à E3. V1 s'ajoute donc entre deux livrables d'E2 : `perimetre.md` est à réviser (D124 fixe l'ordre des étapes).

Budget proposé : ≤ 0,3 ms de carte graphique en plus par rapport au visible, à mesurer sur un prototype. Une décision d'architecture (ADR) est nécessaire avant V1, car
tous les shaders sont concernés.

## 7. À faire avant une spec

1. `astrophysicist` : bandes exactes, écart des étoiles au corps noir, températures jour / nuit, albédos par bande, avec sources.
2. `solution-architect` : unité commune de l'image hors du visible, ADR.
3. `render-dev` : prototype « Chaleur » sur la Terre et la Lune, coût mesuré.
4. Session du PC : inscrire le calendrier au journal des décisions, placer V1 à V3 dans `perimetre.md`, créer les exigences.
