//! Agendas de la personne, lus par leur adresse iCal : rendez-vous, recherche et rappels.
//!
//! Le premier module de portée `user` : chacun a le sien, avec ses agendas.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod ical;
mod show;
mod store;

use std::cell::RefCell;

use bindings::albertos::module::{http, notifications};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use ical::Calendar;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde_json::{Value, json};
use show::Shown;
use store::Agenda;
use traductions::{all, speak, tr};

/// Agendas suivis, au plus.
const AGENDAS: usize = 10;
/// Âge, en secondes, à partir duquel un agenda est relu.
const STALE: i64 = 15 * 60;
/// Jours gardés après aujourd'hui.
const AHEAD: i64 = 400;
/// Rendez-vous dits au modèle.
const TOLD: usize = 40;
const HOPS: usize = 5;

struct Settings {
    zone: TimeZone,
    /// Minutes entre le rappel et le rendez-vous.
    before: i64,
}

thread_local! {
    static SETTINGS: RefCell<Settings> = const { RefCell::new(Settings { zone: TimeZone::UTC, before: 30 }) };
}

fn zone() -> TimeZone {
    SETTINGS.with_borrow(|settings| settings.zone.clone())
}

fn today() -> Date {
    Timestamp::now().to_zoned_datetime(zone()).date()
}

struct Diary;

impl Guest for Diary {
    fn describe() -> String {
        let minutes = |value: &str, label| json!({ "value": value, "label": all(label) });
        json!({
            "id": "albertos.agenda",
            "name": all("Agenda"),
            "author": "AlbertOS",
            "category": "organize",
            "icon": "calendar",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Tes rendez-vous, depuis l'adresse iCal de tes agendas. Chacun a les siens."),
            "scope": ["user"],
            "zone": true,
            "permissions": [
                { "name": "http", "why": all("Lire tes agendas, à l'adresse que tu donnes") },
                { "name": "database", "why": all("Garder tes agendas, pour répondre même sans réseau") },
                { "name": "notifications", "why": all("Te prévenir avant un rendez-vous"), "optional": true },
            ],
            "settings": [{
                "key": "before",
                "label": all("Me prévenir"),
                "kind": "choice",
                "default": "30",
                "options": [
                    minutes("5", "5 minutes avant"),
                    minutes("10", "10 minutes avant"),
                    minutes("30", "30 minutes avant"),
                    minutes("60", "1 heure avant"),
                ],
            }],
            "lists": [{
                "name": "agendas",
                "title": all("Mes agendas"),
                "hint": all("Colle l'adresse iCal privée que donne ton service d'agenda, qui finit souvent par .ics. Qui la connaît lit ton agenda : ne la donne à personne."),
                "fields": [
                    { "key": "url", "label": all("Adresse iCal"), "kind": "url", "required": true },
                    { "key": "name", "label": all("Nom, celui de l'agenda si tu n'écris rien") },
                ],
            }],
            "channels": [{
                "name": "soon",
                "title": all("Rendez-vous proches"),
                "description": all("Avant chaque rendez-vous qui a une heure."),
            }],
            // Pour prévenir à temps ; chaque agenda, lui, n'est relu que tous les quarts d'heure.
            "refresh_seconds": 60,
            "tools": [{
                "name": "events",
                "title": all("Rendez-vous"),
                "description": all("Donne les rendez-vous de la personne : un jour, une période, ou ceux qui contiennent un mot. Sans argument, aujourd'hui et les six jours suivants."),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "from": { "type": "string", "description": all("Premier jour, AAAA-MM-JJ, seulement s'il n'est pas aujourd'hui") },
                        "days": { "type": "integer", "description": all("Nombre de jours : 1 pour une seule journée") },
                        "text": { "type": "string", "description": all("Mot à chercher dans le titre ou le lieu, seulement si la personne cherche un rendez-vous précis") },
                    },
                },
            }],
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let text = |key: &str| config[key].as_str().unwrap_or_default();
        speak(text("language"));
        let settings = Settings {
            zone: TimeZone::get(text("zone")).unwrap_or(TimeZone::UTC),
            before: text("before").parse().unwrap_or(30),
        };
        SETTINGS.set(settings);
        store::open()
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        let (summary, widgets) = match (tool.as_str(), tool.strip_prefix("@agendas/")) {
            ("events", _) => events(&args)?,
            (_, Some(gesture)) => (edit(gesture, &args)?.to_string(), json!([])),
            _ => return Err(format!("{}{tool}", tr("outil inconnu : "))),
        };
        Ok(Reply {
            summary,
            widgets: widgets.to_string(),
            images: Vec::new(),
        })
    }

