//! Lieux, durées de trajet et heure de départ, par Google Maps.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod google;
mod lists;
mod plan;
mod show;
mod store;

use std::cell::RefCell;
use std::collections::BTreeMap;

use bindings::albertos::module::{location, log, notifications};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use google::{Google, Place};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use plan::{Days, Route, Stop, Trip, Watch};
use serde_json::{Value, json};
use show::{Moment, fill};
use traductions::{all, speak, tr};

/// Canal de l'heure de départ, qui sonne.
const LEAVE: &str = "leave";
/// Canal du trafic inhabituel, silencieux.
const TRAFFIC: &str = "traffic";
/// Trajets gardés : chacun coûte des appels à Google.
const MAX_ROUTES: usize = 10;
/// Longueur d'un nom ou d'un lieu.
const MAX_TEXT: usize = 200;
/// Âge où redemander le lieu de la maison : Google ne permet pas de garder une position
/// plus de trente jours.
const HOME_AGE: SignedDuration = SignedDuration::from_hours(29 * 24);
/// Attente de la tuile après un, deux, puis davantage d'échecs à situer la maison.
const HOME_RETRIES: [SignedDuration; 3] = [
    SignedDuration::from_mins(10),
    SignedDuration::from_hours(1),
    SignedDuration::from_hours(6),
];
/// Cartes d'un même départ : Google hésite parfois entre deux routes.
const MAX_MAPS: u8 = 3;
/// Fuseau de Google, dont les limites repartent à minuit.
const GOOGLE_ZONE: &str = "America/Los_Angeles";
/// Changement de l'heure de départ qui mérite de récrire la notification de trafic.
const SHIFT: SignedDuration = SignedDuration::from_mins(5);

#[derive(Clone, Default)]
struct Settings {
    google: Google,
    /// Fuseau de l'appareil.
    zone: Option<TimeZone>,
    margin: i64,
}

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::default();
    static HOME: RefCell<Option<Place>> = const { RefCell::new(None) };
    /// Dernier échec à situer la maison, et combien d'affilée.
    static LOST: RefCell<Option<(Timestamp, String, usize)>> = const { RefCell::new(None) };
    static WATCHES: RefCell<BTreeMap<(i64, Date), Watch>> = const { RefCell::new(BTreeMap::new()) };
}

struct GoogleMaps;

