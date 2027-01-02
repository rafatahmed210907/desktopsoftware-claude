//! Utility: which website does the music of a browser come from? Windows names only the browser: issue 84. But the window of the browser
//! has the title of the page, "Song - YouTube", and a page that says nothing about its music goes by its address. The history of the
//! browser is not touched.

/// The part of an address that says which website it is. `None` if it is no address.
pub fn host(link: &str) -> Option<String> {
    let s = link.trim().to_lowercase();
    let s = s.split_once("://").map_or(s.as_str(), |(_, rest)| rest);
    let s = s.split(['/', '?', '#']).next()?;
    let s = s.rsplit('@').next()?;
    let s = s.split(':').next()?.trim_end_matches('.');
    let s = ["www.", "m."].iter().find_map(|p| s.strip_prefix(p)).unwrap_or(s);
    let good = |p: &str| !p.is_empty() && p.len() < 64 && p.chars().all(|c| c.is_alphanumeric() || c == '-');
    let (parts, last) = (s.split('.').count(), s.rsplit('.').next()?);
    let fine = s.len() <= 200 && parts >= 2 && s.split('.').all(good) && last.chars().count() >= 2 && !last.chars().all(|c| c.is_ascii_digit());
    fine.then(|| if s == "youtu.be" { "youtube.com".into() } else { s.into() })
}

/// What a website calls itself, in small letters and in one word: "youtube", "primevideo".
fn called(host: &str) -> String {
    match host {
        "music.youtube.com" => return "youtubemusic".into(),
        "twitter.com" => return "x".into(),
        _ => {}
    }
    let parts: Vec<&str> = host.split('.').collect();
    let n = parts.len();
    // As in bbc.co.uk.
    let two = n >= 3 && parts[n - 1].len() == 2 && matches!(parts[n - 2], "co" | "com" | "org" | "net" | "ac" | "gov");
    squash(parts[n.saturating_sub(if two { 3 } else { 2 })])
}
fn squash(s: &str) -> String {
    s.to_lowercase().replace('+', "plus").chars().filter(|c| c.is_alphanumeric()).collect()
}
/// The pieces of a title: "Song - Artist | Site". A sign inside a word, as in "Spider-Man" or "r/cats", divides nothing.
fn pieces(s: &str) -> Vec<&str> {
    const SIGNS: [&str; 8] = ["-", "–", "—", "·", "•", "/", "|", ":"];
    let (mut all, mut from) = (vec![], 0);
    for word in s.split_whitespace().filter(|w| SIGNS.contains(w)) {
        // Where the word is in the text: both are parts of the same one.
        let at = word.as_ptr() as usize - s.as_ptr() as usize;
        all.push(&s[from..at]);
        from = at + word.len();
    }
    all.push(&s[from..]);
    all.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}
/// Does this piece of a title name the website?
fn names(piece: &str, site: &str) -> bool {
    let words: Vec<String> = piece.split_whitespace().map(squash).filter(|w| !w.is_empty()).collect();
    if site == "reddit" && piece.split_whitespace().any(|w| w.starts_with("r/")) {
        return true;
    }
    // A short name could be anything, so it has to stand alone.
    if site.chars().count() < 3 {
        return words.concat() == site;
    }
    (0..words.len()).any(|from| {
        let mut all = String::new();
        let end = words[from..].iter().position(|w| {
            all.push_str(w);
            all.len() >= site.len()
        });
        // YouTube Music is another website than YouTube.
        let more = end.and_then(|e| words.get(from + e + 1));
        all == site && !(site == "youtube" && more.is_some_and(|w| w == "music"))
    })
}