    fn refresh() -> Result<String, String> {
        let agendas = store::agendas()?;
        if agendas.is_empty() {
            let body = tr("Ajoute l'adresse de ton agenda dans les réglages de ce module.");
            let hint =
                json!([{ "type": "text", "id": "next", "title": tr("Agenda"), "body": body }]);
            return Ok(hint.to_string());
        }
        let failed = update(&agendas);
        // Sans réseau, ce qui est déjà connu reste juste.
        if let Some(error) = failed
            && agendas.iter().all(|agenda| agenda.read == 0)
            && store::events(i64::MIN, i64::MAX)?.is_empty()
        {
            return Err(error);
        }
        let now = Timestamp::now().as_second();
        let mut coming = between(today(), 7)?;
        coming
            .retain(|shown| shown.event.whole || shown.event.end.max(shown.event.start + 1) > now);
        // Sans l'accord de la personne, l'agenda s'affiche quand même.
        let _ = remind(&coming, now);
        Ok(show::tile(&coming, today(), &zone()).to_string())
    }

    fn on_action(_id: String) -> Result<(), String> {
        Ok(())
    }

    fn on_message(_socket: u32, _message: String) -> bool {
        false
    }

    fn on_close(_socket: u32) {}

    fn on_response(_request: u32, _answer: Result<http::Response, String>) -> bool {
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

bindings::export!(Diary with_types_in bindings);

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("{}{}{error}", tr("réponse illisible"), tr(" : ")))
}

/// Prévient de ce qui commence bientôt. Le même rendez-vous ne sonne qu'une fois.
fn remind(coming: &[Shown], now: i64) -> Result<(), String> {
    let (zone, before) = (
        zone(),
        SETTINGS.with_borrow(|settings| settings.before) * 60,
    );
    let soon = coming.iter().filter(|shown| {
        let start = shown.event.start;
        !shown.event.whole && start > now && start <= now + before
    });
    for shown in soon {
        let event = &shown.event;
        let title = tr("{title}, à {time}")
            .replace("{time}", &show::time(event.start, &zone))
            .replace("{title}", show::title(event));
        notifications::notify("soon", &event.key, &title, &event.place)?;
    }
    Ok(())
}

/// Rendez-vous des `days` jours qui commencent à `from`.
fn between(from: Date, days: i64) -> Result<Vec<Shown>, String> {
    let zone = zone();
    let start = show::midnight(from, &zone);
    // Un jour entier est noté en heure universelle : prends large, puis compare les jours.
    let found = store::events(start - 86_400, start + (days + 2) * 86_400)?;
    let mut found: Vec<Shown> = found
        .into_iter()
        .map(|(event, agenda)| Shown::new(event, agenda, &zone))
        .filter(|shown| show::within(shown, from, days))
        .collect();
    // Les jours entiers d'abord.
    found.sort_by_key(|shown| (shown.from, !shown.event.whole, shown.event.start));
    Ok(found)
}

