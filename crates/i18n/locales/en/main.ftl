# English interface texts (lot U2a). Real numbers are formatted by `ui::format`, not by Fluent.

# Langue et erreurs
ui-lang-label = Language
ui-lang-en = EN
ui-lang-fr = FR
ui-lang-hint = Change the interface language
ui-i18n-parse = The translations for language { $lang } could not be loaded: { $message }

# Panneau du corps
ui-inspector-title = Selected body
ui-inspector-empty = Click a body in the scene, or search for one by name.
ui-inspector-close = Close
ui-row-name = Name
ui-row-category = Category
ui-row-region = Region
ui-row-fidelity = Fidelity
ui-row-mass = Mass
ui-row-mass-system = System mass
ui-row-radius = Radius
ui-row-speed = Heliocentric speed
ui-row-distance-sun = Distance to the Sun
ui-region-solar-system = Solar system
ui-value-unavailable = —
ui-state-approximate = Approximate state: the last published image, not the exact displayed date.

# Badges de provenance (EF-44)
ui-badge-real = Real
ui-badge-derived = Derived
ui-badge-generated = Generated
ui-badge-created = Created
ui-badge-modified = Modified
ui-badge-estimated = Estimated
ui-badge-speculative = Speculative
ui-detail-real = Source: { $citation } ({ $url }), extracted { $date }, license { $license }.
ui-detail-derived = Derived with { $model } from { $inputs }.
ui-detail-derived-state = Derived from Horizons (epoch { $epoch }) by Pandora propagation to the anchor { $anchor }.
ui-detail-state-model = Computed by { $model } from the state at the anchor ({ $anchor }).
ui-detail-input-quantity = { $name } ({ $quantity })
ui-detail-generated = Generator { $generator } version { $version }, seed { $seed }.
ui-detail-created = Created by event { $event }.
ui-detail-modified = Modified by event { $event }.
ui-detail-modified-rule = Law: { $rule }.
ui-detail-modified-original = Original value: { $value } ({ $origin }).
ui-detail-estimated = Estimated with { $model }.
ui-detail-speculative = Outside the domain of validity of { $model }: { $reason }.
ui-detail-mass-from-gm = Converted from GM with G = { $g } m³ kg⁻¹ s⁻².
ui-detail-system-gm = GM of the whole system: the mass includes the moons.
provenance-reason-star-mass-out-of-range = the mass is outside 0.179 to 31 solar masses, so the relation is extrapolated

# Fidélités, catégories et modèles
ui-fidelity-nbody = N-body
ui-fidelity-analytic = Analytic
ui-fidelity-frozen = Frozen
category-star = Star
category-planet = Planet
category-moon = Moon
category-dwarf-planet = Dwarf planet
category-asteroid = Asteroid
category-test-mass = Test mass
ui-model-kepler-conic = Keplerian conic (analytic)
ui-model-frozen-state = Frozen state
ui-model-ias15-nbody = IAS15 N-body integration
ui-model-radius-constant-density = Radius at constant density
ui-model-stellar-eker-2018 = Stellar mass-radius relation (Eker et al. 2018)

# Unités
ui-unit-kg = kg
ui-unit-km = km
ui-unit-km-s = km/s
ui-unit-au = au
ui-unit-utc = UTC

# Temps (EF-05 à EF-08)
ui-time-title = Time
ui-time-pause = Pause
ui-time-resume = Resume
ui-time-speed = Speed
ui-time-speed-hint = Simulated time per second of real time
ui-time-date-label = Go to date (UTC)
ui-time-date-hint = YYYY-MM-DD hh:mm:ss
ui-time-go = Go
ui-time-rewind-hour = −1 h
ui-time-rewind-day = −1 d
ui-time-rewind-month = −30 d
ui-time-rewind-hint = Go back in the saved history; your events are kept.
ui-time-shown = { $date } UTC
ui-time-clamped = Simulation running late
ui-time-clamped-hint = The displayed time is capped: the simulation cannot keep up with the requested speed.
ui-time-confirm-jump = Confirm the jump
ui-time-confirm-jump-hint = The jump restarts from the ephemerides and discards your changes.
ui-warp-s = { $value } s/s
ui-warp-min = { $value } min/s
ui-warp-hour = { $value } h/s
ui-warp-day = { $value } d/s
ui-warp-week = { $value } wk/s
ui-warp-year = { $value } yr/s
ui-progress-replay = Recomputing… { $percent }%
ui-date-format = Invalid date format. Expected: YYYY-MM-DD hh:mm:ss (UTC).
ui-date-out-of-range = The date { $date } is outside the supported range ({ $min } to { $max }, UTC).

# Notices
ui-notice-title = Notices
ui-notice-dismiss = Dismiss
ui-notice-info = Information
ui-notice-warning = Warning
ui-notice-error = Error
ui-notice-event-applied = Event { $event } applied.

# Vue
ui-view-title = View
ui-view-camera = Camera
ui-view-camera-orbit = Orbit
ui-view-camera-follow = Follow
ui-view-camera-free = Free
ui-view-scale = Scale
ui-view-scale-real = Real
ui-view-scale-enlarged = Enlarged
ui-view-exposure = Exposure

# Recherche
ui-search-label = Search
ui-search-hint = Body name…
ui-search-no-result = No matching body.

# Crédits (EF-34)
ui-credits-button = Credits
ui-credits-title = Credits and licenses
ui-credits-missing = The credits file is missing or empty.
ui-credits-close = Close
