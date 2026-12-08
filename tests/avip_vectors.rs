use andromeda_substreams_horizon::avip::spec::{evaluate, Config, EntropyStatus, Event};
use serde_json::Value;

fn parse_event(value: &Value) -> Event {
    Event {
        id: value["id"].as_str().unwrap().to_string(),
        timestamp: value["timestamp"].as_f64().unwrap(),
        dimension: value["dimension"].as_str().unwrap().to_string(),
        weight: value["weight"].as_f64().unwrap(),
        confidence: value["confidence"].as_f64().unwrap(),
        valence: value["valence"].as_i64().unwrap() as i8,
    }
}

fn parse_config(value: Option<&Value>) -> Config {
    let mut config = Config::default();
    let Some(value) = value else {
        return config;
    };
    if let Some(v) = value.get("lambda_pos").and_then(Value::as_f64) {
        config.lambda_pos = v;
    }
    if let Some(v) = value.get("lambda_neg").and_then(Value::as_f64) {
        config.lambda_neg = v;
    }
    if let Some(v) = value.get("max_age_days").and_then(Value::as_f64) {
        config.max_age_days = v;
    }
    if let Some(v) = value.get("saturation_k").and_then(Value::as_f64) {
        config.saturation_k = v;
    }
    if let Some(v) = value.get("penalty_mu").and_then(Value::as_f64) {
        config.penalty_mu = v;
    }
    if let Some(v) = value.get("confidence_gamma").and_then(Value::as_f64) {
        config.confidence_gamma = v;
    }
    if let Some(v) = value.get("entropy_bins").and_then(Value::as_u64) {
        config.entropy_bins = v as usize;
    }
    if let Some(v) = value.get("min_events_for_entropy").and_then(Value::as_u64) {
        config.min_events_for_entropy = v as usize;
    }
    config
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "actual={actual} expected={expected}"
    );
}

#[test]
fn rust_reference_matches_vectors() {
    let vectors: Value = serde_json::from_str(include_str!("fixtures/avip-v1.json")).unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let expected = &case["expected"];
        let events: Vec<Event> = input["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(parse_event)
            .collect();
        let config = parse_config(input.get("config"));
        let evaluation_time = input["evaluation_time"].as_f64().unwrap();
        let got = evaluate(evaluation_time, &events, &config).unwrap();

        assert_close(got.score, expected["score"].as_f64().unwrap());
        assert_close(got.base_score, expected["base_score"].as_f64().unwrap());
        assert_close(
            got.behavioral_confidence,
            expected["behavioral_confidence"].as_f64().unwrap(),
        );
        assert_eq!(
            got.entropy_status,
            if expected["entropy_status"] == "ok" {
                EntropyStatus::Ok
            } else {
                EntropyStatus::Insufficient
            },
            "{name}"
        );
        let dims = expected["dimensions"].as_object().unwrap();
        for (dimension, values) in dims {
            assert_close(
                got.dimensions[dimension].score,
                values["score"].as_f64().unwrap(),
            );
        }
    }
}

#[test]
fn rust_reference_rejects_future_events() {
    let config = Config::default();
    let events = vec![Event {
        id: "future".to_string(),
        timestamp: 101.0,
        dimension: "technical".to_string(),
        weight: 1.0,
        confidence: 1.0,
        valence: 1,
    }];
    assert!(evaluate(100.0, &events, &config).is_err());
}