/// Does what is playing come from one of these websites? `None` if nothing tells. `pages`: the titles of the browser's windows, which
/// end with the name of the browser.
pub fn from_one(sites: &[String], title: &str, artist: &str, pages: &[String]) -> Option<bool> {
    let title = title.trim();
    if title.is_empty() {
        return None;
    }
    // A page that does not say who plays goes by its address. An artist may look like one, so no other address says nothing.
    if let Some(h) = host(artist).filter(|_| !artist.trim().contains(' ')) {
        if sites.iter().any(|s| h == *s || h.strip_suffix(s.as_str()).is_some_and(|rest| rest.ends_with('.'))) {
            return Some(true);
        }
    }
    let sites: Vec<String> = sites.iter().map(|s| called(s)).collect();
    let one = |p: &str| sites.iter().any(|s| names(p, s));
    let mut known = None;
    for page in pages {
        let Some(at) = page.find(title) else { continue };
        // The last piece is the browser itself.
        let after = pieces(&page[at + title.len()..]);
        let after = &after[..after.len().saturating_sub(1)];
        // The whole title of the page may have been taken for the song.
        let own = pieces(title).pop().filter(|last| last.len() < title.len());
        if after.iter().any(|p| one(p)) || after.is_empty() && own.is_some_and(one) {
            return Some(true);
        }
        if !after.is_empty() {
            known = Some(false);
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_is_taken_from_any_link() {
        let h = |s: &str| host(s);
        for link in ["https://www.youtube.com/watch?v=abc", "youtube.com", " HTTP://m.YouTube.com:443/ ", "https://youtu.be/abc", "www.youtube.com#x"] {
            assert_eq!(h(link).as_deref(), Some("youtube.com"), "{link}");
        }
        assert_eq!(h("https://music.youtube.com/").as_deref(), Some("music.youtube.com"));
        assert_eq!(h("https://www.bbc.co.uk/sounds").as_deref(), Some("bbc.co.uk"));
        for no in ["", "youtube", "https://", "a b.com", "127.0.0.1", "..", "C:\\file.exe", "x.y!"] {
            assert_eq!(h(no), None, "{no}");
        }
        assert_eq!([called("bbc.co.uk"), called("open.spotify.com"), called("x.com"), called("disneyplus.com")], ["bbc", "spotify", "x", "disneyplus"]);
    }
    #[test]
    fn the_title_of_the_window_tells_the_website() {
        let of = |site: &str, title: &str, artist: &str, page: &str| from_one(&[host(site).unwrap()], title, artist, &[page.to_string()]);
        let yes = Some(true);
        assert_eq!(of("youtube.com", "Song", "Band", "Song - YouTube - Google Chrome"), yes);
        assert_eq!(of("youtube.com", "Song", "Band", "(3) Song - YouTube - Personal - Microsoft\u{200b} Edge"), yes);
        assert_eq!(of("youtube.com", "Song - Live", "Band", "Song - Live - YouTube — Mozilla Firefox"), yes);
        assert_eq!(of("soundcloud.com", "Song", "Band", "Stream Song by Band | Listen online for free on SoundCloud - Brave"), yes);
        assert_eq!(of("primevideo.com", "Film", "", "Film | Prime Video - Google Chrome"), yes);
        assert_eq!(of("x.com", "Somebody: look", "", "Somebody: look / X - Google Chrome"), yes);
        assert_eq!(of("reddit.com", "A cat", "", "A cat : r/cats - Google Chrome"), yes);
        // Without a word about the music the page goes by its address, or the whole title is the song.
        assert_eq!(of("youtube.com", "Anything", "youtube.com", "Mail - Google Chrome"), yes);
        assert_eq!(of("bbc.co.uk", "News", "www.bbc.co.uk", ""), yes);
        assert_eq!(of("twitch.tv", "Ada - Twitch", "", "Ada - Twitch — Mozilla Firefox"), yes);
    }
    #[test]
    fn other_websites_go_on() {
        let of = |site: &str, title: &str, artist: &str, page: &str| from_one(&[host(site).unwrap()], title, artist, &[page.to_string()]);
        let no = Some(false);
        assert_eq!(of("youtube.com", "Song", "Band", "Song - YouTube Music - Google Chrome"), no);
        assert_eq!(of("music.youtube.com", "Song", "Band", "Song - YouTube Music - Google Chrome"), Some(true));
        assert_eq!(of("music.youtube.com", "Song", "Band", "Song - YouTube - Google Chrome"), no);
        assert_eq!(of("youtube.com", "Song", "Band", "Song - song and lyrics by Band | Spotify - Google Chrome"), no);
        assert_eq!(of("youtube.com", "How YouTube works", "Ada", "How YouTube works on Vimeo - Google Chrome"), no, "only the song is about it");
        assert_eq!(of("x.com", "Song", "Band", "Song - X Ambassadors - Google Chrome"), no);
        assert_eq!(of("x.com", "Song", "Band", "Song X-Ray - Google Chrome"), no);
        // Another page is in front: nobody knows.
        assert_eq!(of("youtube.com", "Song", "Band", "Mail - Google Chrome"), None);
        assert_eq!(of("youtube.com", "Song", "will.i.am", "Mail - Google Chrome"), None, "an artist is no address");
        assert_eq!(of("youtube.com", "", "", "YouTube - Google Chrome"), None);
        assert_eq!(from_one(&[], "Song", "Band", &["Song - YouTube - Google Chrome".into()]), no);
    }
}
