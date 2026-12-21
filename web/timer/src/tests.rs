use crate::state::{Mode, Status, Timer, Update};
use serde_json::json;

fn reload(timer: &Timer, now: u64) -> Timer {
    Timer::restore(&serde_json::to_string(timer).unwrap(), now)
}

#[test]
fn clock_links_accept_only_exact_mode_names() {
    for mode in [Mode::Countdown, Mode::Stopwatch, Mode::Precision] {
        assert_eq!(Mode::from_hash(&format!("#{}", mode.name())), Some(mode));
    }
    for hash in [
        "",
        "#",
        "precision",
        "#focus",
        "#constructor",
        "#stopwatch-old",
        "#Precision",
    ] {
        assert_eq!(Mode::from_hash(hash), None);
    }
}

#[test]
fn three_independent_dials_share_the_original_storage_shape() {
    let mut timer = Timer::default();
    timer.toggle(1000);
    timer.mode = Mode::Stopwatch;
    timer.toggle(1234);
    timer.mode = Mode::Precision;
    timer.toggle(1678);
    assert_eq!(timer.time(2000), 322);
    assert_eq!(
        serde_json::to_value(timer).unwrap(),
        json!({
            "mode": "precision",
            "countdown": {"status":"running","customSeconds":1500,"remainingMs":1500000,"endsAt":1501000},
            "stopwatch": {"status":"running","elapsedMs":0,"startedAt":1234},
            "precision": {"status":"running","elapsedMs":0,"startedAt":1678}
        })
    );
    timer.reset();
    timer.mode = Mode::Stopwatch;
    assert_eq!(timer.time(2000), 766);
    timer.reset();
    timer.mode = Mode::Countdown;
    assert_eq!(timer.time(2000), 1_499_000);
    timer.reset();
    assert_eq!(timer, Timer::default());
}

#[test]
fn elapsed_milliseconds_survive_pauses_and_reloads() {
    for mode in [Mode::Stopwatch, Mode::Precision] {
        let mut timer = Timer {
            mode,
            ..Timer::default()
        };
        timer.toggle(1000);
        timer.toggle(1397);
        timer = reload(&timer, 50_000);
        assert_eq!(timer.time(50_000), 397);
        timer.toggle(50_000);
        timer = reload(&timer, 150_000);
        assert_eq!(timer.time(150_000), 100_397);
        timer.toggle(150_003);
        assert_eq!(timer.time(900_000), 100_400);
    }
}

#[test]
fn countdown_resumes_from_fractional_pause_and_stops_on_deadline() {
    let mut timer = Timer::default();
    timer.toggle(50_000);
    timer.toggle(54_125);
    timer = reload(&timer, 1_000_000);
    assert_eq!(timer.time(1_200_000), 1_495_875);
    timer.toggle(1_200_000);
    assert_eq!(timer.time(1_201_999), 1_493_876);
    let end = timer.countdown.ends_at.unwrap();
    assert_eq!(reload(&timer, end).countdown.status, Status::Finished);
    timer.toggle(end);
    assert_eq!(timer.countdown.status, Status::Finished);
    assert_eq!(timer.time(end), 0);
    timer.toggle(end + 1);
    assert_eq!(timer.time(end + 1), 1_500_000);
}

#[test]
fn background_completion_fires_once_and_leaves_visible_watch_running() {
    let mut timer = Timer::default();
    timer.set_duration(0, 4).unwrap();
    timer.toggle(1000);
    timer.mode = Mode::Stopwatch;
    timer.toggle(1200);
    assert_eq!(timer.tick(3123), None);
    assert_eq!(timer.next_update(3123, true), Some(Update::Delay(1877)));
    assert_eq!(timer.next_update(4900, false), Some(Update::Delay(100)));
    assert_eq!(timer.tick(5200), Some(200));
    assert_eq!(timer.tick(5201), None);
    assert_eq!(timer.countdown.ends_at, None);
    assert_eq!(timer.next_update(5201, true), None);
    assert_eq!(timer.time(5201), 4001);
}

#[test]
fn visible_dials_align_ticks_to_digits_and_hidden_precision_needs_no_frames() {
    let mut timer = Timer::default();
    assert_eq!(timer.next_update(1, false), None);
    timer.toggle(1000);
    assert_eq!(timer.next_update(1000, false), Some(Update::Delay(1000)));
    assert_eq!(timer.next_update(1299, false), Some(Update::Delay(701)));
    timer.mode = Mode::Precision;
    timer.toggle(1500);
    assert_eq!(timer.next_update(1599, false), Some(Update::Frame));
    assert_eq!(
        timer.next_update(1599, true),
        Some(Update::Delay(1_499_401))
    );
    timer.tick(1_501_000);
    assert_eq!(timer.next_update(1_501_001, true), None);
    assert_eq!(timer.next_update(1_501_001, false), Some(Update::Frame));
}

