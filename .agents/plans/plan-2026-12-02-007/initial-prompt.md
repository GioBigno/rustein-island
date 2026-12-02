Fai le modifiche che hai proposto tenendo conto di questo:
neighbors_is_empty_when_the_round_would_overflow usa Round::MAX, e successors chiamerebbe wind_at(SEED, Round::MAX). Non so se wind_at regge un round così alto
