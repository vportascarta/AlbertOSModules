//! Balados pour la page Média : des flux RSS choisis par la personne, un dossier chacun.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod feed;
mod store;

use bindings::albertos::module::{http, log};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use feed::Feed;
use serde_json::{Value, json};
use store::{Found, PAGE, Show};
use traductions::{all, speak, tr};

/// Balados suivis, au plus.
const SHOWS: usize = 50;
/// Âge, en secondes, à partir duquel un flux est relu.
const STALE: i64 = 3_600;
/// Redirections suivies : les services d'écoute en mettent plusieurs à la file.
const HOPS: usize = 8;

struct Balados;

impl Guest for Balados {
    fn describe() -> String {
        json!({
            "id": "albertos.balados",
            "name": all("Balados"),
            "author": "AlbertOS",
            "category": "media",
            "icon": "headphones",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Tes balados, par leur flux RSS, avec leurs chapitres."),
            "permissions": [
                { "name": "http", "why": all("Lire tes balados : leurs épisodes, images et chapitres sont chez divers hébergeurs"),
                  "hosts": ["https://*"] },
                { "name": "media", "why": all("Jouer les épisodes : certains hébergeurs ne les chiffrent pas"),
                  "hosts": ["https://*", "http://*"] },
                { "name": "database", "why": all("Garder tes balados") },
            ],
            "settings": [],
            "lists": [{
                "name": "shows",
                "title": all("Mes balados"),
                "hint": all("Colle l'adresse du flux RSS, que la plupart des balados donnent sur leur site. Chacun devient un dossier de la page Média."),
                "fields": [
                    { "key": "url", "label": all("Adresse du flux RSS"), "kind": "url", "for": ["http", "media"], "required": true },
                    { "key": "title", "label": all("Nom, celui du balado si tu n'écris rien") },
                ],
            }],
            "media": { "source": { "title": all("Balados"), "icon": "headphones", "search": true, "browse": true } },
            // Un flux à la fois : chacun est ainsi relu sans retenir le module.
            "refresh_seconds": 300,
            "tools": [],
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        speak(config["language"].as_str().unwrap_or("fr"));
        store::open()
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        let page = usize::try_from(args["page"].as_u64().unwrap_or(0)).unwrap_or(0);
        let text = |key: &str| args[key].as_str().unwrap_or_default().trim();
        let answer = match tool.as_str() {
            "@media/browse" => browse(text("folder"), page)?,
            "@media/search" => search(text("text"), page)?,
            "@media/resolve" => resolve(text("item"))?,
            _ => match tool.strip_prefix("@shows/") {
                Some(gesture) => edit(gesture, &args)?,
                None => return Err(format!("{}{tool}", tr("outil inconnu : "))),
            },
        };
        Ok(Reply {
            summary: answer.to_string(),
            widgets: "[]".to_owned(),
            images: Vec::new(),
        })
    }

    fn refresh() -> Result<String, String> {
        let oldest = store::shows()?.into_iter().min_by_key(|show| show.read);
        if let Some(show) = oldest {
            update(&show)?;
        }
        Ok("[]".to_owned())
    }

    fn on_action(_id: String) -> Result<(), String> {
        Ok(())
    }

    fn on_message(_socket: u32, _message: String) -> bool {
        false
    }

    fn on_close(_socket: u32) {}

    fn on_response(
        _request: u32,
        _answer: Result<bindings::albertos::module::http::Response, String>,
    ) -> bool {
        false
    }

    fn on_permission(_name: String, _granted: bool) -> bool {
        false
    }

    fn on_credential(_need: String, _credential: Option<String>) -> bool {
        false
    }

    fn on_task(_task: u32, _outcome: Outcome, _answer: String) -> bool {
        false
    }

    fn run(_name: String, _args: String) -> Result<String, String> {
        Ok(String::new())
    }
}

bindings::export!(Balados with_types_in bindings);

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("{}{}{error}", tr("réponse illisible"), tr(" : ")))
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// Lit `url` en suivant ses redirections, que l'hôte laisse au module.
fn get(url: &str) -> Result<String, String> {
    let headers = [("User-Agent".to_owned(), "AlbertOS".to_owned())];
    let mut url = url.to_owned();
    for _ in 0..HOPS {
        let answer = http::fetch("GET", &url, &headers, None)?;
        if (300..400).contains(&answer.status) {
            let mut lines = answer.headers.iter();
            let next = lines.find(|(name, _)| name.eq_ignore_ascii_case("location"));
            let next = next.ok_or_else(|| format!("HTTP {}", answer.status))?;
            url = joined(&url, &next.1);
        } else if answer.status == 200 {
            return Ok(String::from_utf8_lossy(&answer.body).into_owned());
        } else {
            return Err(format!("HTTP {}", answer.status));
        }
    }
    Err(tr("trop de redirections").to_owned())
}

/// Adresse où mène `next`, qui peut n'être qu'un chemin.
fn joined(from: &str, next: &str) -> String {
    if next.contains("://") {
        return next.to_owned();
    }
    let (scheme, rest) = from.split_once("://").unwrap_or(("https", from));
    if let Some(host) = next.strip_prefix("//") {
        return format!("{scheme}://{host}");
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if next.starts_with('/') {
        return format!("{scheme}://{host}{next}");
    }
    let path = rest[host.len()..].split(['?', '#']).next();
    let folder = path
        .and_then(|path| path.rsplit_once('/'))
        .map_or("", |one| one.0);
    format!("{scheme}://{host}{folder}/{next}")
}

fn load(url: &str) -> Result<Feed, String> {
    let xml = get(url).map_err(|error| {
        log::write(&format!("{url} : {error}"));
        tr("ce balado ne répond pas : {reason}").replace("{reason}", &error)
    })?;
    feed::read(url, &xml)
}

/// Relit un flux s'il date. En panne, ses épisodes déjà connus restent.
fn update(show: &Show) -> Result<(), String> {
    let now = now();
    if (0..STALE).contains(&(now - show.read)) {
        return Ok(());
    }
    match load(&show.url) {
        Ok(feed) => store::fill(show.id, &feed, now),
        Err(error) if show.read == 0 => Err(error),
        Err(_) => store::missed(show.id, now),
    }
}

fn folder(id: &str, title: &str, cover: &str) -> Value {
    json!({ "id": id, "title": title, "cover": cover, "folder": true })
}

fn browse(place: &str, page: usize) -> Result<Value, String> {
    let shows = store::shows()?;
    if place.is_empty() {
        let mut items = Vec::new();
        if shows.len() > 1 {
            items.push(folder("latest", tr("Derniers épisodes"), ""));
        }
        let each = shows.iter();
        items.extend(
            each.map(|show| folder(&format!("show/{}", show.id), &show.title, &show.cover)),
        );
        return Ok(json!({ "items": items, "more": false }));
    }
    if place == "latest" {
        return Ok(listing(&store::latest(page)?, true));
    }
    let id = place.strip_prefix("show/").and_then(|id| id.parse().ok());
    let show = shows.iter().find(|show| Some(show.id) == id);
    let show = show.ok_or_else(|| tr("ce balado n'est plus suivi").to_owned())?;
    if page == 0 {
        update(show)?;
    }
    Ok(listing(&store::episodes(show.id, page)?, false))
}

fn search(text: &str, page: usize) -> Result<Value, String> {
    let found = if text.is_empty() {
        Vec::new()
    } else {
        store::search(text, page)?
    };
    Ok(listing(&found, true))
}

/// Épisodes à montrer ; `named` ajoute le balado, quand ils viennent de plusieurs.
fn listing(found: &[Found], named: bool) -> Value {
    let items: Vec<Value> = found
        .iter()
        .take(PAGE)
        .map(|found| {
            json!({
                "id": found.episode.key,
                "title": found.episode.title,
                "subtitle": about(found, named),
                "cover": found.episode.cover,
            })
        })
        .collect();
    json!({ "items": items, "more": found.len() > PAGE })
}

/// « Podcasting 2.0 · 2026-12-11 · 92 min ».
fn about(found: &Found, named: bool) -> String {
    let episode = &found.episode;
    let mut parts = Vec::new();
    if named {
        parts.push(found.show.clone());
    }
    if episode.time > 0 {
        parts.push(feed::day(episode.time));
    }
    if episode.length >= 60 {
        parts.push(format!("{} min", (episode.length + 30) / 60));
    }
    parts.join(" · ")
}

fn resolve(item: &str) -> Result<Value, String> {
    let found = store::episode(item)?;
    let found = found.ok_or_else(|| tr("cet épisode n'est plus dans le flux").to_owned())?;
    let episode = &found.episode;
    Ok(json!({
        "url": episode.url,
        "genre": "podcast",
        "title": episode.title,
        "subtitle": found.show,
        "cover": episode.cover,
        "chapters": chapters(&episode.chapters),
    }))
}

/// Chapitres d'un épisode ; une panne n'empêche pas de l'écouter.
fn chapters(known: &str) -> Vec<Value> {
    if known.starts_with('[') {
        return serde_json::from_str(known).unwrap_or_default();
    }
    if known.is_empty() {
        return Vec::new();
    }
    match get(known).and_then(|file| parse(&file)) {
        Ok(file) => feed::marks(&file),
        Err(error) => {
            log::write(&format!("chapitres : {error}"));
            Vec::new()
        }
    }
}

/// Répond à la page d'administration.
fn edit(gesture: &str, args: &Value) -> Result<Value, String> {
    let id = args["id"].as_str().and_then(|id| id.parse::<i64>().ok());
    let value = |key: &str| {
        let text = args["values"][key].as_str().unwrap_or_default();
        text.trim().to_owned()
    };
    match gesture {
        "list" => {
            let rows = store::shows()?.into_iter().map(|show| {
                json!({
                    "id": show.id.to_string(),
                    "title": show.title,
                    "detail": show.url,
                    "values": { "url": show.url, "title": show.title },
                })
            });
            Ok(rows.collect())
        }
        "check" => {
            let url = value("url");
            let feed = load(&url)?;
            let count = feed.episodes.len().to_string();
            let note = tr("{title} : {count} épisodes, le dernier est « {last} ».")
                .replace("{title}", &feed.title)
                .replace("{count}", &count)
                .replace("{last}", &feed.episodes[0].title);
            let title = Some(value("title")).filter(|title| !title.is_empty());
            Ok(json!({
                "note": note,
                "values": { "url": url, "title": title.unwrap_or(feed.title) },
            }))
        }
        "save" => {
            let (url, title) = (value("url"), value("title"));
            let shows = store::shows()?;
            if shows
                .iter()
                .any(|show| show.url == url && Some(show.id) != id)
            {
                return Err(tr("ce balado est déjà suivi").to_owned());
            }
            if id.is_none() && shows.len() >= SHOWS {
                return Err(tr("cinquante balados au plus").to_owned());
            }
            let feed = load(&url)?;
            let title = if title.is_empty() {
                &feed.title
            } else {
                &title
            };
            let id = store::save(id, &url, title)?;
            store::fill(id, &feed, now())?;
            Ok(json!({ "id": id.to_string() }))
        }
        "delete" => {
            store::remove(id.ok_or_else(|| tr("ce balado n'est plus suivi").to_owned())?)?;
            Ok(json!({}))
        }
        _ => Err(tr("action inconnue").to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suit_une_redirection_de_toute_forme() {
        let from = "https://a.ca/rss/flux.xml?x=1/2";
        assert_eq!(joined(from, "https://b.ca/f"), "https://b.ca/f");
        assert_eq!(joined(from, "//b.ca/f"), "https://b.ca/f");
        assert_eq!(joined(from, "/f"), "https://a.ca/f");
        assert_eq!(joined(from, "autre.xml"), "https://a.ca/rss/autre.xml");
        assert_eq!(joined("http://a.ca", "f"), "http://a.ca/f");
    }

    #[test]
    fn dit_d_ou_vient_un_episode() {
        let found = Found {
            show: "Podcasting 2.0".to_owned(),
            episode: feed::Episode {
                time: 1_797_021_277,
                length: 5_494,
                ..feed::Episode::default()
            },
        };
        assert_eq!(about(&found, true), "Podcasting 2.0 · 2026-12-11 · 92 min");
        assert_eq!(about(&Found::default(), false), "");
    }

    #[test]
    fn la_suite_existe_si_un_de_plus_est_trouve() {
        let all = vec![Found::default(); PAGE + 1];
        let shown = listing(&all, false);
        assert_eq!(shown["items"].as_array().unwrap().len(), PAGE);
        assert_eq!(shown["more"], true);
        assert_eq!(listing(&all[1..], false)["more"], false);
    }
}
