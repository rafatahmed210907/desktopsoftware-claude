// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Pictures of the real widgets for the pages of this app.
//!
//! Smooth can paint its views into files without opening a window
//! (`--render layers`): each widget on a transparent ground, with its place,
//! corner radius and colours in `layers.json`. The data in them is sample
//! data that comes with Smooth.

use std::collections::BTreeMap;
use std::path::Path;

use core_system::user_process;
use serde::Serialize;
use serde_json::Value as Json;

use crate::WidgetError;

const VIEWS: &[&str] = &[
    "bar",
    "home",
    "day",
    "notes",
    "month",
    "start",
    "quick",
    "clips",
    "weather",
    "sound",
    "widget-cpu",
    "widget-memory",
    "widget-disk",
    "widget-taskmanager",
    "widget-batteries",
    "widget-voice",
    "widget-music",
    "widget-search",
    "widget-downloads",
    "widget-downloads-many",
    "widget-steam",
    "widget-phone",
    "note",
    // The motion island, each as one picture, in black and as glass.
    "notch-small-two",
    "notch-small-two:glass",
    "notch-small-four",
    "notch-small-four:glass",
    "notch-small-download",
    "notch-small-download:glass",
    "notch-two",
    "notch-two:glass",
    "notch-four",
    "notch-four:glass",
    "notch-open-music",
    "notch-open-music:glass",
    "notch-open-day",
    "notch-open-day:glass",
    "notch-call",
    "notch-call:glass",
    "notch-grown",
    "notch-grown:glass",
    "notch-download",
    "notch-download:glass",
    "notch-battery",
    "notch-battery:glass",
];
/// Sharp on high-DPI screens, and still under a megabyte in all.
const SCALE: &str = "scale=1.5";
const TIME_MS: u32 = 30_000;
/// The largest view is far below this.
const MAX_PICTURE: u64 = 4 * 1024 * 1024;

/// The widgets in one look.
#[derive(Debug, Clone, Serialize)]
pub struct Rendering {
    /// `layers.json` as Smooth wrote it.
    pub layers: Json,
    /// The pictures it names, as PNG bytes.
    #[serde(skip)]
    pub pictures: BTreeMap<String, Vec<u8>>,
}

fn failed(text: impl std::fmt::Display) -> WidgetError {
    WidgetError::Desktop(format!("couldn't draw the widgets: {text}"))
}

/// Runs the program with `args` and waits for it.
fn run(exe: &Path, args: &[&str]) -> Result<(), WidgetError> {
    match user_process::spawn(exe, args)
        .map_err(failed)?
        .wait(TIME_MS)
    {
        Some(0) => Ok(()),
        Some(code) => Err(failed(format!("Smooth ended with {code}"))),
        None => Err(failed("it took too long")),
    }
}

fn hex_of<'a>(look: &Look<'a>) -> Result<&'a str, WidgetError> {
    look.accent
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| failed("invalid accent colour"))
}

/// The argument for how the time is written.
fn clock_of(look: &Look) -> Result<&'static str, WidgetError> {
    match look.clock {
        "auto" => Ok("clock=auto"),
        "h24" => Ok("clock=h24"),
        "h12" => Ok("clock=h12"),
        _ => Err(failed("invalid clock")),
    }
}

/// Paints single cards of the desktop. Each is a card as in the options, with
/// `light` for the colour of the text where it has no ground. The layers are a
/// list in the same order.
pub(crate) fn render_cards(
    exe: &Path,
    folder: &Path,
    look: Look,
    cards: &[Json],
) -> Result<Rendering, WidgetError> {
    let hex = hex_of(&look)?;
    if crate::cards::too_many(cards) {
        return Err(failed("too many cards"));
    }
    for card in cards {
        let mut plain = card.clone();
        let light = plain.as_object_mut().and_then(|card| card.remove("light"));
        if !light.is_some_and(|light| light.is_boolean()) || !crate::cards::valid(&plain) {
            return Err(failed("invalid card"));
        }
    }
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).map_err(failed)?;
    let list = folder.join("items.json");
    std::fs::write(&list, Json::from(cards.to_vec()).to_string()).map_err(failed)?;
    let text = |path: &Path| {
        path.to_str()
            .map(str::to_owned)
            .ok_or_else(|| failed("unusual folder name"))
    };
    let (folder_text, items) = (text(folder)?, format!("items={}", text(&list)?));
    let accent = format!("accent=#{hex}");
    let mut args = vec!["--render", "cards", &folder_text, &items, &accent, SCALE];
    args.push(clock_of(&look)?);
    if !look.dark {
        args.push("light");
    }
    if !look.battery {
        args.push("desktop");
    }
    run(exe, &args)?;
    let said = std::fs::read_to_string(folder.join("cards.json")).map_err(failed)?;
    let layers: Json = serde_json::from_str(&said).map_err(failed)?;
    let mut pictures = BTreeMap::new();
    for name in layers
        .as_array()
        .filter(|list| list.len() == cards.len())
        .ok_or_else(|| failed("no cards"))?
        .iter()
        .filter_map(|card| card.get("file").and_then(Json::as_str))
    {
        let path = folder.join(plain_name(name)?);
        if path.metadata().map_err(failed)?.len() > MAX_PICTURE {
            return Err(failed("a picture is too large"));
        }
        pictures.insert(name.to_owned(), std::fs::read(path).map_err(failed)?);
    }
    Ok(Rendering { layers, pictures })
}

