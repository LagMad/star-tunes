//! Clean song names. A YouTube video's title carries extras ("(Official Lyric Video)", "| VEVO", emojis), and the
//! artist is often only in the title. This turns it into a song name and an artist, in three steps:
//! 1. YouTube's own song data (the track and artist it knows for official music), when it has any.
//! 2. Rules: drop the obvious extras, split "Artist - Song", and use the channel name.
//! 3. When the rules can't tell (which side is the artist? is "(Acoustic)" part of the name?), ask Jev, a
//!    TypeSafe model that answers typed questions (see `jev.rs`). It only ever chooses between pieces of the
//!    real title and channel name, so it can't invent or misspell a name.

use serde::Serialize;

/// A song's name, as it will be saved: the file name is "Artist - Title" and the tags hold each part.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SongName {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<u32>,
    /// False when part of it was a guess worth a glance.
    pub sure: bool,
}

impl SongName {
    /// The file name to save it under (without the extension).
    pub fn file_stem(&self) -> String {
        match &self.artist {
            Some(artist) => format!("{artist} - {}", self.title),
            None => self.title.clone(),
        }
    }
}

/// What to do with a bracketed note in a title, like "(Official Video)" or "(Acoustic)".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Note {
    /// About the video, not the song: removed.
    Drop,
    /// Part of the song's name (a remix, a live version, a guest singer): kept.
    Keep,
    /// Can't tell from the words alone: kept unless Jev says otherwise.
    Unsure,
}

/// One part of a title between separators ("Sam Smith", "Lay Me Down"), with its bracketed notes.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The text without its notes.
    pub text: String,
    /// Each note with its brackets, e.g. "(Acoustic)".
    pub notes: Vec<(String, Note)>,
}


/// A video's title and channel, taken apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub pieces: Vec<Piece>,
    /// The title said "Song by Artist", so the order is known.
    pub by_form: bool,
    /// The channel name tidied ("SamSmithVEVO" becomes "Sam Smith"), if there is one.
    pub channel: Option<String>,
    /// The channel is certainly the artist's: a VEVO or YouTube Music "- Topic" channel.
    pub channel_is_artist: bool,
}

// Words that mark a note as being about the video. Matched as whole words, ignoring case.
const VIDEO_WORDS: &[&str] = &[
    "official", "video", "audio", "lyric", "lyrics", "visualizer", "visualiser", "mv", "m/v", "hd", "hq", "4k", "1080p", "720p",
    "clip", "teaser", "trailer", "explicit", "out now", "full song", "subtitles", "sub", "eng sub",
];
// Words that mark a note as part of the song's name.
const SONG_WORDS: &[&str] = &[
    "feat", "feat.", "ft", "ft.", "featuring", "with", "remix", "mix", "live", "acoustic", "version", "edit", "cover", "remaster",
    "remastered", "instrumental", "slowed", "reverb", "sped up", "demo", "unplugged", "rework", "bootleg", "flip", "vip",
    "interlude", "intro", "outro", "extended", "radio", "piano", "orchestral", "karaoke", "nightcore", "prod", "prod.",
];
// Extras that are left at the end of a piece without brackets ("Lay Me Down Official Video").
const TRAILING_EXTRAS: &[&str] = &[
    "official music video", "official lyric video", "official lyrics video", "official video", "official audio",
    "official visualizer", "music video", "lyric video", "lyrics video", "with lyrics", "lyrics", "lyric", "audio",
    "visualizer", "mv", "hd", "hq", "4k",
];

/// The words of `text`, lower-case, split on anything that isn't a letter, digit, '/' or '.'.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '/' || c == '.'))
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_end_matches('.').to_string())
        .collect()
}

