//! The words of a song and when each line of them is sung.
use crate::search::encode;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Seconds from the start.
    pub at: f64,
    /// Empty while nobody sings.
    pub text: String,
}
/// One recording of a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    /// Utility: as the library has it, such as `Somebody - A Song (Official Video)`.
    pub name: String,
    pub duration: f64,
    pub lines: Arc<[Line]>,
}

/// Seconds in `mm:ss`, `mm:ss.xx` or `mm:ss:xx`.
fn time(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let m: u32 = m.trim().parse().ok()?;
    let s: f64 = rest.trim().replacen(':', ".", 1).parse().ok()?;
    (s.is_finite() && (0.0..60.0).contains(&s)).then_some(m as f64 * 60.0 + s)
}
/// Lines like `[01:02.50] words`, with several times in front if they are sung again.
pub fn parse(lrc: &str) -> Vec<Line> {
    let (mut out, mut offset) = (vec![], 0.0);
    for l in lrc.lines() {
        let (mut rest, mut times) = (l.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(tag) {
                times.push(t);
            } else if let Some(ms) = tag.strip_prefix("offset:").and_then(|o| o.trim().parse::<i32>().ok()) {
                offset = ms as f64 / 1000.0;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        out.extend(times.into_iter().map(|at| Line { at, text: rest.trim().to_string() }));
    }
    // A positive offset means the words come sooner.
    out.iter_mut().for_each(|l| l.at = (l.at - offset).max(0.0));
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Utility: which version of a song that is. The clip often begins later than the song on the album, and is as long all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Album,
    Clip,
    Live,
    /// A remix, a faster one, one without a voice.
    Other,
}
/// What stands behind a title, in brackets or after a dash or a bar, says it.
fn kind(title: &str) -> Kind {
    let low = title.to_lowercase();
    let mut more: Vec<&str> = low.split(['(', '[']).skip(1).map(|p| p.split([')', ']']).next().unwrap_or("")).collect();
    more.extend(low.split(['|', '｜', '•']).skip(1));
    more.extend(low.rsplit_once(" - ").map(|t| t.1));
    let any = |begin: &[&str]| more.iter().flat_map(|m| m.split(|c: char| !c.is_alphanumeric())).any(|w| begin.iter().any(|b| w.starts_with(b)));
    let word = |all: &[&str]| more.iter().flat_map(|m| m.split(|c: char| !c.is_alphanumeric())).any(|w| all.contains(&w));
    if any(&["remix", "sped", "slowed", "nightcore", "instrumental", "karaoke", "acoustic", "cover", "reverb", "mashup"]) {
        Kind::Other
    } else if word(&["live", "concert", "session", "sessions"]) {
        Kind::Live
    } else if any(&["lyric", "audio", "áudio", "visuali"]) {
        // A picture or the words, and the song as it is on the album.
        Kind::Album
    } else if any(&["video", "vídeo", "videoclip", "clip", "mv"]) {
        Kind::Clip
    } else {
        Kind::Album
    }
}

/// The title without what shops and video sites add to it.
fn plain(title: &str) -> String {
    const WORDS: [&str; 8] = ["feat", "featuring", "ft", "audio", "áudio", "explicit", "4k", "hd"];
    const BEGINNINGS: [&str; 7] = ["official", "video", "vídeo", "clipe", "lyric", "remaster", "visuali"];
    let extra = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w) || BEGINNINGS.iter().any(|b| w.starts_with(b)));
    let mut t = title.trim().to_string();
    while let Some(open) = t.char_indices().filter(|c| matches!(c.1, '(' | '[')).map(|c| c.0).find(|i| extra(t[*i..].split([')', ']']).next().unwrap_or(""))) {
        let end = t[open..].find([')', ']']).map_or(t.len(), |e| open + e + 1);
        t.replace_range(open..end, "");
    }
    if let Some((song, more)) = t.rsplit_once(" - ") {
        if extra(more) {
            t = song.to_string();
        }
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        title.trim().to_string()
    } else {
        t
    }
}
/// Where to ask for a song; `None` for what is hardly one.
pub fn address(title: &str, artist: &str, duration: f64) -> Option<String> {
    let artist = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    if title.trim().is_empty() || artist.is_empty() || duration > 0.0 && !(40.0..1200.0).contains(&duration) {
        return None;
    }
    // Video sites put the artist in front, and some channels leave out the spaces of the name. This goes before
    // anything else is cut away: "Video Games" behind it is the song.
    let name = |s: &str| s.split_whitespace().collect::<String>().to_lowercase();
    let (artist, title) = title.split_once(" - ").filter(|(a, _)| name(a) == name(artist)).unwrap_or((artist, title));
    Some(format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(&plain(title)), encode(artist.trim())))
}
/// Utility: the words of what is playing, as they are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub lines: Arc<[Line]>,
    /// It is known when each line is sung.
    pub timed: bool,
}

