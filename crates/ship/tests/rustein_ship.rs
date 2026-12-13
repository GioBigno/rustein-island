//! Integration tests for `RusteinShip` (issue #13): whole games against the stub Admiralty in
//! `common`.

mod common;

use std::collections::BTreeMap;

use common::{EAST, Ending, Scenario, TREASURE, WEST, all_rivals, lying_letters, play, two_islands};

/// Checks that `scenario` was won cleanly: Treasure declared once, nothing refused.
fn assert_won(scenario: &Scenario) {
    let report = play(scenario);

    assert!(matches!(report.ending, Ending::Won(_)), "{report:?}");
    assert_eq!(report.declared, vec![TREASURE], "{report:?}");
    assert_eq!(report.rejected, Vec::new(), "{report:?}");
}

#[test]
fn visits_both_islands_narrows_to_the_treasure_and_wins() {
    let report = play(&two_islands());

    assert!(matches!(report.ending, Ending::Won(_)), "{report:?}");
    assert!(report.moored.contains(&EAST), "{report:?}");
    assert!(report.moored.contains(&WEST), "{report:?}");
    assert_eq!(report.declared, vec![TREASURE], "{report:?}");
    assert_eq!(report.rejected, Vec::new(), "{report:?}");
}

#[test]
fn wins_when_every_rival_ignores_it() {
    assert_won(&Scenario {
        rivals: all_rivals(),
        ..two_islands()
    });
}

#[test]
fn islands_without_clues_end_cleanly_at_the_round_cap() {
    let scenario = Scenario {
        params: common::params().with_round_cap(40),
        clues: BTreeMap::new(),
        rivals: all_rivals(),
        ..two_islands()
    };

    let report = play(&scenario);

    assert_eq!(report.ending, Ending::RoundCap, "{report:?}");
    assert_eq!(report.declared, Vec::new(), "{report:?}");
}

#[test]
fn wins_when_flooded_with_lying_letters() {
    let mut scenario = Scenario {
        rivals: all_rivals(),
        ..two_islands()
    };
    scenario.inbox = lying_letters(&scenario, 50);

    assert_won(&scenario);
}

#[test]
fn wins_with_non_default_params() {
    assert_won(&Scenario {
        params: common::params()
            .with_hull_strength(9)
            .with_round_cap(80)
            .with_round_deadline_ms(150)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_bombard_damage(3),
        ..two_islands()
    });
}

#[test]
fn stops_cleanly_at_a_tiny_round_cap() {
    let report = play(&Scenario {
        params: common::params().with_round_cap(2),
        ..two_islands()
    });

    assert_eq!(report.ending, Ending::RoundCap, "{report:?}");
}