impl Guest for GoogleMaps {
    #[expect(
        clippy::too_many_lines,
        reason = "une seule description, à lire d'un trait"
    )]
    fn describe() -> String {
        let place = |text: Value| json!({ "type": "string", "description": text });
        let no_arguments = json!({ "type": "object", "properties": {} });
        json!({
            "id": "albertos.google-maps",
            "name": all("Google Maps"),
            "author": "AlbertOS",
            "category": "info",
            "icon": "map-pinned",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Lieux, durées de trajet avec le trafic et heure de départ de tes trajets réguliers, par Google Maps."),
            "permissions": [
                { "name": "http", "hosts": [
                    { "host": google::PLACES, "why": all("Chercher un lieu ; reçoit l'adresse de la maison et les lieux demandés") },
                    { "host": google::ROUTES, "why": all("Calculer un trajet et son trafic") },
                    { "host": google::MAPS, "why": all("Dessiner la carte") },
                ] },
                { "name": "database", "why": all("Garder tes trajets") },
                { "name": "notifications", "why": all("Te dire quand partir") },
                { "name": "location", "level": "exact", "optional": true,
                  "why": all("Partir de chez toi, et chercher d'abord les lieux proches") },
            ],
            "settings": [
                { "key": "key", "label": all("Clé Google Maps"), "kind": "secret",
                  "hint": all("Une clé de Google Cloud qui permet Places API (New), Routes API et Maps Static API. Mets-y une limite d'appels par jour : une alerte de budget n'arrête pas la dépense.") },
                { "key": "margin", "label": all("Avance"), "kind": "choice", "default": "10",
                  "hint": all("Temps gardé en plus du trajet, pour sortir et se garer."),
                  "options": [
                    { "value": "0", "label": all("Aucune") },
                    { "value": "5", "label": "5 min" },
                    { "value": "10", "label": "10 min" },
                    { "value": "15", "label": "15 min" },
                    { "value": "20", "label": "20 min" },
                    { "value": "30", "label": "30 min" },
                  ] },
            ],
            "zone": true,
            "refresh_seconds": 60,
            "channels": [
                { "name": LEAVE, "title": all("Heure de départ"),
                  "description": all("Quand il faut partir pour un trajet régulier.") },
                { "name": TRAFFIC, "title": all("Trafic inhabituel"), "mode": "silent",
                  "description": all("Quand un trajet régulier sera plus long, avant l'heure de départ.") },
            ],
            "lists": [lists::describe()],
            "tools": [
                {
                    "name": "find_place",
                    "title": all("Chercher un lieu"),
                    "description": all("Renseigne sur un lieu ou un commerce : ouvert ou fermé, heures, adresse, téléphone, site et note."),
                    "parameters": {
                        "type": "object",
                        "properties": { "query": place(all("Nom ou genre de lieu, avec la ville si la personne la donne")) },
                        "required": ["query"],
                    },
                },
                {
                    "name": "travel_time",
                    "title": all("Durée d'un trajet"),
                    "description": all("Donne la durée en voiture avec le trafic de maintenant, la distance et l'heure d'arrivée."),
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "destination": place(all("Lieu ou adresse, nom d'un trajet régulier, ou « home » pour la maison")),
                            "origin": place(all("Départ, seulement si la personne en donne un autre que la maison")),
                        },
                        "required": ["destination"],
                    },
                },
                {
                    "name": "list_routes",
                    "title": all("Trajets réguliers"),
                    "description": all("Donne les trajets réguliers et l'heure du prochain départ."),
                    "parameters": no_arguments,
                },
                {
                    "name": "save_route",
                    "title": all("Garder un trajet"),
                    "description": all("Ajoute un trajet régulier, ou change celui du même nom. La personne est ensuite prévenue quand partir, selon le trafic."),
                    "acts": true,
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "name": place(all("Nom court, comme « Travail »")),
                            "destination": place(all("Adresse d'arrivée, ou nom précis d'un commerce ; « bureau », « travail » ou « école » ne suffisent pas, demande l'adresse. Facultatif pour changer un trajet existant")),
                            "arrive": place(all("Heure d'arrivée voulue, HH:MM sur 24 heures ; demande-la si elle manque")),
                            "days": { "type": "array", "items": { "type": "string", "enum": plan::NAMES },
                                "description": all("Jours du trajet ; du lundi au vendredi si la personne n'en dit rien") },
                            "origin": place(all("Départ, seulement si la personne en donne un autre que la maison")),
                        },
                        "required": ["name"],
                    },
                },
                {
                    "name": "delete_route",
                    "title": all("Retirer un trajet"),
                    "description": all("Retire un trajet régulier et ses rappels."),
                    "mode": "ask",
                    "acts": true,
                    "parameters": {
                        "type": "object",
                        "properties": { "name": place(all("Nom du trajet à retirer")) },
                        "required": ["name"],
                    },
                },
            ],
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let text = |key: &str| config[key].as_str().unwrap_or_default().trim().to_owned();
        let language = text("language");
        speak(&language);
        let settings = Settings {
            google: Google {
                key: text("key"),
                language: spoken(&language),
            },
            zone: TimeZone::get(&text("zone")).ok(),
            margin: text("margin").parse().unwrap_or(10),
        };
        if settings.google.key.is_empty() {
            return Err(tr("indique la clé Google Maps").to_owned());
        }
        store::open()?;
        SETTINGS.set(settings);
        Ok(())
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        match tool.as_str() {
            "find_place" => find_place(&args),
            "travel_time" => travel_time(&args),
            "list_routes" => list_routes(),
            "save_route" => save_route(&args),
            "delete_route" => delete_route(&args),
            // Appelés par la page d'administration ; AlbertOS les refuse à l'assistant.
            "@routes/list" => lists::list(),
            "@routes/check" => lists::check(&args),
            "@routes/save" => lists::save(&args),
            "@routes/delete" => lists::delete(&args),
            _ => Err(fill(tr("outil inconnu : {name}"), &[("name", &tool)])),
        }
    }

    fn refresh() -> Result<String, String> {
        let routes = store::routes()?;
        if routes.is_empty() {
            forget(|_| true);
            let hint = tr(
                "Dis par exemple : « Ajoute un trajet Travail vers le 100 rue Principale, arrivée à 9 h en semaine ».",
            );
            return Ok(json!([show::note(hint)]).to_string());
        }
        // Un trajet entre deux autres lieux se passe de la maison.
        let home = if routes.iter().any(Route::needs_home) {
            match home(false) {
                Ok(home) => home.id,
                // Une erreur serait redemandée sans attendre, à chaque fois un appel à Google.
                Err(error) => return Ok(json!([show::note(&error)]).to_string()),
            }
        } else {
            String::new()
        };
        Ok(Value::Array(tile(&routes, &home)?).to_string())
    }

    fn on_action(id: String) -> Result<(), String> {
        let unknown = || fill(tr("bouton inconnu : {name}"), &[("name", &id)]);
        let mut parts = id.splitn(3, ':');
        let (Some("left" | "skip"), Some(route), Some(date)) =
            (parts.next(), parts.next(), parts.next())
        else {
            return Err(unknown());
        };
        let route = route.parse().map_err(|_| unknown())?;
        let date = date.parse().map_err(|_| unknown())?;
        store::finish(route, date)?;
        forget(|key| *key == (route, date));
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

    fn on_permission(name: String, _granted: bool) -> bool {
        // Accordée, retirée, ou la maison a changé de place.
        HOME.set(None);
        LOST.set(None);
        name == "location"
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

bindings::export!(GoogleMaps with_types_in bindings);

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| {
        fill(
            tr("demande illisible : {error}"),
            &[("error", &error.to_string())],
        )
    })
}