#[test]
fn invalid_drafts_keep_the_last_valid_duration() {
    let mut timer = Timer::default();
    timer.set_duration(0, 1).unwrap();
    for (m, s) in [(0, 0), (0, 60), (25, 99), (100, 0)] {
        assert!(timer.set_duration(m, s).is_err());
        assert_eq!(timer.time(1), 1000);
    }
    timer.set_duration(99, 59).unwrap();
    assert_eq!(reload(&timer, 0), timer);
    assert_eq!(timer.time(0), 5_999_000);
}

#[test]
fn remaining_rounds_up_elapsed_rounds_down_and_long_runs_include_hours() {
    assert_eq!(Mode::Countdown.readout(1), "00:01");
    assert_eq!(Mode::Countdown.readout(5_999_000), "99:59");
    assert_eq!(Mode::Precision.readout(999), "00:00");
    assert_eq!(Mode::Stopwatch.readout(3_599_999), "59:59");
    assert_eq!(Mode::Precision.readout(3_600_000), "01:00:00");
    assert_eq!(Mode::Stopwatch.readout(360_061_000), "100:01:01");
}

#[test]
fn flat_legacy_presets_and_custom_deadlines_migrate() {
    let timer = Timer::restore(
        r#"{"mode":"focus","customSeconds":300,"status":"running","remainingMs":1500000,"endsAt":1501000}"#,
        2000,
    );
    assert_eq!(timer.time(2000), 1_499_000);
    let mut long = Timer::restore(
        r#"{"mode":"long","status":"paused","remainingMs":45123}"#,
        2000,
    );
    assert_eq!(long.time(3000), 45_123);
    long.reset();
    assert_eq!(long.time(3000), 900_000);
    let short = Timer::restore(r#"{"mode":"short","status":"idle"}"#, 2000);
    assert_eq!(short.time(3000), 300_000);
    let custom = Timer::restore(
        r#"{"mode":"countdown","customSeconds":15,"status":"running","remainingMs":15000,"endsAt":15000}"#,
        15_000,
    );
    assert_eq!(custom.countdown.status, Status::Finished);
}

#[test]
fn malformed_storage_recovers_each_clock_separately() {
    for raw in [
        "",
        "{",
        "null",
        "42",
        "[]",
        "{}",
        r#"{"mode":"constructor"}"#,
    ] {
        assert_eq!(Timer::restore(raw, 1), Timer::default());
    }
    let mut saved = json!({
        "mode": "precision",
        "countdown": {"status":"running","customSeconds":10,"remainingMs":10001,"endsAt":10020},
        "stopwatch": {"status":"running","elapsedMs":4,"startedAt":null},
        "precision": {"status":"paused","elapsedMs":1234}
    });
    for ms in [
        json!(10_001),
        json!(-1),
        json!(0),
        json!(0.1),
        json!("5"),
        json!(9_007_199_254_740_992_u64),
    ] {
        saved["countdown"]["remainingMs"] = ms;
        let timer = Timer::restore(&saved.to_string(), 5);
        assert_eq!(timer.countdown, Timer::default().countdown);
        assert_eq!(timer.stopwatch, Timer::default().stopwatch);
        assert_eq!(timer.time(5), 1234);
    }
}

#[test]
fn clock_rollback_cannot_extend_a_session_or_create_negative_elapsed_time() {
    let mut timer = Timer::default();
    timer.toggle(1000);
    timer.mode = Mode::Stopwatch;
    timer.toggle(2000);
    timer = reload(&timer, 1);
    assert_eq!(timer.time(1), 0);
    assert_eq!(timer.time(2), 1);
    timer.mode = Mode::Countdown;
    assert_eq!(timer.time(1), 1_500_000);
    assert_eq!(timer.time(2), 1_499_999);
}

#[test]
fn flat_custom_saves_and_nested_dials_agree_at_the_duration_limit() {
    let flat = Timer::restore(
        r#"{"mode":"countdown","countdown":null,"status":"paused","customSeconds":5999,"remainingMs":5999000}"#,
        5,
    );
    let nested = Timer::restore(
        r#"{"mode":"countdown","countdown":{"status":"paused","customSeconds":5999,"remainingMs":5999000}}"#,
        5,
    );
    assert_eq!(flat, nested);
    assert_eq!(flat.time(8), 5_999_000);
    assert_eq!(flat.countdown.status, Status::Paused);
}

#[test]
fn running_watches_saturate_at_the_last_safe_integer_and_ignore_a_broken_deadline() {
    let limit = (1_u64 << 53) - 1;
    let saved = json!({
        "mode": "stopwatch",
        "countdown": {"status":"running","customSeconds":5,"remainingMs":5000},
        "stopwatch": {"status":"running","elapsedMs":limit - 3,"startedAt":10},
        "precision": {"status":"paused","elapsedMs":limit + 1}
    });
    let mut timer = Timer::restore(&saved.to_string(), 11);
    assert_eq!(timer.countdown, Timer::default().countdown);
    assert_eq!(timer.precision, Timer::default().precision);
    assert_eq!(timer.time(12), limit - 1);
    assert_eq!(timer.time(14), limit);
    timer.toggle(100);
    assert_eq!(reload(&timer, 100).time(101), limit);
}