/// Whether `text` contains `phrase` as whole words.
fn has_phrase(text: &str, phrase: &str) -> bool {
    let haystack = words(text);
    let needle = words(phrase);
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// "128K", "320 kbps", "720P", "60fps": the quality of the upload, never part of a song's name.
fn is_quality(note: &str) -> bool {
    let n = note.trim().to_lowercase().replace(' ', "");
    let digits = n.chars().take_while(char::is_ascii_digit).count();
    (2..=4).contains(&digits) && ["k", "kbps", "kb/s", "p", "fps"].contains(&&n[digits..])
}

fn classify(note: &str) -> Note {
    if is_quality(note) {
        return Note::Drop;
    }
    let video = VIDEO_WORDS.iter().any(|w| has_phrase(note, w));
    let song = SONG_WORDS.iter().any(|w| has_phrase(note, w));
    match (video, song) {
        (true, false) => Note::Drop,
        (false, true) => Note::Keep,
        _ => Note::Unsure,
    }
}

/// Fancy dashes and brackets become plain ones; emoji and other symbols go; spaces are tidied.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let c = match c {
            '–' | '—' | '―' | '−' => '-',
            '｜' | '│' => '|',
            '【' | '「' | '『' | '〔' => '[',
            '】' | '」' | '』' | '〕' => ']',
            '（' => '(',
            '）' => ')',
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            c => c,
        };
        let allowed = c.is_alphanumeric() || c.is_whitespace() || "-'&,.!?()[]:;/+#$%@\"*~|".contains(c);
        out.push(if allowed { c } else { ' ' });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Strip extras from the end of a piece ("Lay Me Down Official Video" becomes "Lay Me Down"), but never all of it.
fn strip_trailing_extras(text: &str) -> String {
    let mut text = text.trim().trim_end_matches([',', '-', ':']).trim().to_string();
    'again: loop {
        let lower = text.to_lowercase();
        for extra in TRAILING_EXTRAS {
            if lower.ends_with(extra) && lower.len() > extra.len() {
                let cut = &text[..text.len() - extra.len()];
                // Only whole words: "Radio" must not lose its "io".
                if cut.ends_with(|c: char| c.is_whitespace() || c == '-' || c == ',' || c == ':') {
                    text = cut.trim().trim_end_matches([',', '-', ':']).trim().to_string();
                    continue 'again;
                }
            }
        }
        return text;
    }
}

/// Split one piece into its text and its bracketed notes.
fn take_notes(piece: &str) -> Piece {
    let mut text = String::new();
    let mut notes = Vec::new();
    let mut rest = piece;
    while let Some(open) = rest.find(['(', '[']) {
        let close_char = if rest[open..].starts_with('(') { ')' } else { ']' };
        let Some(close) = rest[open..].find(close_char).map(|i| open + i) else { break };
        text.push_str(&rest[..open]);
        let note = &rest[open..=close];
        let inside = &note[1..note.len() - 1];
        if !inside.trim().is_empty() {
            // Notes are kept in round brackets, the usual style for "(Acoustic)" or "(feat. X)".
            notes.push((format!("({})", inside.trim()), classify(inside)));
        }
        rest = &rest[close + 1..];
    }
    text.push_str(rest);
    let text = strip_trailing_extras(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    Piece { text, notes }
}

/// "SamSmithVEVO" -> ("Sam Smith", true); "Sam Smith - Topic" -> ("Sam Smith", true); "Lyrics Hub" -> ("Lyrics Hub", false).
fn tidy_channel(channel: &str) -> (String, bool) {
    let mut name = normalize(channel);
    let mut certain = false;
    if let Some(stripped) = name.strip_suffix(" - Topic") {
        name = stripped.to_string();
        certain = true;
    }
    for suffix in ["VEVO", "Vevo"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.trim().to_string();
            certain = true;
            // "SamSmith" (no spaces) becomes "Sam Smith".
            if !name.contains(' ') {
                let mut spaced = String::new();
                let mut prev_lower = false;
                for c in name.chars() {
                    if c.is_uppercase() && prev_lower {
                        spaced.push(' ');
                    }
                    prev_lower = c.is_lowercase();
                    spaced.push(c);
                }
                name = spaced;
            }
        }
    }
    for suffix in [" Official YouTube Channel", " Official Channel", " Official"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.to_string();
        }
    }
    (name.trim().to_string(), certain)
}