/// Utility: all the ways to ask for what is playing, the surest first. Browsers give the title of a page and the name of a
/// channel, so who sings may be in front of the title, behind it, or nowhere.
pub fn asks(title: &str, artist: &str, duration: f64) -> Vec<String> {
    if title.trim().is_empty() || duration > 0.0 && !(40.0..1200.0).contains(&duration) {
        return vec![];
    }
    let ask = |song: &str, by: &str| format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(&plain(song)), encode(by.trim()));
    let mut out: Vec<String> = address(title, artist, duration).into_iter().collect();
    let by = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    // Channels like to put more behind a bar: `Song | Film | Label`.
    let first = title.split(['|', '｜', '•']).next().unwrap_or(title);
    let halves = [" - ", " – ", " — "].iter().find_map(|d| first.split_once(d));
    if let Some((a, b)) = halves.filter(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty()) {
        out.extend([ask(b, &plain(a)), ask(a, &plain(b))]);
    }
    let free = if halves.is_some() || by.is_empty() { plain(first).replace(" - ", " ") } else { format!("{} {by}", plain(first)) };
    // A single word is hardly enough to be found by.
    if free.split_whitespace().count() > 1 {
        out.push(format!("https://lrclib.net/api/search?q={}", encode(&free)));
    }
    // The times of the clip are only found by its whole name.
    if kind(title) == Kind::Clip {
        let whole: Vec<&str> = first.split(|c: char| c.is_whitespace() || "()[]".contains(c)).filter(|w| !w.is_empty() && !matches!(*w, "-" | "–" | "—")).collect();
        let whole = if halves.is_some() || by.is_empty() { whole.join(" ") } else { format!("{by} {}", whole.join(" ")) };
        out.insert(0, format!("https://lrclib.net/api/search?q={}", encode(&whole)));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|u| seen.insert(u.clone()));
    out.truncate(5);
    out
}
/// Utility: the best that is in the answers: the recording that is as long as what is playing, or else the words alone.
pub fn choose(answers: &[Vec<Song>], title: &str, duration: f64) -> Words {
    // The right version may be in any of them.
    let all: Vec<&Song> = answers.iter().flatten().collect();
    if let Some(s) = pick(&all, title, duration) {
        return Words { lines: s.lines.clone(), timed: true };
    }
    // Of another recording the times would be wrong, but the words are right, if it is that song at all.
    let near = answers.iter().take(2).flatten().filter(|s| duration <= 0.0 || (s.duration - duration).abs() <= 60.0);
    let near = near.min_by(|a, b| (a.duration - duration).abs().total_cmp(&(b.duration - duration).abs()));
    near.map_or_else(Words::default, |s| Words { lines: s.lines.iter().filter(|l| !l.text.is_empty()).cloned().collect(), timed: false })
}