fn events(args: &Value) -> Result<(String, Value), String> {
    let agendas = store::agendas()?;
    if agendas.is_empty() {
        return Err(tr("aucun agenda : la personne doit donner l'adresse du sien dans les réglages de ce module").to_owned());
    }
    let text = |key: &str| args[key].as_str().unwrap_or_default().trim();
    let from = match text("from") {
        "" => today(),
        date => date
            .parse()
            .map_err(|_| tr("date illisible : écris AAAA-MM-JJ").to_owned())?,
    };
    let wanted = text("text").to_lowercase();
    let usual = if wanted.is_empty() { 7 } else { AHEAD };
    let days = args["days"].as_i64().unwrap_or(usual).clamp(1, AHEAD);
    let failed = update(&agendas);
    let mut found = between(from, days)?;
    if !wanted.is_empty() {
        found.retain(|shown| {
            let event = &shown.event;
            format!("{} {}", event.title, event.place)
                .to_lowercase()
                .contains(&wanted)
        });
    }
    if found.is_empty()
        && let Some(error) = &failed
    {
        return Err(error.clone());
    }
    let zone = zone();
    let mut summary = if found.is_empty() {
        let last = from.checked_add((days - 1).days()).unwrap_or(from);
        tr("Aucun rendez-vous du {from} au {to}.")
            .replace("{from}", &show::long(from))
            .replace("{to}", &show::long(last))
    } else {
        show::summary(&found[..found.len().min(TOLD)], agendas.len() > 1, &zone)
    };
    if found.len() > TOLD {
        let more = (found.len() - TOLD).to_string();
        summary.push('\n');
        summary.push_str(
            &tr("Et {count} de plus : demande une période plus courte.").replace("{count}", &more),
        );
    }
    if failed.is_some() {
        summary.push('\n');
        summary.push_str(tr(
            "Un agenda ne répond pas : ce qui précède vient de sa dernière lecture.",
        ));
    }
    let widgets = show::cards(&found, &zone);
    Ok((summary, widgets))
}

/// Relit les agendas qui datent. Rend la première panne ; ce qui était connu reste.
fn update(agendas: &[Agenda]) -> Option<String> {
    let now = Timestamp::now().as_second();
    let stale = agendas
        .iter()
        .filter(|agenda| !(0..STALE).contains(&(now - agenda.read)));
    let mut errors = stale.filter_map(|agenda| {
        let read =
            load(&agenda.url).and_then(|calendar| store::fill(agenda.id, &calendar.events, now));
        read.err()
            .map(|error| format!("{}{}{error}", agenda.name, tr(" : ")))
    });
    // Tous sont relus, même après une panne.
    let first = errors.next();
    errors.fold(first, |known, error| known.or(Some(error)))
}

/// Lit un agenda. Son adresse vaut un mot de passe : aucune erreur ne la répète.
fn load(url: &str) -> Result<Calendar, String> {
    let unread = || tr("cette adresse ne donne pas un agenda iCal").to_owned();
    let text = get(url).map_err(|error| {
        let error = error.replace(url, host(url));
        tr("cet agenda ne répond pas : {reason}").replace("{reason}", &error)
    })?;
    let now = Timestamp::now();
    let from = now - (48 * 7).hours();
    let to = now + (24 * AHEAD).hours();
    ical::read(&text, &zone(), from, to).ok_or_else(unread)
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit('@').next().unwrap_or_default()
}

/// Lit `url` en suivant ses redirections, que l'hôte laisse au module.
fn get(url: &str) -> Result<String, String> {
    let headers = [("User-Agent".to_owned(), "AlbertOS".to_owned())];
    let mut url = url.to_owned();
    for _ in 0..HOPS {
        let answer = http::fetch("GET", &url, &headers, None)?;
        match answer.status {
            200 => return Ok(String::from_utf8_lossy(&answer.body).into_owned()),
            300..400 => {
                let mut lines = answer.headers.iter();
                let next = lines.find(|(name, _)| name.eq_ignore_ascii_case("location"));
                let next = &next.ok_or_else(|| format!("HTTP {}", answer.status))?.1;
                let secure = url.starts_with("https://");
                let scheme = if secure { "https" } else { "http" };
                url = match next.strip_prefix('/') {
                    Some(path) if !path.starts_with('/') => {
                        format!("{scheme}://{}/{path}", host(&url))
                    }
                    _ => next.clone(),
                };
                // Seule l'adresse donnée par la personne est permise.
                if secure && !url.starts_with("https://") {
                    return Err(tr("trop de redirections").to_owned());
                }
            }
            status => return Err(format!("HTTP {status}")),
        }
    }
    Err(tr("trop de redirections").to_owned())
}

