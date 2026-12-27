# English messages for `pandora-world` (errors, refusals, notices). Owner: lots P7 and U2a.
world-out-of-range = The requested time ({ $t_tdb_s }) is outside the range the simulation can reach.
world-channel = The simulation thread is no longer reachable.
world-advance-in-progress = Advancing: command available on arrival, or after "Stop here".
world-advance-not-future = Cannot advance to { $t_tdb_s }: the game is already at { $present_tdb_s }.
world-advance-stopped = Advance stopped. The game is at { $t_tdb_s }.
world-advance-inside = This date is inside an advance of more than 100 years: it was not kept. Return to the start of the advance, or run a shorter one?
world-advance-erased = Advance to { $t_tdb_s } removed. Your other events remain scheduled.
world-rewind-before-anchor = Cannot go back to { $t_tdb_s }: the saved history only starts at { $anchor_tdb_s }.
world-rewind-to-future = Cannot rewind to { $t_tdb_s }: it is after the current time ({ $time_tdb_s }). Let the clock run or jump instead.
world-jump-with-test-masses = The date cannot be changed by a jump: this world contains test masses that cannot be recreated.
world-jump-drops-runtime-objects = A jump to { $target_tdb_s } restarts from the ephemerides and would lose { $applied_events } applied events, { $pending_events } pending events, { $runtime_objects } created objects{ $created_regions ->
    [0] { "" }
   *[other] , along with the created isolated systems ({ $created_regions })
}. Confirm to continue.
world-jump-changes-dropped = The jump to { $target_tdb_s } restarted from the ephemerides: { $applied_events } applied events, { $pending_events } pending events and { $runtime_objects } created objects{ $created_regions ->
    [0] { "" }
   *[other] , along with the created isolated systems ({ $created_regions }),
} were lost.
world-event-not-found = Event { $event } does not exist.
world-event-not-cancellable = Event { $event } was caused by the simulation and cannot be cancelled: cancel the event that caused it.
world-event-before-anchor = The event at { $epoch_tdb_s } is before the start of the saved history ({ $anchor_tdb_s }).
world-impact-failed = The impact caused by event { $event } could not be applied and the bodies overlap: the simulation stops.
world-simulation-event-imported = Event { $event } is a consequence computed by the simulation and cannot be imported: it is detected again when the scenario runs.
world-event-removes-primary = Object { $object } is the primary of its region and cannot be removed here.
world-event-removes-last-massive = Object { $object } is the last massive body of its region and cannot be removed.
world-fidelity-unknown-region = Region { $region } does not exist.
world-fidelity-unchanged = Region { $region } is already at level { $level }.
world-fidelity-not-alone = A fidelity change must be the only change of its event.
world-fidelity-no-primary = Region { $region } has no primary: it cannot become analytic.
world-fidelity-unbound-orbit = The orbit of object { $object } around the primary is not bound: the region cannot become analytic.
world-fidelity-no-massive-body = Region { $region } has no massive body: it cannot become N-body.
world-fidelity-static-object = Object { $object } is static: the region cannot become N-body.
world-fidelity-primary-not-first = The primary { $object } is not the first object of its region: the region cannot become N-body.
world-scenario-unsupported = This world cannot be exported as a scenario: it was not built from the data files.
world-scenario-mismatch = The scenario file describes something this world cannot reproduce ({ $what }).
world-events-unavailable = This world has no event registries.
world-replay-stopped = The recomputation was stopped: the world is back to its state before it.
world-event-massive-unsupported = Event { $event } on a massive body is not supported yet and was skipped.
world-event-before-present = The event at { $epoch_tdb_s } is before the displayed date ({ $present_tdb_s }): it cannot change the past.
world-publish-object-omitted = Object { $object } is not shown: its position cannot be read ({ $cause }).
world-publish-failed = No object could be shown at the requested time ({ $cause }): the last state is displayed.
world-command-unavailable = This command is not available yet in this version.
world-event-historical = Event { $event } predates the loaded game: it stays visible but can no longer be cancelled.
world-save-mismatch = The game is inconsistent with this world ({ $what }).
world-save-provenance = The provenance of object { $object } is incomplete or does not refer to any event of the game.
world-save-simulation-event = The game contains event { $event }, produced by the simulation after the saved date: it is refused.
world-save-halted = The simulation is stopped on an error: the game cannot be saved.
world-too-many-regions = At most { $max } isolated systems can be created.
