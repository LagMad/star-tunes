//! Asking Jev (TypeSafe's model, https://docs.typesafe.ai) the questions that settle a song's name. Jev answers
//! typed questions with probabilities: a Choice picks one of the options given, a Noul says how likely a statement
//! is true. The decisions made from the answers are in `titles::decide`; this file only asks.

use serde_json::{json, Map, Value};
use std::time::Duration;

use crate::titles::{unsure_notes, Answers, Parsed};

const URL: &str = "https://api.typesafe.ai/v1/systemone";

/// The TypeSafe key: the `TYPESAFE_API_KEY` environment variable, or the one built in from the project's `.env`.
fn key() -> Option<String> {
    std::env::var("TYPESAFE_API_KEY").ok().or_else(|| option_env!("TYPESAFE_API_KEY").map(String::from)).filter(|k| !k.trim().is_empty())
}

/// A Choice's options: each piece of text as an option, by its own name (no duplicates).
fn options(names: &[&str]) -> Value {
    let mut map = Map::new();
    for name in names {
        map.insert((*name).to_string(), Value::Null);
    }
    Value::Object(map)
}

/// The request: the video's title and channel, and every question at once (they're answered side by side).
fn request(title: &str, channel: &str, parsed: &Parsed) -> Value {
    let pieces: Vec<&str> = parsed.pieces.iter().map(|p| p.text.as_str()).collect();
    let mut questions = Map::new();
    if pieces.len() > 1 {
        questions.insert(
            "title_piece".into(),
            json!({ "type": "choice", "instructions": "Which part of `video_title` is the name of the song?", "criteria": options(&pieces) }),
        );
    }
    // Without a channel (a file's own name, with no tags) there's nothing to ask about it.
    let mut performers = pieces.clone();
    if !channel.is_empty() {
        performers.push(channel);
    }
    questions.insert(
        "artist_piece".into(),
        json!({ "type": "choice", "instructions": "Which of these is the singer or band who performs the song in `video_title`?", "criteria": options(&performers) }),
    );
    // These two tell the code when none of the options above is right.
    questions.insert(
        "names_artist".into(),
        json!({
            "type": "noul",
            "instructions": "Does `video_title` name the singer or band who performs the song?",
            "criteria": {
                "true": "The title includes the performer's name, as in \"Sam Smith - Lay Me Down\"",
                "false": "The title gives only the song's name and notes about the upload, as in \"Lay Me Down (Lyrics)\""
            }
        }),
    );
    if !channel.is_empty() {
        questions.insert(
            "channel_is_artist".into(),
            json!({
                "type": "noul",
                "instructions": "Is `channel` the singer or band who performs the song in `video_title`?",
                "criteria": {
                    "true": "The channel is the performer's own, or their official music channel",
                    "false": "The channel is someone else's, such as a lyrics channel, a record label or a fan who uploads songs"
                }
            }),
        );
    }
    for (i, note) in unsure_notes(parsed).iter().enumerate() {
        questions.insert(
            format!("note_{i}"),
            json!({
                "type": "noul",
                "instructions": format!("In `video_title`, is \"{note}\" part of the song's name?"),
                "criteria": {
                    "true": "It names a version of the song, such as a remix, a live recording, a guest singer or the film it is from",
                    "false": "It describes the upload, such as its length, sound effects, quality or lyrics"
                }
            }),
        );
    }
    json!({ "model": "jev-latest", "state": { "video_title": title, "channel": channel }, "questions": questions })
}

/// Read the answers. Anything missing is an error: a failed answer must never count as a "no".
fn read_answers(body: &Value, notes: usize) -> Result<Answers, String> {
    let a = &body["answers"];
    let noul = |name: &str| a[name]["noul"].as_f64().ok_or_else(|| format!("Jev's answer has no \"{name}\"."));
    let choice = |name: &str| -> Option<(String, f64)> {
        let picked = a[name]["choice"].as_str()?;
        Some((picked.to_string(), a[name]["probabilities"][picked].as_f64()?))
    };
    Ok(Answers {
        title_piece: choice("title_piece"),
        artist_piece: choice("artist_piece"),
        names_artist: noul("names_artist")?,
        // Not asked when there is no channel.
        channel_is_artist: if a.get("channel_is_artist").is_some() { noul("channel_is_artist")? } else { 0.0 },
        notes: (0..notes).map(|i| noul(&format!("note_{i}"))).collect::<Result<_, _>>()?,
    })
}