/// Répond à la page de réglages.
fn edit(gesture: &str, args: &Value) -> Result<Value, String> {
    let id = args["id"].as_str().and_then(|id| id.parse::<i64>().ok());
    let value = |key: &str| {
        let text = args["values"][key].as_str().unwrap_or_default();
        text.trim().to_owned()
    };
    match gesture {
        "list" => {
            let rows = store::agendas()?.into_iter().map(|agenda| {
                json!({
                    "id": agenda.id.to_string(),
                    "title": agenda.name,
                    "detail": host(&agenda.url),
                    "values": { "url": agenda.url, "name": agenda.name },
                })
            });
            Ok(rows.collect())
        }
        "check" => {
            let (url, name) = (value("url"), value("name"));
            // « webcal » est une adresse https sous un autre nom, que l'hôte ne connaît pas.
            if let Some(rest) = url.strip_prefix("webcal://") {
                return Ok(json!({
                    "note": tr("L'adresse commence maintenant par https : vérifie-la de nouveau."),
                    "values": { "url": format!("https://{rest}"), "name": name },
                }));
            }
            let calendar = load(&url)?;
            let name = named(name, &calendar, &url);
            let note = tr("{name} : {count} rendez-vous dans l'année qui vient.")
                .replace("{count}", &calendar.events.len().to_string())
                .replace("{name}", &name);
            Ok(json!({ "note": note, "values": { "url": url, "name": name } }))
        }
        "save" => {
            let (url, agendas) = (value("url"), store::agendas()?);
            let mut others = agendas.iter().filter(|agenda| Some(agenda.id) != id);
            if others.any(|agenda| agenda.url == url) {
                return Err(tr("cet agenda est déjà suivi").to_owned());
            }
            if id.is_none() && agendas.len() >= AGENDAS {
                return Err(tr("dix agendas au plus").to_owned());
            }
            let calendar = load(&url)?;
            let id = store::save(id, &url, &named(value("name"), &calendar, &url))?;
            store::fill(id, &calendar.events, Timestamp::now().as_second())?;
            Ok(json!({ "id": id.to_string() }))
        }
        "delete" => {
            store::remove(id.ok_or_else(|| tr("cet agenda n'est plus suivi").to_owned())?)?;
            Ok(json!({}))
        }
        _ => Err(tr("action inconnue").to_owned()),
    }
}

/// Nom donné par la personne, sinon par l'agenda, sinon son serveur.
fn named(name: String, calendar: &Calendar, url: &str) -> String {
    let names = [name, calendar.name.clone(), host(url).to_owned()];
    names
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ne_montre_que_le_serveur() {
        assert_eq!(host("https://a.ca/prive-123/basic.ics"), "a.ca");
        assert_eq!(host("http://léa:secret@a.ca:8080?x=1"), "a.ca:8080");
        assert_eq!(host("a.ca"), "a.ca");
    }

    #[test]
    fn nomme_un_agenda_qui_ne_se_nomme_pas() {
        let calendar = |name: &str| Calendar {
            name: name.to_owned(),
            events: Vec::new(),
        };
        let url = "https://a.ca/x.ics";
        assert_eq!(
            named("À moi".to_owned(), &calendar("Travail"), url),
            "À moi"
        );
        assert_eq!(named(String::new(), &calendar("Travail"), url), "Travail");
        assert_eq!(named(String::new(), &calendar(""), url), "a.ca");
    }
}