/// Letters and digits only, lower-case: "Sam Smith" and "samsmith" compare equal.
fn squash(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Tidy the capitals of a name taken from a video title: every word starts with a capital ("lay me Down" becomes
/// "Lay Me Down"), and a title in capitals throughout is calmed down ("LAY ME DOWN" too). A word with capitals
/// inside it ("iPhone", "McDonald", "DNA") is styled on purpose and kept, and "ft." / "feat." / "x" stay small.
pub fn tidy_case(text: &str) -> String {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    let shouting = letters.len() > 3 && letters.iter().all(|c| !c.is_lowercase());
    let fix = |word: &str| -> String {
        if word == "x" || ["ft", "ft.", "feat", "feat.", "vs", "vs."].contains(&word.to_lowercase().as_str()) && !shouting && word == word.to_lowercase() {
            return word.to_string();
        }
        let Some((at, first)) = word.char_indices().find(|(_, c)| c.is_alphabetic()) else { return word.to_string() };
        let rest = &word[at + first.len_utf8()..];
        if !shouting && rest.chars().any(char::is_uppercase) {
            return word.to_string();
        }
        let rest = if shouting { rest.to_lowercase() } else { rest.to_string() };
        format!("{}{}{rest}", &word[..at], first.to_uppercase())
    };
    text.split(' ').map(fix).collect::<Vec<_>>().join(" ")
}

/// A name worked out from a video's title and channel, with tidy capitals (YouTube's own song data is left as it is).
fn tidied(mut name: SongName) -> SongName {
    name.title = tidy_case(&name.title);
    name.artist = name.artist.map(|a| tidy_case(&a));
    name
}

/// Whether a piece of the title and the channel name are the same artist.
pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (squash(a), squash(b));
    !a.is_empty() && !b.is_empty() && (a == b || (a.len() >= 4 && b.contains(&a)) || (b.len() >= 4 && a.contains(&b)))
}

/// Take a video's title and channel apart.
pub fn parse(title: &str, channel: Option<&str>) -> Parsed {
    let title = normalize(title);
    let mut by_form = false;
    let mut raw: Vec<String> = title.split(" | ").flat_map(|p| p.split(" // ")).flat_map(|p| p.split(" - ")).map(str::to_string).collect();
    if raw.len() == 1 {
        // "Lay Me Down by Sam Smith": only one " by ", and not inside brackets.
        let lower = title.to_lowercase();
        if lower.matches(" by ").count() == 1 {
            let at = lower.find(" by ").unwrap();
            let before = &title[..at];
            if before.matches('(').count() == before.matches(')').count() && before.matches('[').count() == before.matches(']').count() {
                raw = vec![before.to_string(), title[at + 4..].to_string()];
                by_form = true;
            }
        }
    }
    let pieces: Vec<Piece> = raw
        .iter()
        .map(|p| take_notes(p))
        // A piece that was nothing but extras ("Official Video", "VEVO") is dropped.
        .filter(|p| !p.text.eq_ignore_ascii_case("vevo") && !words(&p.text).iter().all(|w| VIDEO_WORDS.contains(&w.as_str())))
        .collect();
    let (channel, channel_is_artist) = match channel.map(tidy_channel) {
        Some((name, certain)) if !name.is_empty() => (Some(name), certain),
        _ => (None, false),
    };
    Parsed { pieces, by_form, channel, channel_is_artist }
}

impl Parsed {
    /// The song's name: piece `at` with the notes that stay (`keep` decides the unsure ones). Notes about the song
    /// stay with it even when they sat on the artist's side ("Song - Artist (Remix)" is "Song (Remix)").
    fn title_at(&self, at: usize, keep: impl Fn(&str) -> bool) -> String {
        let mut out = self.pieces[at].text.clone();
        let others = self.pieces.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, p)| p);
        for (note, kind) in std::iter::once(&self.pieces[at]).chain(others).flat_map(|p| p.notes.iter()) {
            if *kind == Note::Keep || (*kind == Note::Unsure && keep(note)) {
                out.push(' ');
                out.push_str(note);
            }
        }
        out
    }
}

