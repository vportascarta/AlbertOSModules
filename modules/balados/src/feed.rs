//! Lecture d'un flux RSS et de ses chapitres.

use roxmltree::{Document, Node, ParsingOptions};
use serde_json::{Value, json};

use crate::traductions::tr;

const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";
/// Chapitres écrits dans le flux même, le format de Podlove.
const PODLOVE: &str = "http://podlove.org/simple-chapters";
/// Épisodes gardés par balado.
const EPISODES: usize = 300;
/// Signes gardés d'un titre.
const LONGEST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feed {
    pub title: String,
    pub cover: String,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Episode {
    /// Identifiant qui dure : il ne dépend que du flux et de l'épisode.
    pub key: String,
    pub title: String,
    pub url: String,
    /// Publication, en secondes depuis 1970 ; 0 si elle est inconnue.
    pub time: i64,
    /// Durée en secondes ; 0 si elle est inconnue.
    pub length: i64,
    pub cover: String,
    /// Adresse d'un fichier de chapitres, ou les chapitres en JSON s'ils sont dans le flux.
    pub chapters: String,
}

/// Lit le flux trouvé à `address`.
pub fn read(address: &str, xml: &str) -> Result<Feed, String> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let wrong = || tr("cette adresse ne mène pas à un flux RSS de balado").to_owned();
    let document = Document::parse_with_options(xml.trim_start_matches('\u{feff}').trim(), options)
        .map_err(|_| wrong())?;
    let channel = child(document.root_element(), "channel").ok_or_else(wrong)?;
    let items = channel
        .children()
        .filter(|node| node.tag_name().name() == "item");
    let mut episodes: Vec<Episode> = items.filter_map(|item| episode(address, item)).collect();
    if episodes.is_empty() {
        return Err(tr("ce flux n'a aucun épisode à écouter").to_owned());
    }
    // Le plus récent d'abord, même si le flux est dans l'autre sens.
    episodes.sort_by_key(|episode| std::cmp::Reverse(episode.time));
    episodes.truncate(EPISODES);
    let image = child(channel, "image").and_then(|image| child(image, "url"));
    Ok(Feed {
        title: text(channel, "title"),
        cover: art(channel)
            .unwrap_or_else(|| image.map_or_else(String::new, |url| words(url.text()))),
        episodes,
    })
}

fn episode(address: &str, item: Node<'_, '_>) -> Option<Episode> {
    let sound = item.children().find(|node| {
        let kind = node.attribute("type").unwrap_or("audio/");
        node.tag_name().name() == "enclosure"
            && (kind.starts_with("audio/") || kind.starts_with("video/"))
    })?;
    let url = sound.attribute("url")?.trim().to_owned();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let guid = Some(text(item, "guid")).filter(|guid| !guid.is_empty());
    let title = text(item, "title");
    Some(Episode {
        key: key(address, guid.as_deref().unwrap_or(&url)),
        title: if title.is_empty() {
            tr("Sans titre").to_owned()
        } else {
            title
        },
        time: date(&text(item, "pubDate")).unwrap_or(0),
        length: length(&words(
            item.children()
                .find(|node| node.has_tag_name((ITUNES, "duration")))
                .and_then(|node| node.text()),
        )),
        cover: art(item).unwrap_or_default(),
        chapters: chapters(item),
        url,
    })
}

/// Premier enfant de ce nom, sans espace de noms : `title` n'est pas `itunes:title`.
fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|one| one.tag_name().name() == name && one.tag_name().namespace().is_none())
}

fn text(node: Node<'_, '_>, name: &str) -> String {
    words(child(node, name).and_then(|one| one.text()))
}

/// Une seule ligne, sans espaces en trop.
fn words(text: Option<&str>) -> String {
    let words = text.unwrap_or_default().split_whitespace();
    let line = words.collect::<Vec<_>>().join(" ");
    line.chars().take(LONGEST).collect()
}

fn art(node: Node<'_, '_>) -> Option<String> {
    let image = node
        .children()
        .find(|one| one.has_tag_name((ITUNES, "image")))?;
    image.attribute("href").map(|url| url.trim().to_owned())
}

/// `<podcast:chapters>`, dont l'adresse d'espace de noms varie d'un flux à l'autre, ou
/// `<psc:chapters>`.
fn chapters(item: Node<'_, '_>) -> String {
    let mut found = item
        .children()
        .filter(|node| node.tag_name().name() == "chapters");
    let Some(node) = found.next() else {
        return String::new();
    };
    if node.tag_name().namespace() != Some(PODLOVE) {
        return node.attribute("url").unwrap_or_default().trim().to_owned();
    }
    let marks = node.children().filter_map(|one| {
        let start = clock(one.attribute("start")?)?;
        Some(json!({ "title": words(one.attribute("title")), "start": start }))
    });
    let marks: Vec<Value> = marks.collect();
    Value::from(marks).to_string()
}

/// Chapitres d'un fichier JSON du projet Podcasting 2.0.
pub fn marks(file: &Value) -> Vec<Value> {
    let all = file["chapters"].as_array().map_or(&[][..], Vec::as_slice);
    all.iter()
        // « toc: false » : un repère pour une image, pas un chapitre.
        .filter(|one| one["toc"] != json!(false))
        .filter_map(|one| {
            let start = one["startTime"].as_f64().filter(|start| *start >= 0.0)?;
            Some(json!({ "title": words(one["title"].as_str()), "start": start }))
        })
        .collect()
}

