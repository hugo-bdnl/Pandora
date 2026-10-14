# Module procgen (proprietaire : physics-dev). Depend de sim/det_math seulement si une transcendante
# devenait necessaire (non prevu : le generateur n'utilise que + - * / floor et des entiers).
pandora_add_module(procgen DEPS picosha2::picosha2)
