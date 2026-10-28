# English error messages produced by `pandora-data` (`message_key` / `message_args`). Owner: lot P2.
data-root-not-found = The data folder was not found (it must contain data/sources.json).
data-io = The data file "{ $path }" could not be read: { $message }
data-schema = The data file "{ $path }" is invalid: { $message }
data-out-of-range = The date ({ $t_tdb_s } s TDB) is outside the available data range (1976-01-01 to 2076-12-31 TDB).
data-missing-source = The data file "{ $path }" cites no source, or a source that is not listed in data/sources.json.
data-digest-mismatch = The data file "{ $path }" does not match its index (SHA-256 { $actual } instead of { $expected }): mixed sets or altered file.
data-testmasses-sample-fallback = Full test-mass set missing ({ $path }): falling back to the reduced sample. Results are not representative: generate the full set with tools/data.