/// Langue demandée à Google, qui refuse un code inconnu.
fn spoken(language: &str) -> &'static str {
    match language.split(['-', '_']).next() {
        Some("en") => "en",
        Some("es") => "es",
        Some("it") => "it",
        Some("pt") => "pt-BR",
        _ => "fr",
    }
}

fn settings() -> Settings {
    SETTINGS.with_borrow(Clone::clone)
}

/// Texte d'un argument ; rien s'il est absent ou vide.
fn argument<'a>(args: &'a Value, name: &str) -> Result<Option<&'a str>, String> {
    let text = args[name].as_str().map(str::trim);
    let text = text.filter(|text| !text.is_empty());
    if text.is_some_and(|text| text.chars().count() > MAX_TEXT) {
        return Err(fill(tr("texte trop long : {name}"), &[("name", name)]));
    }
    Ok(text)
}

fn needed<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    argument(args, name)?.ok_or_else(|| fill(tr("il manque « {name} »"), &[("name", name)]))
}

/// Où est la maison, telle que l'appareil la connaît.
fn residence() -> Result<location::Place, String> {
    let too_little = || {
        tr("permets « Exacte » à Google Maps dans Réglages > Applications > Permissions, pour partir de chez toi")
            .to_owned()
    };
    let place = location::current().map_err(|error| match error {
        location::Error::Denied => too_little(),
        location::Error::Unknown => {
            tr("indique l'adresse de la maison dans Réglages > Maison > Position").to_owned()
        }
    })?;
    if place.level != location::Level::Exact {
        return Err(too_little());
    }
    if place.address.is_empty() {
        return Err(tr(
            "la maison n'est connue que par sa ville : ajoute son adresse complète dans Réglages > Maison > Position",
        )
        .to_owned());
    }
    Ok(place)
}