/// The best name the rules can give, and whether they are sure of it.
pub fn by_rules(parsed: &Parsed) -> SongName {
    let p = &parsed.pieces;
    let channel = parsed.channel.as_deref();
    let matches_channel = |i: usize| channel.is_some_and(|c| same_name(&p[i].text, c));
    let has_unsure = p.iter().any(|piece| piece.notes.iter().any(|(_, k)| *k == Note::Unsure));
    let keep_all = |_: &str| true;
    let (title, artist, sure) = match p.len() {
        0 => (String::new(), channel.map(str::to_string), false),
        1 => (parsed.title_at(0, keep_all), channel.map(str::to_string), parsed.channel_is_artist),
        2 if parsed.by_form => (parsed.title_at(0, keep_all), Some(p[1].text.clone()), matches_channel(1)),
        2 if matches_channel(1) && !matches_channel(0) => (parsed.title_at(0, keep_all), Some(p[1].text.clone()), true),
        2 if matches_channel(0) => (parsed.title_at(1, keep_all), Some(p[0].text.clone()), true),
        // "Artist - Song" is the usual order, but nothing confirms it.
        _ => (parsed.title_at(1, keep_all), Some(p[0].text.clone()), false),
    };
    SongName { title, artist, album: None, year: None, sure: sure && !has_unsure }
}

/// What Jev said about a title. The questions are in `jev.rs`; this is only their answers.
#[derive(Debug, Clone, Default)]
pub struct Answers {
    /// The piece it picked as the song's name, and how likely that is (not asked when there is one piece).
    pub title_piece: Option<(String, f64)>,
    /// The piece (or the channel) it picked as the performer, and how likely that is.
    pub artist_piece: Option<(String, f64)>,
    /// Does the title name the performer at all?
    pub names_artist: f64,
    /// Is the channel the performer's own?
    pub channel_is_artist: f64,
    /// For each of `unsure_notes`, in order: is it part of the song's name?
    pub notes: Vec<f64>,
}

/// Above this a yes/no answer counts as yes, below `NO` as no; in between it's unsettled.
const YES: f64 = 0.7;
const NO: f64 = 0.3;

/// The notes the rules couldn't classify, which Jev is asked about.
pub fn unsure_notes(parsed: &Parsed) -> Vec<String> {
    parsed.pieces.iter().flat_map(|p| p.notes.iter()).filter(|(_, k)| *k == Note::Unsure).map(|(n, _)| n.clone()).collect()
}

/// The name, from Jev's answers. Anything it leaves unsettled falls back to the rules and is marked for a check.
pub fn decide(parsed: &Parsed, a: &Answers) -> SongName {
    let rules = by_rules(parsed);
    let find = |text: &str| parsed.pieces.iter().position(|p| p.text == text);
    let title_at = match (parsed.pieces.len(), &a.title_piece) {
        (1, _) => Some(0),
        (_, Some((piece, p))) if *p >= YES => find(piece),
        _ => None,
    };
    let Some(title_at) = title_at else { return SongName { sure: false, ..rules } };

    let asked = unsure_notes(parsed);
    let answer = |note: &str| asked.iter().position(|n| n == note).and_then(|i| a.notes.get(i)).copied();
    // Unsure notes stay unless Jev says clearly that they don't belong.
    let title = parsed.title_at(title_at, |note| answer(note).is_none_or(|p| p > NO));
    let notes_settled = asked.iter().all(|n| answer(n).is_some_and(|p| p >= YES || p <= NO));

    let channel = parsed.channel.clone();
    let picked = a.artist_piece.as_ref().filter(|(_, p)| *p >= YES).map(|(n, _)| n.as_str());
    let (artist, artist_settled) = if a.names_artist >= YES {
        match picked {
            Some(name) if find(name).is_some_and(|i| i != title_at) => (Some(name.to_string()), true),
            Some(name) if channel.as_deref() == Some(name) && a.channel_is_artist >= YES => (channel, true),
            _ => (rules.artist.clone(), false),
        }
    } else if a.names_artist <= NO {
        // Only the song's name in the title: the artist is the channel, or unknown.
        if a.channel_is_artist >= YES || parsed.channel_is_artist {
            (channel, true)
        } else if a.channel_is_artist <= NO {
            (None, true)
        } else {
            (channel, false)
        }
    } else {
        (rules.artist.clone(), false)
    };
    SongName { title, artist, album: None, year: None, sure: notes_settled && artist_settled }
}

