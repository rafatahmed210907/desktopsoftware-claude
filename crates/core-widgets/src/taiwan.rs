// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The cities and counties of Taiwan by their Chinese names. Open-Meteo finds
//! them in English only: in Chinese it finds nothing, or a namesake elsewhere.

use crate::towns::Town;

/// Each city and county, other names it is looked for by, and where its
/// weather is: for a county, that of its seat. Places from GeoNames.
#[rustfmt::skip]
const PLACES: [(&str, &[&str], f64, f64); 22] = [
    ("台北市", &[], 25.05306, 121.52639),
    ("新北市", &["板橋"], 25.01427, 121.46719),
    ("桃園市", &[], 24.99368, 121.29696),
    ("台中市", &[], 24.1469, 120.6839),
    ("台南市", &[], 22.99259, 120.20507),
    ("高雄市", &[], 22.61626, 120.31333),
    ("基隆市", &[], 25.13089, 121.74094),
    ("新竹市", &[], 24.80361, 120.96861),
    ("新竹縣", &["竹北", "竹北市"], 24.83833, 121.00778),
    ("苗栗縣", &["苗栗市"], 24.56427, 120.82367),
    ("彰化縣", &["彰化市"], 24.07327, 120.56276),
    ("南投縣", &["南投市"], 23.91566, 120.66387),
    ("雲林縣", &["斗六", "斗六市"], 23.70944, 120.54333),
    ("嘉義市", &[], 23.47917, 120.44889),
    ("嘉義縣", &["太保", "太保市"], 23.45944, 120.33222),
    ("屏東縣", &["屏東市"], 22.67135, 120.48814),
    ("宜蘭縣", &["宜蘭市"], 24.757, 121.753),
    ("花蓮縣", &["花蓮市"], 23.97694, 121.60444),
    ("台東縣", &["台東市"], 22.75991, 121.14457),
    ("澎湖縣", &["馬公", "馬公市"], 23.5654, 119.58627),
    ("金門縣", &["金城"], 24.43415, 118.31712),
    ("連江縣", &["馬祖", "南竿"], 26.15039, 119.93284),
];

/// One way of writing: 臺 is 台, and simplified characters are traditional ones.
fn plain(name: &str) -> String {
    let same = |c| match c {
        '臺' => '台',
        '县' => '縣',
        '东' => '東',
        '园' => '園',
        '云' => '雲',
        '义' => '義',
        '兰' => '蘭',
        '莲' => '蓮',
        '马' => '馬',
        '门' => '門',
        '连' => '連',
        '桥' => '橋',
        other => other,
    };
    name.chars().map(same).collect()
}

/// The places of that name, with or without 市 and 縣 at its end. Both
/// Hsinchu and both Chiayi, a city and a county each, go by one short name.
pub fn find(name: &str) -> Vec<Town> {
    let name = plain(name.trim());
    PLACES
        .iter()
        .filter(|(full, others, ..)| {
            *full == name
                || full.strip_suffix(['市', '縣']) == Some(name.as_str())
                || others.contains(&name.as_str())
        })
        .map(|&(full, _, lat, lon)| Town {
            name: full.to_owned(),
            region: "台灣".to_owned(),
            lat,
            lon,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(typed: &str) -> Vec<String> {
        find(typed).into_iter().map(|town| town.name).collect()
    }

    #[test]
    fn knows_a_city_however_it_is_written() {
        for typed in ["台北", "臺北", "台北市", "臺北市", " 台北 "] {
            assert_eq!(names(typed), ["台北市"], "{typed}");
        }
        for typed in ["花蓮", "花蓮縣", "花蓮市", "花莲"] {
            assert_eq!(names(typed), ["花蓮縣"], "{typed}");
        }
        assert_eq!(names("馬祖"), ["連江縣"]);
    }

    #[test]
    fn offers_the_city_and_the_county_of_one_name() {
        assert_eq!(names("新竹"), ["新竹市", "新竹縣"]);
        assert_eq!(names("嘉義"), ["嘉義市", "嘉義縣"]);
        assert_eq!(names("新竹市"), ["新竹市"]);
    }

    #[test]
    fn leaves_all_other_names_to_the_search() {
        for typed in ["", "市", "台", "北京", "Taipei", "東京"] {
            assert!(find(typed).is_empty(), "{typed}");
        }
    }

    #[test]
    fn every_place_is_in_taiwan_and_written_in_one_way() {
        for (full, others, lat, lon) in PLACES {
            assert!((21.8..26.5).contains(&lat), "{full}");
            assert!((118.0..122.1).contains(&lon), "{full}");
            for name in others.iter().chain([&full]) {
                assert_eq!(plain(name), *name);
            }
        }
    }
}