/// Identifiant court et stable (FNV-1a, 64 bits).
fn key(address: &str, guid: &str) -> String {
    let bytes = address.bytes().chain([0]).chain(guid.bytes());
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Secondes de « 1:02:03.5 », « 62:03 » ou « 3723 ».
fn clock(text: &str) -> Option<f64> {
    text.trim().split(':').try_fold(0.0, |total, part| {
        Some(total * 60.0 + part.parse::<f64>().ok()?)
    })
}

#[expect(clippy::cast_possible_truncation, reason = "borné à une semaine")]
fn length(text: &str) -> i64 {
    clock(text).map_or(0, |seconds| seconds.clamp(0.0, 604_800.0) as i64)
}

/// Moment d'une date de courriel, comme « Fri, 11 Dec 2026 20:44:21 +0000 ».
fn date(text: &str) -> Option<i64> {
    const MONTHS: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
    let text = text.split_once(',').map_or(text, |(_, rest)| rest);
    let mut parts = text.split_whitespace();
    let day: i64 = parts.next()?.parse().ok()?;
    let month = parts.next()?.get(..3)?.to_ascii_lowercase();
    let month = i64::try_from(MONTHS.find(&month)? / 3).ok()? + 1;
    let year: i64 = parts.next()?.parse().ok()?;
    let mut time = parts.next().unwrap_or("0:0").split(':');
    let mut part = || time.next().map_or(Some(0), |part| part.parse::<i64>().ok());
    let (hour, minute, second) = (part()?, part()?, part()?);
    // « -0500 » ; un nom de fuseau est pris pour l'heure universelle.
    let zone: i64 = parts.next().and_then(|zone| zone.parse().ok()).unwrap_or(0);
    let ahead = (zone / 100) * 3_600 + (zone % 100) * 60;
    Some(days(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second - ahead)
}

/// Jours depuis 1970 d'une date du calendrier.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, rest) = (year.div_euclid(400), year.rem_euclid(400));
    let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + rest * 365 + rest / 4 - rest / 100 + in_year - 719_468
}

/// Date seule, comme « 2026-12-11 ».
pub fn day(time: i64) -> String {
    let shifted = time.div_euclid(86_400) + 719_468;
    let (era, in_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let year = (in_era - in_era / 1_460 + in_era / 36_524 - in_era / 146_096) / 365;
    let in_year = in_era - (365 * year + year / 4 - year / 100);
    let march = (5 * in_year + 2) / 153;
    let (day, month) = (in_year - (153 * march + 2) / 5 + 1, (march + 2) % 12 + 1);
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vrai flux du balado « Podcasting 2.0 », raccourci, avec un épisode sans son.
    const FEED: &str = include_str!("../essais/flux.xml");

    #[test]
    fn lit_un_vrai_flux() {
        let feed = read("https://feeds.podcastindex.org/pc20.xml", FEED).unwrap();
        assert_eq!(feed.title, "Podcasting 2.0");
        assert!(feed.cover.starts_with("https://noagendaassets.com/"));
        let titles: Vec<_> = feed.episodes.iter().map(|one| one.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Episode 280: \"Cridle Tickle\"", "Épisode en Podlove"],
            "le plus récent d'abord, sans celui qui n'a pas de son"
        );
        let last = &feed.episodes[0];
        assert_eq!(
            (day(last.time).as_str(), last.length),
            ("2026-12-11", 5_494)
        );
        assert!(last.chapters.ends_with("PC20-280-Chapters.json"));
        let marks: Value = serde_json::from_str(&feed.episodes[1].chapters).unwrap();
        assert_eq!(marks[1], json!({ "title": "Suite", "start": 90.5 }));
    }

    #[test]
    fn un_identifiant_dure_et_ne_se_confond_pas() {
        let read = |address: &str| read(address, FEED).unwrap().episodes[0].key.clone();
        assert_eq!(read("https://a.ca/f"), read("https://a.ca/f"));
        assert_ne!(read("https://a.ca/f"), read("https://b.ca/f"));
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_un_flux() {
        read("https://a.ca", "<html><body>Bonjour</body></html>").unwrap_err();
        read("https://a.ca", "pas du XML").unwrap_err();
        read(
            "https://a.ca",
            "<rss><channel><title>Vide</title></channel></rss>",
        )
        .unwrap_err();
    }

    #[test]
    fn lit_les_dates_et_les_durees() {
        assert_eq!(date("Thu, 01 Jan 1970 00:00:10 GMT"), Some(10));
        assert_eq!(date("1 Jan 1970 00:00:00 -0500"), Some(18_000));
        assert_eq!(date("hier"), None);
        assert_eq!(
            (length("1:02:03"), length("3723"), length("bientôt")),
            (3_723, 3_723, 0)
        );
        assert_eq!(day(951_782_400), "2000-02-29");
    }

    #[test]
    fn garde_les_chapitres_de_la_table() {
        let file = json!({ "chapters": [
            { "startTime": 0, "title": "Départ" },
            { "startTime": 12, "title": "Une image", "toc": false },
            { "startTime": 65.5 },
        ]});
        let all = marks(&file);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1], json!({ "title": "", "start": 65.5 }));
        assert!(marks(&json!("rien")).is_empty());
    }
}
