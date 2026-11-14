# English messages for time errors (`TimeError`). Owner: lots P4 and U2a.
time-invalid-date = { $reason ->
    [year] This date does not exist: the year is not valid.
    [month] This date does not exist: the month is not valid.
    [day] This date does not exist: the day is not valid.
    [hour] This date does not exist: the hour is not valid.
    [minute] This date does not exist: the minute is not valid.
    [second] This date does not exist: the second is not valid.
    [leap-second] This date does not exist: there is no leap second on that day.
    [not-finite] This date does not exist: the instant is not a finite number.
   *[other] This date does not exist ({ $reason }).
}
time-before-leap-table = Dates before 1972 are not supported (year { $year }): UTC has no leap-second table before then.
time-invalid-warp = The time speed { $s_per_s } s/s is outside the allowed range ({ $min_s_per_s } to { $max_s_per_s } s/s).
