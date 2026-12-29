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
ui-detail-mass-original-effective = The original value includes the moons { $moons }, not simulated separately; planet alone: { $mass }.
ui-detail-mass-effective = The dynamics uses the effective mass { $mass }: the planet plus the moons { $moons }, folded into it and not simulated separately.
ui-detail-input-value = { $name }: { $value }
ui-input-planet-alone = planet alone
provenance-reason-star-mass-out-of-range = the mass is outside 0.179 to 31 solar masses, so the relation is extrapolated
provenance-reason-off-model = value set by you, off-model
provenance-reason-planet-radius-extrapolated = outside the published domain of the relation: extrapolated radius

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
category-debris-cluster = Debris cluster
category-meteor = Meteor
category-small-body = Small body
ui-model-kepler-conic = Keplerian conic (analytic)
ui-model-frozen-state = Frozen state
ui-model-ias15-nbody = IAS15 N-body integration
ui-model-planet-effective-gm = Effective planet mass (planet plus folded moons)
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
ui-time-go-hint = Restarts from the real sky, between 1976 and 2076. Your changes are lost, unless you return to a date already played.
ui-time-rewind-hour = −1 h
ui-time-rewind-day = −1 d
ui-time-rewind-month = −30 d
ui-time-rewind-hint = Go back in the saved history; your events are kept.
ui-time-shown = { $date } UTC
ui-time-clamped = Simulation running late
ui-time-clamped-hint = The displayed time is capped: the simulation cannot keep up with the requested speed.
ui-time-sim-limit = Simulation limit: 16 March 12,077.
ui-time-range-end-hint = The simulation is paused at the last available date. Go back, or restart from the real sky between 1976 and 2076.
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
ui-date-advance = Date after 2076: "Go to date" does not reach that far. Advance to this date?
ui-date-extended = Extended calendar, estimated UTC time
ui-advance-button = Advance…
ui-advance-hint = Computes what happens next in your game, up to the year 12,077. Your bodies and events are kept.
ui-advance-title = Advance
ui-advance-submit = Advance
ui-advance-span = Duration
ui-advance-span-100 = + 100 years
ui-advance-span-1000 = + 1,000 years
ui-advance-span-10000 = + 10,000 years
ui-advance-date = Arrival date (UTC)
ui-advance-wait = Estimated wait: about { $duration }. A very close encounter between two bodies can lengthen it.
ui-advance-wait-pending = Estimating the wait…
ui-advance-wait-unknown = Wait not estimated.
ui-advance-follow-moons = Also track the moons of the other planets: wait of about { $duration }
ui-advance-follow-moons-unknown = Also track the moons of the other planets: wait not estimated
ui-advance-group-computed = Sun, planets, Pluto, Moon, Ceres, Pallas, Vesta
ui-advance-group-created = Created or modified bodies, meteors, isolated systems
ui-advance-group-moons = Moons of the other planets
ui-advance-group-asteroids = Catalogue asteroids
ui-advance-tracked = tracked
ui-advance-kept = orbit kept, position not computed
ui-advance-unmeasured = tracked, accuracy not measured beyond 100 years
ui-advance-not-tracked = not tracked: starting orbit kept, position not predicted
ui-advance-moon-unpredicted = Moon: position not predicted
ui-advance-running = Advancing: { $date }. About { $duration } left.
ui-advance-running-unmeasured = Advancing: { $date }.
ui-advance-stop = Stop here
ui-advance-return = Return to the start of the advance
ui-advance-shorter = Run a shorter one
ui-duration-s = { $value } s
ui-duration-min = { $value } min
ui-duration-h = { $value } h
ui-precision-error = Model error: less than { $km } km in position
ui-precision-modified = Model error, not a deviation from the real sky: your system is modified. A close encounter makes it meaningless.
ui-precision-estimated = Position: estimated
ui-precision-unpredicted = Position: not predicted
ui-precision-unverified = Position: not verified
ui-precision-face-estimated = Time of day and facing side of the Earth: estimated
ui-precision-face-unpredicted = Time of day and facing side of the Earth: not predicted
ui-precision-earth-axis = Axis and seasons of the Earth: estimated
ui-precision-other-axis = Axis and time of day: approximate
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
ui-marker-group = { $name } +{ $count }
ui-marker-group-hint = { $count } bodies close together on screen: click to list them
ui-row-map = Map
ui-map-mapped = { $percent } % mapped
ui-detail-map-coverage = Source: { $source }. Share of the surface covered by the map, weighted by area, read from the coverage mask of the texture; the rest is drawn neutral (unmapped).
ui-unmapped-label = unmapped