/// Adresse à chercher. Écrite à la main, elle n'a pas toujours sa ville.
fn complete(address: &str, city: &str) -> String {
    if city.is_empty() || address.to_lowercase().contains(&city.to_lowercase()) {
        address.to_owned()
    } else {
        format!("{address}, {city}")
    }
}

/// Point de la maison ; rien si seul le texte de son adresse est connu.
fn point(place: &location::Place) -> Option<Place> {
    let known = place.latitude != 0.0 || place.longitude != 0.0;
    known.then(|| Place {
        latitude: place.latitude,
        longitude: place.longitude,
        ..Place::default()
    })
}

/// Autour de quoi chercher un lieu, à la précision permise. Sans rien, Google cherche partout.
fn around() -> Option<Place> {
    let given = location::current().ok().as_ref().and_then(point);
    given.or_else(|| home(false).ok())
}

/// Lieu de la maison. Sans `insist`, un échec récent est rendu sans rappeler Google.
fn home(insist: bool) -> Result<Place, String> {
    let now = Timestamp::now();
    if let Some(home) = HOME.with_borrow(Clone::clone) {
        return Ok(home);
    }
    let google = settings().google;
    let residence = residence()?;
    let address = complete(&residence.address, &residence.name);
    let since = (now - HOME_AGE).as_second();
    let recent = LOST.with_borrow(Clone::clone);
    let home = if let Some(home) = store::home(&address, since)? {
        home
    } else {
        let failures = recent.as_ref().map_or(0, |(_, _, failures)| *failures);
        if let Some((when, error, _)) = recent.filter(|_| !insist) {
            let wait = HOME_RETRIES[failures.clamp(1, HOME_RETRIES.len()) - 1];
            if now.duration_since(when) < wait {
                return Err(error);
            }
        }
        let near = point(&residence);
        let found = google.locate(&address, near.as_ref(), &residence.country);
        let found = found.and_then(|home| {
            home.ok_or_else(|| {
                fill(
                    tr("Google Maps ne trouve pas l'adresse de la maison, « {place} » : corrige-la dans Réglages > Maison > Position"),
                    &[("place", &address)],
                )
            })
        });
        match found {
            Ok(home) => {
                store::keep_home(&address, &home, now.as_second())?;
                home
            }
            Err(error) => {
                LOST.set(Some((now, error.clone(), failures + 1)));
                return Err(error);
            }
        }
    };
    LOST.set(None);
    HOME.set(Some(home.clone()));
    Ok(home)
}

fn zone() -> TimeZone {
    settings().zone.unwrap_or(TimeZone::UTC)
}

/// Jour de Google, sur lequel se comptent ses limites.
fn today_at_google() -> Date {
    let zone = TimeZone::get(GOOGLE_ZONE).unwrap_or(TimeZone::UTC);
    Timestamp::now().to_zoned_datetime(zone).date()
}

fn is_home(text: &str) -> bool {
    let text = text.to_lowercase();
    ["home", "maison", "la maison"].contains(&text.as_str()) || text == tr("la maison")
}

