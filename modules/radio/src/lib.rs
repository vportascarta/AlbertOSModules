//! Radios du monde entier pour la page Média, par l'annuaire libre Radio Browser (sans clé).
//!
//! Le module cherche et donne une adresse ; AlbertOS joue. Il n'a pas d'outil à lui : la voix
//! passe par ceux de la page Média, qui interrogent chaque source.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod api;
mod mine;
mod station;

use std::cell::RefCell;
use std::collections::BTreeMap;

use api::Wish;
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use serde_json::{Value, json};
use station::{Station, merge};
use traductions::{all, speak, tr};

/// Stations par page.
const PAGE: usize = 50;
/// Stations du pays montrées avant celles du monde.
const NEAR: usize = 20;
/// Stations dont l'adresse reste en mémoire, pour jouer sans redemander.
const KNOWN: usize = 500;

/// Langues proposées, chacune sous son propre nom.
const LANGUAGES: [(&str, &str); 14] = [
    ("Français", "french"),
    ("English", "english"),
    ("Español", "spanish"),
    ("Italiano", "italian"),
    ("Português", "portuguese"),
    ("Deutsch", "german"),
    ("Nederlands", "dutch"),
    ("Polski", "polish"),
    ("Ελληνικά", "greek"),
    ("Русский", "russian"),
    ("Українська", "ukrainian"),
    ("العربية", "arabic"),
    ("中文", "chinese"),
    ("日本語", "japanese"),
];

thread_local! {
    /// Code du pays, vide pour le monde entier.
    static COUNTRY: RefCell<String> = const { RefCell::new(String::new()) };
    static SEEN: RefCell<BTreeMap<String, Station>> = const { RefCell::new(BTreeMap::new()) };
}

struct Radio;