/// Ask Jev about one title. Fails without a key or a connection; the caller then keeps the rules' guess.
pub fn ask(title: &str, channel: &str, parsed: &Parsed) -> Result<Answers, String> {
    let key = key().ok_or("No TypeSafe key.")?;
    let response = ureq::post(URL)
        .set("Authorization", &format!("Bearer {key}"))
        .timeout(Duration::from_secs(20))
        .send_json(request(title, channel, parsed))
        .map_err(|e| format!("Couldn't reach Jev: {e}"))?;
    let body: Value = response.into_json().map_err(|e| format!("Couldn't read Jev's answer: {e}"))?;
    read_answers(&body, unsure_notes(parsed).len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::titles::parse;

    #[test]
    fn asks_about_every_piece_the_channel_and_each_unsure_note() {
        let parsed = parse("Sam Smith - Lay Me Down (1 Hour)", Some("Loop Land"));
        let req = request("Sam Smith - Lay Me Down (1 Hour)", "Loop Land", &parsed);
        let q = &req["questions"];
        assert_eq!(req["state"]["channel"], "Loop Land");
        assert!(q["title_piece"]["criteria"].get("Lay Me Down").is_some());
        assert!(q["artist_piece"]["criteria"].get("Loop Land").is_some());
        assert!(q["note_0"]["instructions"].as_str().unwrap().contains("(1 Hour)"));
        assert!(q.get("note_1").is_none());
    }

    #[test]
    fn reads_answers_and_rejects_incomplete_ones() {
        let body = json!({ "answers": {
            "title_piece": { "type": "choice", "choice": "Lay Me Down", "probabilities": { "Lay Me Down": 0.98, "Sam Smith": 0.02 } },
            "artist_piece": { "type": "choice", "choice": "Sam Smith", "probabilities": { "Sam Smith": 0.97, "Lay Me Down": 0.03 } },
            "names_artist": { "type": "noul", "noul": 0.96 },
            "channel_is_artist": { "type": "noul", "noul": 0.03 },
            "note_0": { "type": "noul", "noul": 0.05 }
        }});
        let a = read_answers(&body, 1).unwrap();
        assert_eq!(a.title_piece, Some(("Lay Me Down".to_string(), 0.98)));
        assert_eq!(a.notes, [0.05]);
        assert!(read_answers(&body, 2).is_err());
        assert!(read_answers(&json!({ "detail": "bad" }), 0).is_err());
    }
}

/// Calls the real Jev with the key from `.env`; run it by hand with `cargo test live -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    use crate::titles::{name_song, VideoInfo};

    #[test]
    #[ignore = "calls the TypeSafe API"]
    fn live_names() {
        for (title, channel) in [
            ("Rick Astley - Never Gonna Give You Up (Official Video) (4K Remaster)", "Rick Astley"),
            ("Lay Me Down - Sam Smith (Lyrics)", "7clouds"),
            ("Perfect (Lyrics)", "Dan Music"),
            ("_Unwritten__-_Natasha_Bedingfield_(Alex_Goot,_Andie_Case,_KHS_Cover)_(128K)", ""),
        ] {
            let info = VideoInfo { title: Some(title.into()), channel: Some(channel.into()), ..Default::default() };
            let asked = super::ask(title, channel, &crate::titles::parse(title, Some(channel)));
            println!("{title} -> {:?}\n   answers: {:?}", name_song(&info, super::ask), asked.map(|a| (a.names_artist, a.channel_is_artist, a.notes)));
        }
    }
}