/// What YouTube itself knows about a video (official music has the track and artist; most uploads don't).
#[derive(serde::Deserialize, Debug, Default, Clone)]
pub struct VideoInfo {
    pub title: Option<String>,
    pub channel: Option<String>,
    pub uploader: Option<String>,
    pub track: Option<String>,
    pub artist: Option<String>,
    pub creator: Option<String>,
    pub album: Option<String>,
    pub release_year: Option<u32>,
}

/// The name to save a download under: YouTube's song data if it has it, else the rules, with Jev for what they
/// can't settle. `ask` puts the questions to Jev (`jev::ask`, or a stand-in in tests).
pub fn name_song(info: &VideoInfo, ask: impl Fn(&str, &str, &Parsed) -> Result<Answers, String>) -> SongName {
    let known_artist = info.artist.clone().or_else(|| info.creator.clone()).filter(|a| !a.trim().is_empty());
    if let (Some(track), Some(artist)) = (info.track.clone().filter(|t| !t.trim().is_empty()), known_artist) {
        return SongName { title: track, artist: Some(artist), album: info.album.clone(), year: info.release_year, sure: true };
    }
    let title = info.title.clone().unwrap_or_default();
    let channel = info.channel.clone().or_else(|| info.uploader.clone()).unwrap_or_default();
    let parsed = parse(&title, (!channel.is_empty()).then_some(channel.as_str()));
    let rules = by_rules(&parsed);
    if parsed.pieces.is_empty() {
        // Nothing usable left after cleaning: keep the video's own title.
        return tidied(SongName { title: normalize(&title), artist: rules.artist, album: None, year: None, sure: false });
    }
    if rules.sure {
        return tidied(rules);
    }
    tidied(match ask(&title, &channel, &parsed) {
        Ok(answers) => decide(&parsed, &answers),
        // No key, no connection, or an error from Jev: the rules' guess, marked for a check.
        Err(_) => rules,
    })
}

// ---- Commands: renaming saved songs ----

/// A suggested new name for a song already in the library.
#[derive(Serialize)]
pub struct Suggestion {
    path: String,
    name: SongName,
}

/// Suggest clean names for songs already saved, from what their tags hold (a YouTube download keeps the video's
/// title and channel there). Only songs whose name would change are returned.
#[tauri::command]
pub async fn suggest_names(paths: Vec<String>) -> Result<Vec<Suggestion>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let suggest = |path: &String| -> Option<Suggestion> {
            let file = std::path::Path::new(path);
            let stem = file.file_stem()?.to_string_lossy().into_owned();
            let (title, artist) = crate::tags::title_and_artist(file);
            let info = VideoInfo { title: Some(title.clone().unwrap_or_else(|| stem.clone())), channel: artist.clone(), ..Default::default() };
            let name = name_song(&info, crate::jev::ask);
            // Something to fix when the file name or the tags differ from the clean name.
            let unchanged = crate::names::sanitize_name(&name.file_stem()) == stem && title.as_deref() == Some(name.title.as_str()) && artist == name.artist;
            (!name.title.is_empty() && !unchanged).then(|| Suggestion { path: path.clone(), name })
        };
        // A few at a time: each may wait on Jev.
        let mut out = Vec::new();
        for chunk in paths.chunks(4) {
            let found: Vec<Option<Suggestion>> = std::thread::scope(|scope| {
                let jobs: Vec<_> = chunk.iter().map(|p| scope.spawn(move || suggest(p))).collect();
                jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
            });
            out.extend(found.into_iter().flatten());
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Give a saved song a new name: its tags, and its file name ("Artist - Title"), with its thumbnail beside it.
/// Returns the new path (a clash with another song gets a number, so nothing is overwritten).
#[tauri::command]
pub async fn retitle_song(app: tauri::AppHandle, path: String, title: String, artist: Option<String>) -> Result<String, String> {
    let old = path.clone();
    let new = tauri::async_runtime::spawn_blocking(move || {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err("The song needs a title.".to_string());
        }
        let artist = artist.map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        let name = SongName { title, artist, album: None, year: None, sure: true };
        crate::tags::write_name(std::path::Path::new(&path), &name)?;
        rename_to(&path, &name)
    })
    .await
    .map_err(|e| e.to_string())??;
    crate::native::rescan(&app, vec![old, new.clone()]).await;
    Ok(new)
}