/// Vrai pour un lieu que seule la personne connaît : Google rendrait un commerce qui
/// porte ce mot, comme un magasin de fournitures pour « bureau ».
fn is_vague(text: &str) -> bool {
    const ARTICLES: [&str; 22] = [
        "le", "la", "l'", "l’", "mon", "ma", "au", "à", "the", "my", "el", "mi", "il", "lo", "mio",
        "mia", "o", "a", "meu", "minha", "al", "chez",
    ];
    const PLACES: [&str; 24] = [
        "bureau",
        "travail",
        "boulot",
        "job",
        "école",
        "ecole",
        "garderie",
        "office",
        "work",
        "school",
        "daycare",
        "oficina",
        "trabajo",
        "escuela",
        "colegio",
        "guardería",
        "ufficio",
        "lavoro",
        "scuola",
        "asilo",
        "escritório",
        "trabalho",
        "escola",
        "creche",
    ];
    let text = text.to_lowercase().replace(['\'', '’'], "' ");
    let mut words = text
        .split_whitespace()
        .filter(|word| !ARTICLES.contains(word));
    matches!((words.next(), words.next()), (Some(word), None) if PLACES.contains(&word))
}

/// Situe un lieu dit par la personne, d'abord autour de `near`.
fn find(google: &Google, text: &str, near: Option<&Place>) -> Result<Place, String> {
    if is_vague(text) {
        return Err(fill(
            tr("« {place} » est trop vague : il faut l'adresse"),
            &[("place", text)],
        ));
    }
    let found = google.locate(text, near, "")?;
    found.ok_or_else(|| fill(tr("lieu introuvable : {place}"), &[("place", text)]))
}

fn named<'a>(routes: &'a [Route], name: &str) -> Option<&'a Route> {
    let name = name.to_lowercase();
    routes
        .iter()
        .find(|route| route.name.to_lowercase() == name)
}

fn find_place(args: &Value) -> Result<Reply, String> {
    let query = needed(args, "query")?;
    let google = settings().google;
    let found = google.search(query, around().as_ref(), "", true)?;
    let Some(first) = found.first() else {
        return Err(fill(tr("lieu introuvable : {place}"), &[("place", query)]));
    };
    let best = google::place(first);
    let map = best.and_then(|place| google.map("", &[(place.latitude, place.longitude)]));
    let (summary, widgets) = show::about(&found, map.as_deref(), Timestamp::now(), &zone());
    Ok(reply(summary, widgets))
}

fn travel_time(args: &Value) -> Result<Reply, String> {
    let destination = needed(args, "destination")?;
    let origin = argument(args, "origin")?;
    let google = settings().google;
    let routes = store::routes()?;
    let near = around();
    let resolve = |text: &str| -> Result<Place, String> {
        if is_home(text) {
            return Ok(Place {
                name: tr("la maison").to_owned(),
                address: residence()?.address,
                ..home(true)?
            });
        }
        if let Some(route) = named(&routes, text) {
            return Ok(Place {
                id: route.destination.id.clone(),
                name: route.name.clone(),
                address: route.destination.text.clone(),
                ..Place::default()
            });
        }
        find(&google, text, near.as_ref())
    };
    let from = resolve(origin.unwrap_or("home"))?;
    let to = resolve(destination)?;
    // Une question passe toujours, mais compte dans la journée.
    store::count_call(today_at_google())?;
    let drive = google
        .drive(&from.id, &to.id, None)?
        .ok_or_else(|| tr("aucune route en voiture vers ce lieu").to_owned())?;
    let map = google.map(&drive.line, &google::ends(&drive.line));
    let zone = zone();
    let moment = Moment {
        now: Timestamp::now(),
        zone: &zone,
        margin: 0,
    };
    let (summary, widgets) = show::travel(&from.name, &to, &drive, map.as_deref(), &moment);
    Ok(reply(summary, widgets))
}

fn list_routes() -> Result<Reply, String> {
    let routes = store::routes()?;
    if routes.is_empty() {
        return Ok(reply(tr("Aucun trajet régulier.").to_owned(), Vec::new()));
    }
    let mut facts: Vec<String> = routes.iter().map(show::describe).collect();
    let zone = zone();
    let margin = settings().margin;
    let trips = trips(&routes, Timestamp::now(), &zone)?;
    let next = trips.first().and_then(|trip| {
        let leave = WATCHES.with_borrow(|watches| watches.get(&trip.key())?.leave(trip, margin));
        Some((trip, leave?))
    });
    if let Some((trip, leave)) = next {
        facts.push(fill(
            tr("Prochain départ : {name}, à {time}"),
            &[
                ("name", &trip.route.name),
                ("time", &show::time(leave, &zone)),
            ],
        ));
    }
    Ok(reply(facts.join(". ") + ".", vec![show::list(&routes)]))
}