/// The recordings in an answer that say when each line is sung.
pub fn songs(json: &str) -> Vec<Song> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let song = |x: &Value| {
        let lines = parse(x["syncedLyrics"].as_str()?);
        let name = ["trackName", "albumName"].iter().filter_map(|k| x[*k].as_str()).find(|n| kind(n) != Kind::Album).or(x["trackName"].as_str()).unwrap_or_default().to_string();
        (lines.len() > 1).then_some(Song { name, duration: x["duration"].as_f64()?, lines: lines.into() })
    };
    v.as_array().into_iter().flatten().filter_map(song).collect()
}
/// The recording that is as long as what is playing. In another one the words would come at the wrong time.
/// Utility: first of all the same version of it, and among those the one most others agree with: anybody can send in times.
fn pick<'a>(songs: &[&'a Song], title: &str, duration: f64) -> Option<&'a Song> {
    let off = |s: &Song| (s.duration - duration).abs();
    let wanted = kind(title);
    let strange = |s: &Song| match (kind(&s.name), wanted) {
        (a, b) if a == b => 0,
        (Kind::Album, Kind::Clip) | (Kind::Clip, Kind::Album) => 1,
        _ => 2,
    };
    let near: Vec<&Song> = songs.iter().copied().filter(|s| duration > 0.0 && off(s) <= 3.0).collect();
    let least = near.iter().map(|s| strange(s)).min()?;
    let same: Vec<&Song> = near.into_iter().filter(|s| strange(s) == least).collect();
    let best = same.iter().map(|s| off(s)).min_by(f64::total_cmp)?;
    // Lengths are often given in whole seconds.
    let same: Vec<&Song> = same.into_iter().filter(|s| off(s) <= best + 1.0).collect();
    let apart = |a: &Song, b: &Song| {
        let ends = |s: &Song| {
            let mut sung = s.lines.iter().filter(|l| !l.text.is_empty()).map(|l| l.at);
            let first = sung.next().unwrap_or(0.0);
            (first, sung.next_back().unwrap_or(first))
        };
        let ((a, b), (c, d)) = (ends(a), ends(b));
        // One that is far off is no worse than one that is off.
        (a - c).abs().min(3.0) + (b - d).abs().min(3.0)
    };
    let sum = |s: &Song| same.iter().map(|o| apart(s, o)).sum::<f64>();
    same.iter().copied().min_by(|a, b| sum(a).total_cmp(&sum(b)).then(off(a).total_cmp(&off(b))))
}
/// Utility: is the same version of the song in this answer? Then nobody has to be asked again.
pub fn settles(songs: &[Song], title: &str, duration: f64) -> bool {
    pick(&songs.iter().collect::<Vec<_>>(), title, duration).is_some_and(|s| kind(&s.name) == kind(title))
}
/// The line at `t`, unless the first one is still to come.
pub fn line_at(lines: &[Line], t: f64) -> Option<usize> {
    lines.partition_point(|l| l.at <= t).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_lines_in_order() {
        let l = parse("[ar:Somebody]\n[00:12.50] First\n[01:02.00][00:30:25] Again \n[00:20.00]\nno time\n[99] [00:61.0] odd\n[00:01.5");
        let want = [(12.5, "First"), (20.0, ""), (30.25, "Again"), (62.0, "Again")];
        assert_eq!(l, want.map(|(at, text)| Line { at, text: text.into() }));
        assert_eq!(parse("[offset:500]\n[00:02.00]a\n[00:00.10]b").iter().map(|l| l.at).collect::<Vec<_>>(), [0.0, 1.5]);
        assert_eq!([0.0, 12.5, 29.0, 500.0].map(|t| line_at(&l, t)), [None, Some(0), Some(1), Some(3)]);
    }
    #[test]
    fn asks_for_the_song_itself() {
        for (title, want) in [
            ("Song (feat. Other) [Official Video]", "Song"),
            ("Song - 2011 Remaster", "Song"),
            ("Song (Part 2)", "Song (Part 2)"),
            ("Song - Live", "Song - Live"),
            ("Canção (Clipe Oficial", "Canção"),
            ("(Official Video)", "(Official Video)"),
            ("Song (Defeated)", "Song (Defeated)"),
            ("Song (Remastered 2009) [HD]", "Song"),
        ] {
            assert_eq!(plain(title), want);
        }
        assert_eq!(address("Band - A Song (Official Audio)", "Band - Topic", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=A%20Song&artist_name=Band");
        // The words that are cut away can also be a part of the song.
        assert_eq!(address("A Band - Video Games (Official Video)", "A Band", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=Video%20Games&artist_name=A%20Band");
        // Such channels are written without spaces.
        assert_eq!(address("A Band - Song", "ABandVEVO", 200.0).unwrap(), "https://lrclib.net/api/search?track_name=Song&artist_name=A%20Band");
        assert_eq!((address("Talk", "", 200.0), address("Talk", "Channel", 5000.0), address(" ", "x", 200.0)), (None, None, None));
    }
    #[test]
    fn a_browser_only_knows_a_title_and_a_channel() {
        let of = |title, artist| asks(title, artist, 200.0);
        let search = "https://lrclib.net/api/search?";
        let clip = of("A Band - Song (Official Video)", "Some Records");
        assert_eq!(clip[0], format!("{search}q=A%20Band%20Song%20Official%20Video"), "the clip has times of its own");
        assert_eq!(clip[1], format!("{search}track_name=A%20Band%20-%20Song&artist_name=Some%20Records"));
        assert_eq!(clip[2], format!("{search}track_name=Song&artist_name=A%20Band"));
        assert_eq!(clip[4], format!("{search}q=A%20Band%20Song"));
        assert_eq!(of("Song | Film | Label", "Singer").last().unwrap(), &format!("{search}q=Song%20Singer"));
        assert_eq!(of("Song", ""), Vec::<String>::new(), "one word could be anything");
        assert!(asks("A long talk", "Somebody", 5000.0).is_empty() && of(" ", "x").is_empty());
        // A player of music knows both, and the first question is enough.
        assert_eq!(of("Song", "A Band")[0], format!("{search}track_name=Song&artist_name=A%20Band"));
    }
    #[test]
    fn words_of_another_recording_come_without_times() {
        let line = |at: f64, t: &str| Line { at, text: t.into() };
        let song = |d: f64, t: &str| Song { name: "Song".into(), duration: d, lines: [line(1.0, t), line(2.0, "")].into() };
        let choose = |all: &[Vec<Song>], d: f64| choose(all, "Song", d);
        let all = [vec![song(170.0, "short")], vec![song(201.0, "same")]];
        assert_eq!((choose(&all, 200.0).timed, choose(&all, 200.0).lines[0].text.as_str()), (true, "same"));
        let other = choose(&all, 185.0);
        assert!(!other.timed && other.lines.len() == 1, "{other:?}");
        assert!(choose(&all, 900.0).lines.is_empty() && choose(&[], 200.0).lines.is_empty());
        assert!(!choose(&all, 0.0).timed, "without a length nobody knows which one it is");
    }
    /// The clip is as long as the song on the album, and its first line comes 1.6 seconds later. Most have sent in the album.
    #[test]
    fn the_clip_has_times_of_its_own() {
        for (title, want) in [
            ("A Band - Song (Official Video)", Kind::Clip),
            ("Song [Official Music Video]", Kind::Clip),
            ("Song - Official Video", Kind::Clip),
            ("Song (Official Lyric Video)", Kind::Album),
            ("Song (Official Audio)", Kind::Album),
            ("Video Games", Kind::Album),
            ("Live Forever", Kind::Album),
            ("Song (Live at the Lake)", Kind::Live),
            ("Song - Live", Kind::Live),
            ("Song (Somebody Remix)", Kind::Other),
        ] {
            assert_eq!(kind(title), want, "{title}");
        }
        let song = |name: &str, d: f64, first: f64| Song { name: name.into(), duration: d, lines: [(first, "a"), (first + 180.0, "b")].map(|(at, t)| Line { at, text: t.into() }).into() };
        let album = vec![song("Song", 201.0, 8.9), song("Song", 201.0, 8.9), song("Song", 201.0, 9.2), song("Song", 201.0, 9.6), song("Song", 201.0, 9.2)];
        let clip = vec![song("Song (Official Video)", 202.0, 8.9), song("A Band - Song (Official Video)", 202.0, 10.5), song("A Band - Song (Official Video)", 202.0, 10.5)];
        let first = |answers: &[Vec<Song>], title| choose(answers, title, 201.5).lines[0].at;
        assert_eq!(first(&[album.clone(), clip.clone()], "A Band - Song (Official Video)"), 10.5, "and not the one that stands alone");
        assert_eq!(first(&[clip.clone(), album.clone()], "Song"), 9.2, "in the middle of what others say");
        assert_eq!(first(std::slice::from_ref(&album), "Song (Official Video)"), 9.2, "better than nothing");
        assert!(settles(&clip, "Song (Official Video)", 201.5) && !settles(&album, "Song (Official Video)", 201.5) && settles(&album, "Song", 201.5));
    }
    #[test]
    fn takes_the_recording_of_the_same_length() {
        let s = songs(
            r#"[{"duration":200.0,"syncedLyrics":"[00:01.00]a\n[00:02.00]b"},{"duration":203.4,"syncedLyrics":"[00:03.00]c\n[00:04.00]d"},{"duration":201,"syncedLyrics":null},{"duration":201,"syncedLyrics":""}]"#,
        );
        assert_eq!(s.len(), 2);
        let all: Vec<&Song> = s.iter().collect();
        assert_eq!([199.0, 202.9, 210.0, 0.0].map(|d| pick(&all, "Song", d).map(|s| s.lines[0].text.as_str())), [Some("a"), Some("c"), None, None]);
        assert!(songs("<html>").is_empty());
    }
}