# Crédits (EF-34)
ui-credits-button = Credits
ui-credits-title = Credits and licenses
ui-credits-missing = The credits file is missing or empty.
ui-credits-close = Close

# Modèles de calcul des rapports d'événement (U3b)
ui-model-impact-geometry = Impact geometry (relative positions and velocities)
ui-model-impact-energy-reduced-mass = Reduced-mass kinetic energy
ui-model-collins-2005-crater = Crater law of Collins et al. (2005)
ui-model-leinhardt-stewart-2012-regime = Collision regime of Leinhardt and Stewart (2012)
ui-model-roche-fluid-murray-dermott-1999 = Fluid Roche limit (Murray and Dermott 1999)
ui-model-impact-perfect-merge = Perfect merger of the two bodies
ui-model-tidal-entry-geometry = Geometry at entry below the Roche limit
ui-model-disruption-mp20 = Bound and escaped parts at disruption (published model; two clusters: Pandora construction)

# Types d'événement (U3b), un libellé par `EventKind` de `content`
ui-event-kind-modify-body = Body change
ui-event-kind-spawn-body = Creation
ui-event-kind-create-body = Creation
ui-event-kind-create-system = Isolated system creation
ui-journal-creation-star = Creation: star
ui-journal-creation-planet = Creation: planet
ui-journal-creation-asteroid = Creation: asteroid
ui-journal-creation-meteor = Creation: meteor
ui-event-kind-remove-body = Body removal
ui-event-kind-set-fidelity = Fidelity change
ui-event-kind-impact = Impact
ui-event-kind-tidal-warning = Tidal limit (warning)
ui-event-kind-long-advance = Advance of more than 100 years
ui-event-kind-disruption = Body disruption

# Événements : bouton, panneau, date, origine et statut (U3a, U3e)
ui-events-button = Events
ui-events-button-hint = Create, change or remove a body, and read the log
ui-events-title = Events
ui-events-tab-create = Create
ui-events-tab-journal = Log
ui-events-close = Close
ui-events-create-pick = What do you want to create?
ui-event-date-past = The event date is before the displayed date: an event cannot change the past.
ui-event-origin-user = User
ui-event-origin-simulation = Simulation
ui-event-status-scheduled = Scheduled
ui-event-status-applied = Applied
ui-event-status-skipped = Skipped

# Journal des événements (U3e)
ui-journal-title = Event log
ui-journal-empty = No event yet.
ui-journal-col-number = No.
ui-journal-col-date = Date (UTC)
ui-journal-col-kind = Type
ui-journal-col-object = Object
ui-journal-col-origin = Origin
ui-journal-col-status = Status
ui-journal-cancel = Cancel
ui-journal-cancel-hint = Cancels this event: the simulation is recomputed without it.
ui-journal-cancel-cause-hint = Consequence of the simulation: cancel the event that caused it.
ui-journal-report = View report
ui-journal-goto = Go to
ui-journal-skip-reason = Skipped: { $reason }
ui-journal-raw-reason = Detail: { $reason }
ui-journal-object-pair = { $first } and { $second }
ui-journal-tidal-group = { $body }: below the tidal limit of a fluid body ({ $primary }). Unknown cohesion, disruption not computed (entries: { $count }, last on { $date } UTC)
ui-journal-tidal-star-group = { $body }: below the tidal limit ({ $primary }). Mass loss of a star not computed (entries: { $count }, last on { $date } UTC)
ui-journal-group-expand = Show entries
ui-journal-group-collapse = Hide entries

# Rapport d'événement (U3f)
ui-report-close = Close
ui-report-event = Event { $event }, on { $date } UTC
ui-report-col-quantity = Quantity
ui-report-col-value = Value
ui-report-col-source = Source
ui-report-warnings = Notes
ui-report-no-items = No quantity in this report.
ui-report-sources = Source details

# Notices d'événement (U3f)
ui-notice-view-report = View report
ui-notice-goto = Go to body
ui-notice-catalog-absorbed = Asteroids absorbed: { $body } (count: { $count }, last on { $date } UTC)
ui-notice-event-warnings = Event { $event }: { $warnings }
ui-notice-tidal-group = { $body }: below the tidal limit of a fluid body ({ $primary }). Unknown cohesion, disruption not computed (entries: { $count }, last on { $date } UTC)
ui-notice-tidal-star-group = { $body }: below the tidal limit ({ $primary }). Mass loss of a star not computed (entries: { $count }, last on { $date } UTC)