fn save_route(args: &Value) -> Result<Reply, String> {
    let name = needed(args, "name")?;
    if is_home(name) {
        return Err(tr("ce nom désigne déjà la maison : choisis-en un autre").to_owned());
    }
    let routes = store::routes()?;
    let known = named(&routes, name);
    if known.is_none() && routes.len() >= MAX_ROUTES {
        let most = MAX_ROUTES.to_string();
        return Err(fill(
            tr("{max} trajets au plus : retires-en un"),
            &[("max", &most)],
        ));
    }
    let arrive = match argument(args, "arrive")? {
        Some(text) => plan::read_time(text)
            .ok_or_else(|| fill(tr("heure illisible : {time}"), &[("time", text)]))?,
        None => known
            .map(|route| route.arrive)
            .ok_or_else(|| tr("il manque l'heure d'arrivée").to_owned())?,
    };
    let days = match args["days"].as_array() {
        Some(days) if !days.is_empty() => {
            Days::read(days.iter().map(|day| day.as_str().unwrap_or_default()))
                .ok_or_else(|| tr("jours illisibles").to_owned())?
        }
        _ => known.map_or(Days::WEEK, |route| route.days),
    };
    let google = settings().google;
    let near = around();
    let mut found = None;
    let mut resolve = |text: &str| -> Result<Stop, String> {
        let place = find(&google, text, near.as_ref())?;
        let stop = Stop {
            text: text.to_owned(),
            id: place.id.clone(),
        };
        found = Some(place);
        Ok(stop)
    };
    let origin = match argument(args, "origin")? {
        Some(text) if is_home(text) => None,
        Some(text) => Some(resolve(text)?),
        None => known.and_then(|route| route.origin.clone()),
    };
    let destination = match argument(args, "destination")? {
        Some(text) if is_home(text) => Stop {
            text: tr("la maison").to_owned(),
            id: home(true)?.id,
        },
        Some(text) => resolve(text)?,
        None => known
            .map(|route| route.destination.clone())
            .ok_or_else(|| tr("il manque la destination").to_owned())?,
    };
    let from = match &origin {
        Some(origin) => origin.id.clone(),
        None => home(true)?.id,
    };
    if destination.id == from {
        return Err(tr("le départ et l'arrivée sont au même endroit").to_owned());
    }
    let route = Route {
        id: known.map_or(0, |route| route.id),
        name: known.map_or(name, |route| &route.name).to_owned(),
        origin,
        destination,
        days,
        arrive,
    };
    store::save(&route)?;
    forget(|(id, _)| *id == route.id);
    let mut summary = fill(
        tr("Trajet gardé. {route}."),
        &[("route", &show::describe(&route))],
    );
    // La personne peut ainsi corriger un lieu mal compris.
    if let Some(place) = found {
        summary.push(' ');
        summary.push_str(&fill(
            tr("Lieu trouvé : {name}, {address}."),
            &[("name", &place.name), ("address", &place.address)],
        ));
    }
    Ok(reply(summary, vec![show::list(&store::routes()?)]))
}

fn delete_route(args: &Value) -> Result<Reply, String> {
    let name = needed(args, "name")?;
    let routes = store::routes()?;
    let route = named(&routes, name).ok_or_else(|| {
        fill(
            tr("aucun trajet ne s'appelle « {name} »"),
            &[("name", name)],
        )
    })?;
    store::remove(route.id)?;
    forget(|(id, _)| *id == route.id);
    let summary = fill(tr("Trajet retiré : {name}."), &[("name", &route.name)]);
    Ok(reply(summary, Vec::new()))
}

