# English error and report messages of `pandora-events` and of the events (U3b).

event-unknown-kind = The event type "{ $kind }" does not exist.
event-unsupported-version = Version { $version } of event type "{ $kind }" is not supported.
event-invalid-payload = The event parameters are invalid: { $reason }
event-duplicate-id = Event identifier { $event } is already taken.
event-duplicate-seq = Sequence number { $seq } is already taken in the log.
event-duplicate-kind = Event type "{ $kind }" is already registered.
event-not-a-test-mass = Object { $object } is static (neither a test mass nor a massive body): this event applies only to dynamic bodies.
event-out-of-bounds =
    { $quantity ->
        [mass] The mass entered ({ $value } kg) is outside the accepted physical bounds.
        [radius] The radius entered ({ $value } m) is outside the accepted physical bounds.
        [gm] The gravitational parameter GM entered ({ $value } m³/s²) is outside the accepted physical bounds.
        [position] The position entered ({ $value } m) is outside the accepted physical bounds.
        [velocity] The velocity entered ({ $value } m/s) is outside the accepted physical bounds.
        [distance] The entered distance to the Sun ({ $value } m) is outside the range allowed for this mass.
        [system-distance] This system would be { $value } m from another isolated system: too close.
        [longitude] The entered longitude ({ $value } rad) is not a valid angle.
        [latitude] The entered latitude ({ $value } rad) must be between -90 and 90°.
       *[other] The value entered for { $quantity } ({ $value }) is outside the accepted physical bounds.
    }
event-aim-unavailable = Aimed shots are not available here: the simulation sandbox is missing.
event-aim-failed = The aimed shot does not reach its target: { $reason }

event-requires-n-body = This command needs the N-body simulation: set the region of body { $object } back to N-body.
event-visitor-too-slow = Too slow: the object would stay bound to the Sun. Minimum arrival speed: 1 km/s.
event-visitor-impact-expected = Impact expected with { $body }
event-warning-fidelity-non-gravity = Not modelled: planets, non-gravitational force, contacts.
event-visitor-not-modelled = Not modelled: planets, contacts.
event-report-impact = Impact report
event-report-spawn = Body creation report
event-report-system = System report
event-report-tidal = Tidal limit warning
event-report-disruption = Body disruption
event-warning-disruption-dispersal = Debris cluster. Dispersal not computed.
event-warning-disruption-two-clusters = Fast flyby: two clusters, one bound, one escaped. Approximate speeds.
event-warning-disruption-off-model = off-model — The model does not predict this event
event-report-massive = Massive body change report
event-report-set-fidelity = Fidelity change report

event-warning-star-mass-range = Star mass outside the domain of the Eker et al. (2018) stellar relations, 0.179 to 31 M☉: values are extrapolated and therefore speculative.
event-warning-nonstellar-giant = Non-stellar body of more than 0.179 M☉: the constant-density radius has no physical basis and no compact-object model exists.
event-warning-radius-below-schwarzschild = Radius below the Schwarzschild radius (2 GM / c²): outside the validity domain of Newtonian gravity with 1PN terms.
event-warning-1pn-terms-omitted = A mass exceeds 1% of the primary's: the post-Newtonian (1PN) terms between massive bodies are omitted and are no longer negligible.
event-warning-1pn-out-of-domain = GM/(c² r) or v²/c² exceeds 10⁻³: outside the validity domain of the 1PN correction.
event-warning-test-mass-accuracy = The central body of the region now has a GM more than twice the Sun's: the stated accuracy for test masses (asteroids, comets) is no longer guaranteed; they are still simulated.
event-warning-fidelity-not-modelled = This region is no longer simulated as N-body (Kepler conic or frozen state): the interactions between its bodies are not modelled. The accumulated error remains after returning to N-body.