impl Guest for Radio {
    fn describe() -> String {
        json!({
            "id": "albertos.radio",
            "name": all("Radios"),
            "author": "AlbertOS",
            "category": "media",
            "icon": "radio",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Des dizaines de milliers de radios du monde entier, par l'annuaire libre Radio Browser."),
            "permissions": [
                { "name": "http", "why": all("Chercher des stations"), "hosts": api::SERVERS },
                { "name": "media", "why": all("Jouer la station choisie : chacune a son adresse"),
                  "hosts": ["https://*", "http://*"] },
                { "name": "database", "why": all("Garder tes stations") },
            ],
            "settings": [{
                "key": "country",
                "label": all("Pays, en deux lettres (CA, FR, US) ; vide pour le monde entier"),
                "default": "CA",
            }],
            "lists": [mine::list()],
            "media": { "source": { "title": all("Radios"), "icon": "radio", "search": true, "browse": true } },
            "tools": [],
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        speak(config["language"].as_str().unwrap_or("fr"));
        COUNTRY.set(country(config["country"].as_str().unwrap_or_default())?);
        mine::open()
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        let page = usize::try_from(args["page"].as_u64().unwrap_or(0)).unwrap_or(0);
        let text = |key: &str| args[key].as_str().unwrap_or_default().trim();
        let answer = match tool.as_str() {
            "@media/browse" => browse(text("folder"), page)?,
            "@media/search" => search(text("text"), page)?,
            "@media/resolve" => resolve(text("item"))?,
            _ => match tool.strip_prefix("@stations/") {
                Some(gesture) => mine::answer(gesture, &args)?,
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

bindings::export!(Radio with_types_in bindings);

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("{}{}{error}", tr("réponse illisible"), tr(" : ")))
}

/// Code de pays saisi, en majuscules.
fn country(typed: &str) -> Result<String, String> {
    let code = typed.trim().to_ascii_uppercase();
    if code.is_empty() || (code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase())) {
        Ok(code)
    } else {
        Err(tr("le pays s'écrit en deux lettres, comme CA ou FR").to_owned())
    }
}

fn folder(id: &str, title: &str) -> Value {
    json!({ "id": id, "title": title, "folder": true })
}

fn browse(place: &str, page: usize) -> Result<Value, String> {
    let home = COUNTRY.with_borrow(Clone::clone);
    let items = match place.split_once('/').unwrap_or((place, "")) {
        ("", _) => {
            let mut items = Vec::new();
            if !mine::stations()?.is_empty() {
                items.push(folder("mine", tr("Mes stations")));
            }
            if !home.is_empty() {
                items.push(folder("near", tr("Les plus écoutées du pays")));
            }
            items.push(folder("world", tr("Les plus écoutées du monde")));
            items.push(folder("genre", tr("Par genre")));
            items.push(folder("language", tr("Par langue")));
            items
        }
        ("mine", _) => mine::stations()?.iter().map(Station::entry).collect(),
        ("genre", "") => genres(),
        ("language", "") => LANGUAGES
            .iter()
            .map(|(name, code)| folder(&format!("language/{code}"), name))
            .collect(),
        ("near", _) => {
            let wish = Wish {
                country: &home,
                ..Wish::default()
            };
            return one(wish, page);
        }
        ("world", _) => return one(Wish::default(), page),
        ("language", language) => {
            let wish = Wish {
                language,
                ..Wish::default()
            };
            return one(wish, page);
        }
        ("genre", tag) => {
            let wish = Wish {
                tag,
                ..Wish::default()
            };
            return near_first(wish, &home, page);
        }
        _ => return Err(tr("ce dossier n'existe plus").to_owned()),
    };
    Ok(json!({ "items": items, "more": false }))
}

/// Genres proposés : le nom affiché, et celui du service.
fn known_genres() -> [(&'static str, &'static str); 18] {
    [
        (tr("Actualités"), "news"),
        (tr("Ambiance"), "ambient"),
        (tr("Années 80"), "1980s"),
        (tr("Années 90"), "1990s"),
        (tr("Blues"), "blues"),
        (tr("Chansons d'hier"), "oldies"),
        (tr("Classique"), "classical"),
        (tr("Country"), "country"),
        (tr("Dance"), "dance"),
        (tr("Débats"), "talk"),
        (tr("Électronique"), "electronic"),
        (tr("Folk"), "folk"),
        (tr("Hip-hop"), "hip hop"),
        (tr("Jazz"), "jazz"),
        (tr("Metal"), "metal"),
        (tr("Pop"), "pop"),
        (tr("Reggae"), "reggae"),
        (tr("Rock"), "rock"),
    ]
}

/// Genres, dans l'ordre alphabétique de la langue affichée.
fn genres() -> Vec<Value> {
    let mut named = known_genres();
    // « Électronique » se range avec les E.
    named.sort_by_key(|(name, _)| name.replace(['É', 'é'], "e").to_lowercase());
    named
        .iter()
        .map(|(name, tag)| folder(&format!("genre/{tag}"), name))
        .collect()
}

fn one(wish: Wish<'_>, page: usize) -> Result<Value, String> {
    let found = api::get(
        &Wish {
            limit: PAGE,
            offset: page * PAGE,
            ..wish
        }
        .path(),
    )?;
    Ok(listing([found.clone()], &found))
}

/// Les stations du pays d'abord, puis celles du monde.
fn near_first(wish: Wish<'_>, home: &str, page: usize) -> Result<Value, String> {
    let mut lists = Vec::new();
    if page == 0 && !home.is_empty() {
        let near = Wish {
            country: home,
            limit: NEAR,
            ..wish
        };
        lists.push(api::get(&near.path())?);
    }
    let found = api::get(
        &Wish {
            limit: PAGE,
            offset: page * PAGE,
            ..wish
        }
        .path(),
    )?;
    lists.push(found.clone());
    Ok(listing(lists, &found))
}

/// Réponse à montrer ; la suite existe si `last`, la dernière demande, était pleine.
fn listing(lists: impl IntoIterator<Item = Value>, last: &Value) -> Value {
    let stations = merge(lists);
    remember(&stations);
    let items: Vec<Value> = stations.iter().map(Station::entry).collect();
    let more = last.as_array().is_some_and(|found| found.len() >= PAGE);
    json!({ "items": items, "more": more })
}

fn remember(stations: &[Station]) {
    SEEN.with_borrow_mut(|seen| {
        if seen.len() > KNOWN {
            seen.clear();
        }
        seen.extend(stations.iter().map(|one| (one.id.clone(), one.clone())));
    });
}

/// Cherche par nom ; sans résultat, par genre : « jazz » n'est pas toujours dans le nom.
fn search(text: &str, page: usize) -> Result<Value, String> {
    if text.is_empty() {
        return Ok(json!({ "items": [], "more": false }));
    }
    let home = COUNTRY.with_borrow(Clone::clone);
    let words = text.to_lowercase();
    let genre = known_genres()
        .into_iter()
        .find(|(name, tag)| *tag == words || name.to_lowercase() == words);
    if let Some((_, tag)) = genre {
        let wish = Wish {
            tag,
            ..Wish::default()
        };
        return near_first(wish, &home, page);
    }
    let own = mine::stations()?.into_iter();
    let own: Vec<Value> = own
        .filter(|one| page == 0 && one.name.to_lowercase().contains(&words))
        .map(|one| one.entry())
        .collect();
    let wish = Wish {
        name: text,
        ..Wish::default()
    };
    let mut found = near_first(wish, &home, page)?;
    if let Some(items) = found["items"].as_array_mut() {
        items.splice(0..0, own);
        if items.is_empty() && page == 0 {
            let wish = Wish {
                tag: &words,
                ..Wish::default()
            };
            return near_first(wish, &home, page);
        }
    }
    Ok(found)
}

fn resolve(item: &str) -> Result<Value, String> {
    let gone = || tr("cette station n'existe plus").to_owned();
    if item.starts_with(mine::PREFIX) {
        let found = mine::stations()?.into_iter().find(|one| one.id == item);
        return found.map(|one| one.play()).ok_or_else(gone);
    }
    if !item
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        || item.is_empty()
    {
        return Err(gone());
    }
    let known = SEEN.with_borrow(|seen| seen.get(item).cloned());
    let station = if let Some(station) = known {
        station
    } else {
        let found = api::get(&format!("stations/byuuid?uuids={item}"))?;
        merge([found]).into_iter().next().ok_or_else(gone)?
    };
    // Le service compte ainsi une écoute, qui range les stations ; sans lui, on joue quand même.
    drop(api::get(&format!("url/{item}")));
    Ok(station.play())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_pays_est_un_code() {
        assert_eq!(country(" ca ").unwrap(), "CA");
        assert_eq!(country("").unwrap(), "");
        country("Canada").unwrap_err();
        country("C1").unwrap_err();
    }

    #[test]
    fn les_genres_se_lisent_dans_l_ordre() {
        let all = genres();
        let titles: Vec<_> = all.iter().filter_map(|one| one["title"].as_str()).collect();
        assert_eq!(titles.len(), known_genres().len());
        let rank = |name: &str| titles.iter().position(|title| *title == name);
        assert!(rank("Débats") < rank("Électronique") && rank("Électronique") < rank("Folk"));
        assert!(all.iter().all(|one| one["folder"] == true));
    }

    #[test]
    fn la_suite_existe_si_la_page_est_pleine() {
        let station = |id: usize| json!({ "stationuuid": id.to_string(), "name": "a", "url": id.to_string() });
        let full: Value = (0..PAGE).map(station).collect();
        assert_eq!(listing([full.clone()], &full)["more"], true);
        let short: Value = (0..3).map(station).collect();
        let shown = listing([full, short.clone()], &short);
        assert_eq!(
            (
                shown["more"].clone(),
                shown["items"].as_array().unwrap().len()
            ),
            (json!(false), PAGE)
        );
    }
}