fn reply(summary: String, widgets: Vec<Value>) -> Reply {
    Reply {
        summary,
        widgets: Value::Array(widgets).to_string(),
        images: Vec::new(),
    }
}

fn trips(routes: &[Route], now: Timestamp, zone: &TimeZone) -> Result<Vec<Trip>, String> {
    let done = store::done()?;
    Ok(plan::trips(routes, now, zone, |route, date| {
        done.contains(&(route, date))
    }))
}

/// Oublie des suivis et retire leurs notifications.
fn forget(which: impl Fn(&(i64, Date)) -> bool) {
    let gone = WATCHES.with_borrow_mut(|watches| {
        let gone: Vec<_> = watches.keys().filter(|key| which(key)).copied().collect();
        gone.into_iter()
            .filter_map(|key| Some((key, watches.remove(&key)?)))
            .collect::<Vec<_>>()
    });
    for ((route, date), watch) in gone {
        let id = format!("{route}-{date}");
        if watch.told {
            withdraw(LEAVE, &id);
        }
        if watch.warned.is_some() {
            withdraw(TRAFFIC, &id);
        }
    }
}

fn withdraw(channel: &str, id: &str) {
    if let Err(error) = notifications::withdraw(channel, id) {
        log::write(&error);
    }
}

/// Suit le trafic, prévient au besoin, et dessine la tuile. `home` est la maison, chez Google.
fn tile(routes: &[Route], home: &str) -> Result<Vec<Value>, String> {
    let now = Timestamp::now();
    let zone = zone();
    let Settings { google, margin, .. } = settings();
    let trips = trips(routes, now, &zone)?;
    let today = today_at_google();
    let calls = store::calls(today)?;
    // Une fois passée, une notification de départ n'a plus lieu d'être.
    forget(|key| !trips.iter().any(|trip| trip.key() == *key));
    let mut watches = WATCHES.take();
    // Un seul trajet par tour : le module ne répond à personne pendant qu'il attend Google.
    let due = trips.iter().find(|trip| {
        let watch = watches.entry(trip.key()).or_default();
        watch.is_due(trip, margin, now, calls)
    });
    if let Some(trip) = due {
        match store::count_call(today) {
            Ok(()) => {
                look(
                    trip,
                    watches.entry(trip.key()).or_default(),
                    &google,
                    home,
                    margin,
                    now,
                );
            }
            // Sans compte, pas d'appel : la limite ne tiendrait plus.
            Err(error) => log::write(&error),
        }
    }
    for trip in &trips {
        if let Some(watch) = watches.get_mut(&trip.key()) {
            warn(trip, watch, margin, now, &zone);
        }
    }
    let moment = Moment {
        now,
        zone: &zone,
        margin,
    };
    let mut widgets = Vec::new();
    if let Some(trip) = trips.first() {
        let watch = watches.entry(trip.key()).or_default();
        widgets = show::next(trip, watch, &moment);
        let leaves = trips.iter().map(|trip| {
            let watch = watches.get(&trip.key());
            (trip, watch.and_then(|watch| watch.leave(trip, margin)))
        });
        widgets.extend(show::today(leaves, &moment));
        let watch = watches.entry(trip.key()).or_default();
        if watch.is_active(trip, margin, now) {
            draw(watch, &google);
            let map = watch.map.as_deref();
            widgets.extend(map.map(|map| show::route_map(&trip.route, map)));
        }
    }
    WATCHES.set(watches);
    Ok(widgets)
}

/// Redemande le trafic d'un trajet.
fn look(trip: &Trip, watch: &mut Watch, google: &Google, home: &str, margin: i64, now: Timestamp) {
    let origin = trip.route.origin.as_ref();
    let origin = origin.map_or(home, |origin| &origin.id);
    // La maison a pu changer de place depuis que le trajet est gardé.
    let destination = if is_home(&trip.route.destination.text) {
        home
    } else {
        &trip.route.destination.id
    };
    let departure = watch.departure(trip, margin, now);
    watch.note(google.drive(origin, destination, departure), now);
}

