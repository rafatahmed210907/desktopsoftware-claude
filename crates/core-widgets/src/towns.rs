// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Finds the town the weather is for, with the public search of Open-Meteo.
//! Only what the user types there is sent, and only when they search. The
//! Chinese names of Taiwan's cities and counties are known here (`taiwan.rs`).

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::WidgetError;

const SEARCH: &str = "https://geocoding-api.open-meteo.com/v1/search";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Town {
    pub name: String,
    /// The part of the country and the country, to tell namesakes apart.
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

fn parse(answer: &Value) -> Vec<Town> {
    let results = answer.get("results").and_then(Value::as_array);
    let town = |entry: &Value| {
        let text = |key| entry.get(key).and_then(Value::as_str);
        let region: Vec<&str> = ["admin1", "country"].into_iter().filter_map(text).collect();
        Some(Town {
            name: text("name")?.to_owned(),
            region: region.join(", "),
            lat: entry.get("latitude")?.as_f64()?,
            lon: entry.get("longitude")?.as_f64()?,
        })
    };
    results.into_iter().flatten().filter_map(town).collect()
}

/// Towns of that name, the largest first.
pub fn find(name: &str) -> Result<Vec<Town>, WidgetError> {
    let name = name.trim();
    if name.chars().count() < 2 || name.chars().count() > 80 {
        return Ok(Vec::new());
    }
    let known = crate::taiwan::find(name);
    if !known.is_empty() {
        return Ok(known);
    }
    let failed = |_: reqwest::Error| {
        WidgetError::Settings("couldn't reach Open-Meteo to look for that town".to_owned())
    };
    let client = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .https_only(true)
        .build()
        .map_err(failed)?;
    let answer = client
        .get(SEARCH)
        .query(&[("name", name), ("count", "8"), ("language", "en")])
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .and_then(reqwest::blocking::Response::json)
        .map_err(failed)?;
    Ok(parse(&answer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_answer_and_skips_what_is_incomplete() {
        let answer = json!({"results": [
            {"name": "Dhaka", "latitude": 23.71, "longitude": 90.41, "admin1": "Dhaka Division", "country": "Bangladesh"},
            {"name": "Nowhere"},
            {"name": "Dhaka", "latitude": 1.0, "longitude": 2.0},
        ]});
        let towns = parse(&answer);
        assert_eq!(towns.len(), 2);
        assert_eq!(towns[0].region, "Dhaka Division, Bangladesh");
        assert_eq!(towns[1].region, "");
        assert!(parse(&json!({})).is_empty(), "no town of that name");
    }

    #[test]
    fn asks_nobody_about_a_single_letter() {
        assert!(find(" a ").unwrap().is_empty());
    }

    #[test]
    fn finds_taiwan_by_its_chinese_names() {
        let towns = find("高雄").unwrap();
        assert_eq!(towns.len(), 1);
        assert_eq!(towns[0].name, "高雄市");
    }
}