/// Save a song's details edited by hand (title, artist, album, ...), and match its file name to the title and artist.
/// Returns the new path.
#[tauri::command]
pub async fn edit_song(app: tauri::AppHandle, path: String, details: crate::tags::SongEdit) -> Result<String, String> {
    let old = path.clone();
    let new = tauri::async_runtime::spawn_blocking(move || {
        if details.title.trim().is_empty() {
            return Err("The song needs a title.".to_string());
        }
        crate::tags::write_edit(std::path::Path::new(&path), &details)?;
        let artist = details.artist.as_ref().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        rename_to(&path, &SongName { title: details.title.trim().to_string(), artist, album: None, year: None, sure: true })
    })
    .await
    .map_err(|e| e.to_string())??;
    crate::native::rescan(&app, vec![old, new.clone()]).await;
    Ok(new)
}

/// Rename a song file (and its thumbnail) to "Artist - Title". Returns the new path, or the old one if it already fits.
fn rename_to(path: &str, name: &SongName) -> Result<String, String> {
    let old = std::path::PathBuf::from(path);
    let dir = old.parent().ok_or("This song can't be renamed.")?;
    let ext = old.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = crate::names::sanitize_name(&name.file_stem());
    let old_stem = old.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if stem == old_stem {
        return Ok(path.to_string());
    }
    let stem = crate::names::free_stem(dir, &stem, &[ext.as_str(), "jpg"]);
    let new = dir.join(format!("{stem}.{ext}"));
    std::fs::rename(&old, &new).map_err(|e| crate::tags::change_error(&e))?;
    let thumb = old.with_extension("jpg");
    if ext != "jpg" && thumb.exists() {
        let _ = std::fs::rename(&thumb, dir.join(format!("{stem}.jpg")));
    }
    Ok(new.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(title: &str, channel: &str) -> (String, Option<String>, bool) {
        let n = by_rules(&parse(title, Some(channel)));
        (n.title, n.artist, n.sure)
    }

    #[test]
    fn drops_video_extras_and_splits_the_artist() {
        assert_eq!(rules("Sam Smith - Lay Me Down (Official Lyric Video)", "SamSmithVEVO"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
        assert_eq!(rules("Sam Smith - Lay Me Down [HD]", "Sam Smith - Topic"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
        assert_eq!(rules("Sam Smith - Lay Me Down Official Video", "SamSmithVEVO").0, "Lay Me Down");
    }

    #[test]
    fn the_channel_settles_which_side_is_the_artist() {
        assert_eq!(rules("Lay Me Down - Sam Smith (Lyrics)", "SamSmithVEVO"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
        // A lyrics channel confirms nothing: the usual order is a guess.
        assert_eq!(rules("Lay Me Down - Sam Smith (Lyrics)", "7clouds"), ("Sam Smith".into(), Some("Lay Me Down".into()), false));
    }

    #[test]
    fn keeps_notes_that_are_part_of_the_song() {
        assert_eq!(rules("Adele - Hello (Acoustic) (Official Video)", "AdeleVEVO").0, "Hello (Acoustic)");
        assert_eq!(rules("Drake - One Dance ft. Wizkid & Kyla [Official Audio]", "DrakeVEVO").0, "One Dance ft. Wizkid & Kyla");
        assert_eq!(rules("Avicii - Levels (Skrillex Remix)", "Avicii").0, "Levels (Skrillex Remix)");
        assert_eq!(rules("Taylor Swift - Love Story (Taylor's Version) (Lyric Video)", "TaylorSwiftVEVO").0, "Love Story (Taylor's Version)");
        // The words don't say what "(1 Hour)" is: kept for now, but marked for a check.
        let (title, _, sure) = rules("Sam Smith - Lay Me Down (1 Hour)", "SamSmithVEVO");
        assert_eq!(title, "Lay Me Down (1 Hour)");
        assert!(!sure);
    }

    #[test]
    fn cleans_symbols_and_extra_parts() {
        assert_eq!(rules("🔥 Sam Smith – Lay Me Down 🔥 | VEVO", "SamSmithVEVO"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
        assert_eq!(rules("【MV】Lay Me Down - Sam Smith", "Sam Smith").0, "Lay Me Down");
    }

    #[test]
    fn song_by_artist() {
        assert_eq!(rules("Lay Me Down by Sam Smith (lyrics)", "Sam Smith"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
    }

    #[test]
    fn a_title_without_the_artist_uses_the_channel() {
        assert_eq!(rules("Lay Me Down (Official Video)", "SamSmithVEVO"), ("Lay Me Down".into(), Some("Sam Smith".into()), true));
        assert_eq!(rules("Lay Me Down", "Some Fan"), ("Lay Me Down".into(), Some("Some Fan".into()), false));
    }

    #[test]
    fn radio_keeps_its_letters() {
        assert_eq!(strip_trailing_extras("Video Killed The Radio"), "Video Killed The Radio");
        assert_eq!(strip_trailing_extras("Lay Me Down - Official Audio"), "Lay Me Down");
    }

    fn answers(title: Option<(&str, f64)>, artist: Option<(&str, f64)>, names_artist: f64, channel_is_artist: f64, notes: &[f64]) -> Answers {
        Answers {
            title_piece: title.map(|(t, p)| (t.to_string(), p)),
            artist_piece: artist.map(|(t, p)| (t.to_string(), p)),
            names_artist,
            channel_is_artist,
            notes: notes.to_vec(),
        }
    }

    // The answers below are the ones Jev gave for these titles when the questions were tried out.

    #[test]
    fn jev_settles_which_side_is_the_artist() {
        let parsed = parse("Lay Me Down - Sam Smith (Lyrics)", Some("7clouds"));
        let n = decide(&parsed, &answers(Some(("Lay Me Down", 1.0)), Some(("Sam Smith", 1.0)), 0.96, 0.03, &[]));
        assert_eq!((n.title.as_str(), n.artist.as_deref(), n.sure), ("Lay Me Down", Some("Sam Smith"), true));
    }

    #[test]
    fn no_artist_in_the_title_and_not_the_artists_channel_means_no_artist() {
        let parsed = parse("Perfect (Lyrics)", Some("Dan Music"));
        // The pick among the options means nothing here: the two yes/no answers say nothing fits.
        let n = decide(&parsed, &answers(None, Some(("Perfect", 0.63)), 0.04, 0.08, &[]));
        assert_eq!((n.title.as_str(), n.artist, n.sure), ("Perfect", None, true));
        let n = decide(&parsed, &answers(None, Some(("Dan Music", 0.9)), 0.03, 0.96, &[]));
        assert_eq!(n.artist.as_deref(), Some("Dan Music"));
    }

    #[test]
    fn notes_follow_jev_and_an_unsettled_one_is_kept_but_marked() {
        let parsed = parse("Sam Smith - Lay Me Down (1 Hour)", Some("Loop Land"));
        let n = decide(&parsed, &answers(Some(("Lay Me Down", 1.0)), Some(("Sam Smith", 1.0)), 0.99, 0.03, &[0.05]));
        assert_eq!((n.title.as_str(), n.sure), ("Lay Me Down", true));
        let parsed = parse("Let It Go (From \"Frozen\") - Idina Menzel", Some("DisneyMusicVEVO"));
        let n = decide(&parsed, &answers(Some(("Let It Go", 1.0)), Some(("Idina Menzel", 1.0)), 0.97, 0.18, &[0.52]));
        assert_eq!((n.title.as_str(), n.sure), ("Let It Go (From \"Frozen\")", false));
    }

    #[test]
    fn an_unsettled_pick_falls_back_to_the_rules() {
        let parsed = parse("Hello - Adele", Some("Dan Music"));
        let n = decide(&parsed, &answers(Some(("Hello", 0.5)), Some(("Adele", 0.5)), 0.5, 0.5, &[]));
        assert_eq!((n.title.as_str(), n.artist.as_deref(), n.sure), ("Adele", Some("Hello"), false));
    }

    #[test]
    fn youtube_song_data_comes_first_and_jev_only_when_needed() {
        let never = |_: &str, _: &str, _: &Parsed| -> Result<Answers, String> { panic!("Jev shouldn't be asked") };
        let official = VideoInfo {
            title: Some("x".into()),
            track: Some("Lay Me Down".into()),
            artist: Some("Sam Smith".into()),
            album: Some("In the Lonely Hour".into()),
            release_year: Some(2014),
            ..Default::default()
        };
        let n = name_song(&official, never);
        assert_eq!((n.title.as_str(), n.album.as_deref(), n.year), ("Lay Me Down", Some("In the Lonely Hour"), Some(2014)));
        let vevo = VideoInfo { title: Some("Sam Smith - Lay Me Down (Official Video)".into()), channel: Some("SamSmithVEVO".into()), ..Default::default() };
        assert_eq!(name_song(&vevo, never).file_stem(), "Sam Smith - Lay Me Down");
        // Unsure, and Jev can't be reached: the rules' guess, marked.
        let fan = VideoInfo { title: Some("Hello - Adele".into()), channel: Some("Dan Music".into()), ..Default::default() };
        let n = name_song(&fan, |_, _, _| Err("offline".into()));
        assert_eq!((n.title.as_str(), n.sure), ("Adele", false));
    }

    #[test]
    fn capitals_are_tidied_but_styled_words_kept() {
        assert_eq!(tidy_case("lay me Down"), "Lay Me Down");
        assert_eq!(tidy_case("LAY ME DOWN"), "Lay Me Down");
        assert_eq!(tidy_case("don't stop (acoustic)"), "Don't Stop (Acoustic)");
        assert_eq!(tidy_case("one dance ft. wizkid"), "One Dance ft. Wizkid");
        assert_eq!(tidy_case("my iPhone and DNA"), "My iPhone And DNA");
        assert_eq!(tidy_case("1999"), "1999");
    }

    #[test]
    fn names_from_titles_get_tidy_capitals_but_youtube_data_does_not() {
        let messy = VideoInfo { title: Some("sam smith - lay me Down (Lyrics)".into()), channel: Some("SamSmithVEVO".into()), ..Default::default() };
        let n = name_song(&messy, |_, _, _| Err("offline".into()));
        assert_eq!((n.title.as_str(), n.artist.as_deref()), ("Lay Me Down", Some("Sam Smith")));
        let official = VideoInfo { track: Some("bad guy".into()), artist: Some("Billie Eilish".into()), ..Default::default() };
        assert_eq!(name_song(&official, |_, _, _| Err("unused".into())).title, "bad guy");
    }

    #[test]
    fn quality_notes_go_and_song_notes_follow_the_title() {
        assert!(is_quality("128K") && is_quality("320 kbps") && is_quality("720P") && !is_quality("1999") && !is_quality("Live"));
        // Underscores for spaces, a quality note, and a cover note on the artist's side; the order is a guess.
        let parsed = parse("_Unwritten__-_Natasha_Bedingfield_(Alex_Goot,_Andie_Case,_KHS_Cover)_(128K)", None);
        let n = decide(&parsed, &answers(Some(("Unwritten", 0.99)), Some(("Natasha Bedingfield", 0.98)), 0.8, 0.0, &[]));
        assert_eq!((n.title.as_str(), n.artist.as_deref(), n.sure), ("Unwritten (Alex Goot, Andie Case, KHS Cover)", Some("Natasha Bedingfield"), true));
    }

    #[test]
    fn file_names() {
        let n = SongName { title: "Lay Me Down".into(), artist: Some("Sam Smith".into()), album: None, year: None, sure: true };
        assert_eq!(n.file_stem(), "Sam Smith - Lay Me Down");
    }
}