# Panneau du corps : grandeurs et boutons d'événement (U3f)
ui-row-luminosity = Luminosity
ui-row-temperature = Effective temperature
ui-inspector-modify = Change…
ui-inspector-remove = Remove…
ui-inspector-aim = Aim at this body…

# Formulaires d'événement : titres, actions, moment (U3c)
ui-form-title-modify = Change { $name }
ui-form-title-spawn-asteroid = Create an asteroid
ui-form-title-spawn-meteor = Create a meteor
ui-form-title-new-asteroid = New asteroid
ui-form-title-new-meteor = New meteor
ui-form-title-launch = Launch a body (target: { $name })
ui-form-title-remove = Remove { $name }
ui-form-title-fidelity = Region fidelity
ui-form-apply = Apply
ui-form-create = Create
ui-form-launch = Launch
ui-form-remove = Remove
ui-form-cancel = Cancel
ui-form-when = When
ui-form-when-now = Now
ui-form-when-date = At date
ui-form-date-label = Date (UTC)
ui-form-paused-note = Time is paused while you type.
ui-form-pause-at-impact = Pause at impact

# Formulaires d'événement : champs (U3c)
ui-form-mass = Mass
ui-form-radius = Radius
ui-form-position = Position
ui-form-velocity = Velocity
ui-form-name = Name
ui-form-kind = Type
ui-form-frame = Measured from
ui-form-frame-primary = the central body
ui-form-frame-barycentric = the system's centre of mass
ui-form-radius-law = Radius law
ui-form-radius-law-hint = Body radius after a mass change
ui-form-radius-law-default = Default
ui-form-radius-law-constant-density = Constant density
ui-form-radius-law-constant-radius = Constant radius
ui-form-radius-law-stellar = Stellar relation
ui-form-spawn-kind-meteor = Meteor
ui-form-spawn-kind-asteroid = Asteroid
ui-form-spawn-kind-planet = Planet
ui-form-spawn-kind-star = Star
ui-form-trajectory = Trajectory
ui-form-trajectory-free = Free
ui-form-trajectory-relative = Relative to a body
ui-form-trajectory-aimed = Aimed at a body
ui-form-trajectory-free-hint = Position and velocity are measured from the centre of gravity of the system.
ui-form-reference = Reference body
ui-form-aim-target = Target
ui-form-aim-impact-days = Impact after departure (days)
ui-form-aim-speed = Impact speed
ui-form-aim-direction = Arrival direction
ui-form-aim-impact-parameter = Impact angle
ui-form-aim-angle = 0°: head-on. The larger the angle, the more grazing the hit.
ui-form-aim-azimuth = Side hit
ui-form-readback = = { $value }
ui-form-readback-solar-mass = = { $value } solar masses
ui-form-fidelity-region = Region
ui-form-fidelity-level = Level
ui-form-fidelity-advanced = Advanced
ui-form-fidelity-hint = Analytic: each body follows a Kepler conic around the central body, with no interaction between bodies and no impact detection; an unbound orbit is refused. Frozen: bodies stop at their position at the time of the change and time no longer acts on them; their velocity is kept so they resume without a jump. The event can be cancelled like any other.

# Formulaires d'événement : indications et refus (U3c)
ui-form-hint-test-mass = Too small to pull on other bodies: its mass only matters for the impact.
ui-form-hint-massive = Massive body: it exerts its gravity on the other bodies.
ui-form-star-out-of-domain = Outside the { $min } to { $max } solar masses domain: values are extrapolated.
ui-form-nothing-changed = No field has changed.
ui-form-state-now-only = Position and velocity can only be changed now: a dated event would replace the whole state.
ui-form-pause-for-state = Pause time to apply a position, a velocity or an aimed shot now.
ui-form-pause-button = Pause time
ui-form-error-number = A number is expected.
ui-form-error-mass-positive = The mass must be strictly positive.
ui-form-error-radius-positive = The radius must be strictly positive.
ui-form-error-mass-max = The mass exceeds the physical bound ({ $max } kg).
ui-form-error-radius-max = The radius exceeds the physical bound ({ $max } m).
ui-form-error-radius-max-km = The radius exceeds the physical bound ({ $max } km).
ui-form-error-position-max = The position exceeds the physical bound ({ $max } m).
ui-form-error-speed-max = The speed exceeds the physical bound ({ $max } m/s).
ui-form-error-speed-positive = The speed must be strictly positive.
ui-form-error-mass-min-massive = A massive body must weigh at least { $min } kg.
ui-form-error-name-empty = The name cannot be empty.
ui-form-error-name-too-long = The name is longer than { $max } characters.
ui-form-error-impact-parameter = The impact angle must be between { $min }° and { $max }°.
ui-form-error-impact-window = The impact must fall after the departure, at most { $span } days later.
ui-form-error-direction-zero = The arrival direction cannot be zero.
ui-form-error-no-target = No body is selected.

