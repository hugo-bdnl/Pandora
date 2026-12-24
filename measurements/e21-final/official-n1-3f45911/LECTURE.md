# Campagne finale d'E2.1, n° 1 (`3f45911`) : NON RECEVABLE

Interrompue à l'étape `probe` : le produit s'est arrêté sur une erreur 1,6 s après la première image (`phase=exit frame=95` sans
`finish.*`), message perdu (boîte de dialogue). Les étapes du produit n'ont pas été jouées ; ombres, sources, débit et délai ont tourné
mais ne valent pas pour la recette (règle « une campagne, un commit »).

Reproduit une fois ensuite sur 155 lancements, toujours après une seconde sans image : temps d'expiration d'une acquisition de la
swapchain. Cause probable, non prouvée : `Lost`. Correctif : la surface perdue est recréée, et l'erreur est écrite dans `phase.log`.
