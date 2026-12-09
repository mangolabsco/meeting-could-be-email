//! Pins the exact JSON the frontend receives, produced by the real `Service` from a
//! deterministic seed file. The frontend tests render the real components from the same
//! golden file (`src/test/fixtures/contract.json`), so a DTO change on either side fails
//! a test instead of silently breaking the UI.
//!
//! To regenerate after an intentional change: `UPDATE_FIXTURES=1 cargo test -p meeting-core --test ui_contract`

use std::fs;
use std::path::Path;

use meeting_core::{Data, MemoryStore, Service, Uuid};
use serde_json::{Value, json};

const SEED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/seed.json");
const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/test/fixtures/contract.json"
);

// Seed start time and "now": ten days after the first meeting began.
const T: i64 = 1_796_000_000_000;
const NOW: i64 = T + 10 * 86_400_000;

fn id(suffix: &str) -> Uuid {
    Uuid::parse_str(&format!("00000000-0000-0000-0000-0000000000{suffix}")).unwrap()
}

fn payloads() -> Value {
    let seed: Data = serde_json::from_str(&fs::read_to_string(SEED).unwrap()).unwrap();
    // Service::load restores the "left running" meeting as paused, like a real relaunch.
    let service = Service::load(Box::new(MemoryStore::with(seed)));

    json!({
        "now": NOW,
        "grades": service.list_grades(),
        "homeSummary": service.home_summary(NOW),
        "finishedMeeting": service.get_meeting(id("a1"), NOW).unwrap(),
        "activeMeeting": service.active_meeting(NOW),
        "activeTotals": service.active_totals(NOW),
    })
}

#[test]
fn frontend_payloads_match_the_golden_file() {
    let actual = payloads();

    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        fs::create_dir_all(Path::new(GOLDEN).parent().unwrap()).unwrap();
        fs::write(
            GOLDEN,
            serde_json::to_string_pretty(&actual).unwrap() + "\n",
        )
        .unwrap();
    }

    let golden: Value = serde_json::from_str(&fs::read_to_string(GOLDEN).unwrap_or_else(|e| {
        panic!("missing golden file {GOLDEN}: {e}. Run with UPDATE_FIXTURES=1 to create it.")
    }))
    .unwrap();
    assert_eq!(
        actual, golden,
        "frontend payloads changed; if intended, regenerate with UPDATE_FIXTURES=1"
    );
}

#[test]
fn seeded_numbers_are_what_a_hand_calculation_gives() {
    let p = payloads();

    // Weekly status sync: 5 Junior + 2 Senior = $540/h.
    //   0:00-20:41 at $540/h = $186.15, 20:41-35:00 with an Exec ($840/h) = $200.43,
    //   35:00-50:00 at $540/h = $135.00  ->  $521.58 in 50 minutes.
    assert_eq!(p["finishedMeeting"]["costCents"], 52_158);
    assert_eq!(p["finishedMeeting"]["elapsedMs"], 50 * 60_000);

    // Roadmap review: 3 Junior + 1 Senior = $300/h for 30 minutes = $150.00.
    let finished = p["homeSummary"]["finished"].as_array().unwrap();
    assert_eq!(finished[0]["name"], "Roadmap review", "newest first");
    assert_eq!(finished[0]["costCents"], 15_000);

    assert_eq!(p["homeSummary"]["totalCostCents"], 52_158 + 15_000);
    assert_eq!(p["homeSummary"]["totalElapsedMs"], 80 * 60_000);

    // Left running: 4 Junior ($240/h) for 7 minutes = $28.00, then paused on restore.
    assert_eq!(p["activeMeeting"]["status"], "paused");
    assert_eq!(p["activeMeeting"]["costCents"], 2_800);
    assert_eq!(p["activeMeeting"]["elapsedMs"], 7 * 60_000);
    assert_eq!(p["activeMeeting"]["burnCentsPerHour"], 4 * 6_000 + 12_000);
    assert_eq!(p["activeTotals"]["costCents"], 2_800);
}