# Fichiers : menu, boîtes, confirmations (U4b)
ui-file-menu = File
ui-file-save-game = Save game…
ui-file-load-game = Load game…
ui-file-export-scenario = Export scenario…
ui-file-import-scenario = Import scenario…
ui-file-demo = Demonstration
ui-file-save-game-title = Save the game
ui-file-load-game-title = Load a game
ui-file-export-scenario-title = Export the scenario
ui-file-import-scenario-title = Import a scenario
ui-file-filter-game = Pandora game (*.pandora-save)
ui-file-filter-scenario = Pandora scenario (*.pandora.json)
ui-file-confirm-discard = Your events have changed since the last save. Continue and lose these changes?
ui-file-confirm-continue = Continue
ui-file-confirm-cancel = Cancel
ui-file-overwrite = The file { $file } already exists. Replace it?
ui-file-path-protected = Files cannot be saved in the { $folder } folder of the application. Choose another folder.
ui-file-busy = File operation in progress…
ui-file-demo-missing = The demonstration game is missing: it ships with the application.

# Notices de fichier (U4b)
ui-notice-scenario-imported = Scenario { $file } imported.
ui-notice-scenario-exported = Scenario saved as { $file }.
ui-notice-game-saved = Game saved as { $file }.
ui-notice-game-loaded = Game { $file } loaded.
ui-notice-detail = { $detail }

# Démonstration (U4b)
ui-demo-label = Demonstration
ui-demo-loading = Loading the demonstration…
ui-demo-flying = Flying to the Moon
ui-demo-firing = A meteoroid is launched at the Moon
ui-demo-cruise = The meteoroid travels towards the Moon
ui-demo-approach = Final approach, time slowed down
ui-demo-report = Impact report
ui-demo-done = End of the demonstration

# Historique d'une partie chargée (U4b)
ui-event-historical = Historical
ui-event-historical-hint = This event predates the loaded game: it stays visible but can no longer be cancelled.

# Valeurs de l'argument « what » des refus de fichier (U4b)
ui-what-events = events
ui-what-data-digests = data file fingerprints
ui-what-generators = generators
ui-what-regions = regions
ui-what-text = text length
ui-what-event-id = event identifier
ui-what-event-seq = event sequence number
ui-what-object-id = object identifier
ui-what-solar-1pn = relativistic correction setting
ui-what-test-mass-set = test-mass set
ui-what-locals = local objects
ui-what-counters = counters
ui-what-length = section length
ui-what-digest = section checksum
ui-what-codec = section format

# Lunes : notifications regroupées et journal de la dissolution d'un système (lot 3b d'E1.2, EF-45)
ui-notice-moon-unbound = Unbound moon: { $moon } is no longer held by { $planet } (count: { $count }, last on { $date } UTC)
ui-notice-moon-collision = Moon collision: { $moon } (count: { $count }, last on { $date } UTC)
ui-event-kind-dissolve-subsystem = Moon system folded
ui-event-kind-moon-unbound = Moon set free
ui-journal-dissolve = { $planet }: { $motif }
ui-journal-dissolve-moon = { $planet }, { $moon }: { $motif }
ui-dissolve-motif-unbound = moon no longer bound
ui-dissolve-motif-hill-exit = moon beyond half the Hill radius (scheme change)
ui-dissolve-motif-intrusion = massive body too close to the moon system (scheme change)
ui-dissolve-motif-planet-removed = planet removed
ui-dissolve-motif-last-moon-removed = last moon removed
ui-dissolve-motif-disrupted = body disrupted
ui-row-speed-star = Speed relative to the star
ui-row-distance-star = Distance to the star
ui-report-parties = Projectile: { $projectile }, target: { $target }
ui-report-catalog-asteroid = Catalogue asteroid
ui-notice-impact = { $parties }. { $text }
ui-reports-button = Reports
ui-reports-button-hint = Browse the data reports of this game
ui-reports-title = Reports
ui-reports-filter = Type
ui-reports-all-types = All types
ui-reports-empty = No report yet.
ui-reports-row = { $type } · { $date }
ui-reports-unavailable = { $bodies } — report unavailable
ui-reports-absorbed = Asteroids absorbed: { $body } (count: { $count })