/// Dessine la carte une fois, puis seulement si Google propose une autre route.
fn draw(watch: &mut Watch, google: &Google) {
    let Some(drive) = watch.known().cloned() else {
        return;
    };
    if watch.maps < MAX_MAPS && watch.mapped.as_ref() != Some(&drive.road) {
        watch.maps += 1;
        watch.map = google.map(&drive.line, &google::ends(&drive.line));
        watch.mapped = Some(drive.road);
    }
}

/// Envoie les notifications d'un trajet dont l'heure approche.
fn warn(trip: &Trip, watch: &mut Watch, margin: i64, now: Timestamp, zone: &TimeZone) {
    let (Some(drive), Some(leave)) = (watch.known().cloned(), watch.leave(trip, margin)) else {
        return;
    };
    let id = format!("{}-{}", trip.route.id, trip.date);
    let traffic = show::traffic(&drive);
    let values = [
        ("name", trip.route.name.as_str()),
        ("traffic", &traffic),
        ("leave", &show::time(leave, zone)),
        ("arrive", &show::time(trip.arrival, zone)),
    ];
    if now >= leave {
        if !watch.told {
            let title = fill(tr("Pars maintenant : {name}"), &values);
            let body = fill(tr("{traffic}, pour arriver à {arrive}."), &values);
            watch.told = send(LEAVE, &id, &title, &body);
            if watch.warned.take().is_some() {
                withdraw(TRAFFIC, &id);
            }
        }
        return;
    }
    let moved = watch
        .warned
        .is_none_or(|told| told.duration_since(leave).abs() >= SHIFT);
    if drive.is_heavy() && moved && !watch.told && watch.is_active(trip, margin, now) {
        let title = fill(tr("Trafic : {name}"), &values);
        let body = fill(tr("{traffic}. Pars à {leave}."), &values);
        if send(TRAFFIC, &id, &title, &body) {
            watch.warned = Some(leave);
        }
    }
}

fn send(channel: &str, id: &str, title: &str, body: &str) -> bool {
    let sent = notifications::notify(channel, id, title, body);
    if let Err(error) = &sent {
        log::write(error);
    }
    sent.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_adresse_ecrite_a_la_main_recoit_sa_ville() {
        assert_eq!(complete("12 rue Exemple", "Alma"), "12 rue Exemple, Alma");
        assert_eq!(
            complete("12 rue Exemple, ALMA, Québec", "Alma"),
            "12 rue Exemple, ALMA, Québec"
        );
        assert_eq!(complete("12 rue Exemple", ""), "12 rue Exemple");
    }

    #[test]
    fn une_maison_sans_coordonnees_n_est_pas_dans_l_ocean() {
        let mut place = location::Place {
            level: location::Level::Exact,
            latitude: 0.0,
            longitude: 0.0,
            country: String::new(),
            name: String::new(),
            address: "12 rue Exemple".to_owned(),
        };
        assert_eq!(point(&place), None);
        place.longitude = -71.65;
        assert_eq!(point(&place).unwrap().longitude, -71.65);
    }

    #[test]
    fn reconnait_un_lieu_trop_vague() {
        for vague in [
            "bureau",
            "le bureau",
            "Mon Bureau",
            "l'école",
            "au travail",
            "the office",
            "Work",
            "la oficina",
            "l’ufficio",
            "o trabalho",
        ] {
            assert!(is_vague(vague), "{vague}");
        }
        for clear in [
            "Bureau en Gros",
            "bureau de poste d'Alma",
            "705 avenue du Pont",
            "aéroport",
            "École Saint-Pierre",
            "",
        ] {
            assert!(!is_vague(clear), "{clear}");
        }
    }
}