/// A name with a path in it is refused.
fn plain_name(name: &str) -> Result<&str, WidgetError> {
    let plain = name.ends_with(".png")
        && !name.contains("..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'));
    plain
        .then_some(name)
        .ok_or_else(|| failed("unexpected file name"))
}

/// Every `file` in the layers. Names with a path in them are refused: the
/// folder belongs to the user, and this app may be elevated.
fn picture_names(layers: &Json) -> Result<Vec<&str>, WidgetError> {
    let mut names = Vec::new();
    for layer in layers
        .as_object()
        .ok_or_else(|| failed("no layers"))?
        .values()
    {
        let sprites = layer.get("sprites").and_then(Json::as_array);
        for item in std::iter::once(layer).chain(sprites.into_iter().flatten()) {
            if let Some(name) = item.get("file").and_then(Json::as_str) {
                names.push(plain_name(name)?);
            }
        }
    }
    Ok(names)
}

fn load(folder: &Path) -> Result<Rendering, WidgetError> {
    let text = std::fs::read_to_string(folder.join("layers.json")).map_err(failed)?;
    let layers: Json = serde_json::from_str(&text).map_err(failed)?;
    let mut pictures = BTreeMap::new();
    for name in picture_names(&layers)? {
        let path = folder.join(name);
        if path.metadata().map_err(failed)?.len() > MAX_PICTURE {
            return Err(failed("a picture is too large"));
        }
        pictures.insert(name.to_owned(), std::fs::read(path).map_err(failed)?);
    }
    Ok(Rendering { layers, pictures })
}

/// What the pictures depend on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Look<'a> {
    pub dark: bool,
    /// `#rrggbb`.
    pub accent: &'a str,
    /// Show the battery of the sample data.
    pub battery: bool,
    /// `auto`, `h24` or `h12`, as in the options.
    pub clock: &'a str,
}

/// Paints the widgets with `exe`. The last look stays in `folder`, so opening
/// the page again takes no time.
pub(crate) fn render(exe: &Path, folder: &Path, look: Look) -> Result<Rendering, WidgetError> {
    let hex = hex_of(&look)?;
    // Another program may paint something else, or say more about it.
    let program = std::fs::metadata(exe).map_err(failed)?;
    let since = program.modified().ok();
    let since = since.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    let key = format!(
        "{} {} {} {} {} {}",
        program.len(),
        since.unwrap_or_default().as_secs(),
        look.clock,
        if look.dark { "dark" } else { "light" },
        if look.battery { "battery" } else { "desktop" },
        hex.to_ascii_lowercase()
    );
    let key_file = folder.join("key.txt");
    if std::fs::read_to_string(&key_file).is_ok_and(|text| text == key)
        && let Ok(rendering) = load(folder)
    {
        return Ok(rendering);
    }

    let _ = std::fs::remove_file(&key_file);
    std::fs::create_dir_all(folder).map_err(failed)?;
    let folder_text = folder
        .to_str()
        .ok_or_else(|| failed("unusual folder name"))?;
    let accent = format!("accent=#{hex}");
    let mut args = vec!["--render", "layers", folder_text];
    args.push(clock_of(&look)?);
    args.extend(VIEWS);
    args.extend([accent.as_str(), SCALE]);
    if !look.dark {
        args.push("light");
    }
    if !look.battery {
        args.push("desktop");
    }
    run(exe, &args)?;
    let rendering = load(folder)?;
    let _ = std::fs::write(key_file, key);
    Ok(rendering)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_pictures_of_views_and_sprites() {
        let layers = json!({
            "home": {"file": "1.png", "sprites": []},
            "bar/apps": {"file": "0apps.png", "sprites": [{"file": "0apps-1.png"}]},
            "palette": {"accent": [1, 1, 1, 1]},
        });
        assert_eq!(
            picture_names(&layers).unwrap(),
            ["0apps.png", "0apps-1.png", "1.png"]
        );
    }

    #[test]
    fn refuses_names_that_leave_the_folder() {
        for name in [r"..\secret.png", "C:/x.png", "..png", "a.txt"] {
            assert!(
                picture_names(&json!({"x": {"file": name}})).is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn paints_only_cards_that_make_sense() {
        let missing = Path::new("C:/none/smooth.exe");
        let look = Look {
            dark: true,
            accent: "#8c7bff",
            battery: false,
            clock: "h12",
        };
        let mut card = crate::cards::defaults()[0].clone();
        let refused = |card: &Json| {
            let error = render_cards(
                missing,
                Path::new("C:/none"),
                look,
                std::slice::from_ref(card),
            );
            error.unwrap_err().to_string().contains("invalid card")
        };
        assert!(refused(&card), "it does not say what is behind it");
        card["light"] = json!(true);
        let many = vec![card.clone(); 41];
        let error = render_cards(missing, Path::new("C:/none"), look, &many).unwrap_err();
        assert!(error.to_string().contains("too many"), "{error}");
        card["kind"] = json!("moon");
        assert!(refused(&card));
    }

    #[test]
    fn checks_the_accent_before_it_runs_anything() {
        let missing = Path::new("C:/none/smooth.exe");
        for accent in ["", "red", "#12345", "#12345g", "#8c7bff light"] {
            let look = Look {
                dark: true,
                accent,
                battery: false,
                clock: "h12",
            };
            assert!(render(missing, Path::new("C:/none"), look).is_err());
        }
    }
}
