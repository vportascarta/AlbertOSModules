//! Météo actuelle et prévisions, par l'API publique d'Open-Meteo (sans clé), et image radar.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod radar;

use std::cell::{Cell, RefCell};
use std::fmt::Write;

use bindings::albertos::module::{http, location, log};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use serde_json::{Value, json};
use traductions::{all, speak, tr};

/// Prévisions demandées : l'API en donne jusqu'à 16, mais elles deviennent peu fiables.
const DAYS: usize = 5;
/// Heures montrées sur le graphique.
const HOURS: usize = 24;

#[derive(Clone, Default)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
}

thread_local! {
    static HOME: RefCell<Option<Place>> = const { RefCell::new(None) };
}

struct Meteo;

impl Guest for Meteo {
    fn describe() -> String {
        json!({
            "id": "albertos.meteo",
            "name": all("Météo"),
            "author": "AlbertOS",
            "category": "info",
            "icon": "cloud-sun",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Conditions actuelles, prévisions et image radar."),
            "permissions": [
                { "name": "http", "hosts": [
                    { "host": "api.open-meteo.com", "why": all("Prévisions") },
                    { "host": "geocoding-api.open-meteo.com", "why": all("Trouver une ville par son nom") },
                    { "host": "api.rainviewer.com", "why": all("Trouver la dernière image radar") },
                    { "host": "tilecache.rainviewer.com", "why": all("Image radar") },
                    { "host": "ows.terrestris.de", "why": all("Carte sous l'image radar") },
                ] },
                { "name": "location", "level": "city", "optional": true, "why": all("Donner la météo de la maison") },
            ],
            "settings": [
                {
                    "key": "map", "label": all("Étendue de la carte radar"), "kind": "choice",
                    "default": "region",
                    "options": [
                        { "value": "near", "label": all("Proche (environ 100 km autour)") },
                        { "value": "region", "label": all("Région (environ 200 km autour)") },
                        { "value": "wide", "label": all("Large (environ 400 km autour)") },
                        { "value": "continent", "label": all("Très large (environ 800 km autour)") },
                    ],
                },
            ],
            "theme": true,
            "refresh_seconds": 900,
            "tools": [{
                "name": "forecast",
                "title": all("Prévisions"),
                "description": all("Donne la météo actuelle et les prévisions des prochains jours. Sans ville, utilise celle de la maison."),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "city": { "type": "string", "description": all("Ville, seulement si la personne en nomme une") }
                    }
                }
            }, {
                "name": "radar",
                "title": "Radar",
                "description": all("Montre l'image radar des précipitations en ce moment, et dit à quelle distance elles sont. Sans ville, utilise celle de la maison."),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "city": { "type": "string", "description": all("Ville, seulement si la personne en nomme une") }
                    }
                }
            }]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let language = config["language"].as_str().unwrap_or("fr").to_owned();
        speak(&language);
        LANGUAGE.set(language);
        STYLE.set(Some(radar::Style::read(&config)));
        // Les coordonnées viendront au premier besoin : le réseau peut être encore absent.
        HOME.set(None);
        Ok(())
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        let place = match args["city"].as_str().map(str::trim) {
            Some(city) if !city.is_empty() => locate(city, "")?,
            _ => home()?,
        };
        if tool == "radar" {
            let (summary, widget) = radar::look(&place, style())?;
            let widgets = Value::Array(vec![widget]).to_string();
            return Ok(Reply {
                summary,
                widgets,
                images: Vec::new(),
            });
        }
        let weather = fetch(&place)?;
        Ok(Reply {
            summary: summary(&place.name, &weather),
            widgets: Value::Array(vec![
                now(&place.name, &weather),
                hours(&weather),
                days(&weather),
            ])
            .to_string(),
            images: Vec::new(),
        })
    }

    fn refresh() -> Result<String, String> {
        let place = home()?;
        let weather = fetch(&place)?;
        let mut widgets = vec![now(&place.name, &weather), hours(&weather), days(&weather)];
        // Un radar en panne ne prive pas des prévisions.
        match radar::look(&place, style()) {
            Ok((_, widget)) => widgets.push(widget),
            Err(error) => log::write(&format!("Radar : {error}")),
        }
        Ok(Value::Array(widgets).to_string())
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

    fn on_permission(name: String, _granted: bool) -> bool {
        // Accordée, retirée, ou la maison a changé de place.
        HOME.set(None);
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

bindings::export!(Meteo with_types_in bindings);

thread_local! {
    /// Langue des noms de lieux ; le service en connaît plus que ce module.
    static LANGUAGE: RefCell<String> = RefCell::new("fr".to_owned());
    static STYLE: Cell<Option<radar::Style>> = const { Cell::new(None) };
}

fn style() -> radar::Style {
    STYLE
        .get()
        .unwrap_or_else(|| radar::Style::read(&Value::Null))
}

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("{}{}{error}", tr("réponse illisible"), tr(" : ")))
}

fn get(url: &str) -> Result<Value, String> {
    parse(&http::request("GET", url, &[], None)?)
}

fn home() -> Result<Place, String> {
    if let Some(place) = HOME.with_borrow(Clone::clone) {
        return Ok(place);
    }
    let place = here()?;
    HOME.set(Some(place.clone()));
    Ok(place)
}

/// Là où est la maison, si la personne l'a indiqué et le permet.
fn here() -> Result<Place, String> {
    let place = location::current().map_err(|error| match error {
        location::Error::Denied => tr(
            "permets la position de la maison à Météo dans Réglages > Applications > Permissions",
        )
        .to_owned(),
        location::Error::Unknown => {
            tr("indique où est la maison dans Réglages > Maison > Position").to_owned()
        }
    })?;
    // Écrite à la main, la position n'a pas toujours ses coordonnées : zéro partout, elle
    // serait dans l'océan.
    if place.latitude == 0.0 && place.longitude == 0.0 {
        if place.name.is_empty() {
            return Err(tr(
                "la position de la maison est incomplète : ajoute sa ville ou ses coordonnées dans Réglages > Maison > Position",
            )
            .to_owned());
        }
        return locate(&place.name, &place.country);
    }
    let name = if place.name.is_empty() {
        tr("Maison").to_owned()
    } else {
        place.name
    };
    Ok(Place {
        name,
        latitude: place.latitude,
        longitude: place.longitude,
    })
}

/// Situe une ville, dans `country` s'il est donné : bien des villes portent le même nom.
fn locate(city: &str, country: &str) -> Result<Place, String> {
    let country = match country {
        "" => String::new(),
        code => format!("&countryCode={}", encode(code)),
    };
    let found = get(&format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=1&language={}&name={}{country}",
        encode(&LANGUAGE.with_borrow(Clone::clone)),
        encode(city)
    ))?;
    let place = &found["results"][0];
    match (place["latitude"].as_f64(), place["longitude"].as_f64()) {
        (Some(latitude), Some(longitude)) => Ok(Place {
            name: place["name"].as_str().unwrap_or(city).to_owned(),
            latitude,
            longitude,
        }),
        _ => Err(format!("{}{city}", tr("ville introuvable : "))),
    }
}

fn fetch(place: &Place) -> Result<Value, String> {
    get(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m\
         &hourly=temperature_2m&forecast_hours={HOURS}\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &forecast_days={DAYS}&timezone=auto",
        place.latitude, place.longitude
    ))
}

/// Encode un texte pour une adresse.
fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}").expect("écrire dans une chaîne n'échoue pas");
        }
    }
    encoded
}

/// Arrondit et met en forme ; une valeur absente devient « – ».
fn number(value: &Value) -> String {
    value.as_f64().map_or_else(
        || "–".to_owned(),
        |value| {
            // `+ 0.0` transforme « -0 » en « 0 ».
            let rounded = value.round() + 0.0;
            format!("{rounded}").replace('-', "−")
        },
    )
}

/// Traduit un code météo de l'OMM.
fn sky(code: &Value) -> &'static str {
    match code.as_u64() {
        Some(0) => tr("Ciel dégagé"),
        Some(1) => tr("Peu nuageux"),
        Some(2) => tr("Partiellement nuageux"),
        Some(3) => tr("Couvert"),
        Some(45 | 48) => tr("Brouillard"),
        Some(51..=55) => tr("Bruine"),
        Some(56 | 57) => tr("Bruine verglaçante"),
        Some(61..=65) => tr("Pluie"),
        Some(66 | 67) => tr("Pluie verglaçante"),
        Some(71..=77) => tr("Neige"),
        Some(80..=82) => tr("Averses"),
        Some(85 | 86) => tr("Averses de neige"),
        Some(95..=99) => tr("Orage"),
        _ => tr("Conditions inconnues"),
    }
}

fn now(place: &str, weather: &Value) -> Value {
    let current = &weather["current"];
    json!({
        "type": "kpi",
        "id": "now",
        "title": place,
        "value": number(&current["temperature_2m"]),
        "unit": "°C",
        "detail": format!(
            "{}, {} {} °C, {} {} km/h",
            sky(&current["weather_code"]),
            tr("ressenti"),
            number(&current["apparent_temperature"]),
            tr("vent"),
            number(&current["wind_speed_10m"]),
        ),
    })
}

fn hours(weather: &Value) -> Value {
    let hourly = &weather["hourly"];
    let points = list(&hourly["time"])
        .iter()
        .zip(list(&hourly["temperature_2m"]))
        .filter(|(_, value)| value.is_number());
    let (labels, values): (Vec<_>, Vec<_>) = points
        .map(|(time, value)| {
            // « 2026-12-23T14:00 » donne « 14 h ».
            let hour = time.as_str().and_then(|time| time.get(11..13));
            let hour = hour.and_then(|hour| hour.parse::<u8>().ok());
            let label = hour.map_or_else(String::new, |hour| {
                tr("{hour} h").replace("{hour}", &hour.to_string())
            });
            (label, value.clone())
        })
        .unzip();
    json!({
        "type": "chart",
        "id": "hours",
        "title": tr("Prochaines 24 heures"),
        "unit": "°C",
        "labels": labels,
        "values": values,
    })
}

fn days(weather: &Value) -> Value {
    let daily = &weather["daily"];
    let rows: Vec<Value> = list(&daily["time"])
        .iter()
        .enumerate()
        .map(|(index, date)| {
            json!([
                day(index, date.as_str().unwrap_or_default()),
                sky(&daily["weather_code"][index]),
                format!(
                    "{} / {} °C",
                    number(&daily["temperature_2m_min"][index]),
                    number(&daily["temperature_2m_max"][index]),
                ),
            ])
        })
        .collect();
    json!({
        "type": "table",
        "id": "days",
        "title": tr("Prévisions"),
        "columns": [tr("Jour"), tr("Ciel"), "Min. / max."],
        "rows": rows,
    })
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Nomme un jour à partir de « AAAA-MM-JJ », par la congruence de Zeller.
fn day(index: usize, date: &str) -> String {
    match index {
        0 => return tr("Aujourd'hui").to_owned(),
        1 => return tr("Demain").to_owned(),
        _ => {}
    }
    let mut parts = date.split('-').map(|part| part.parse::<u32>().ok());
    let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return date.to_owned();
    };
    let (year, month) = if month < 3 {
        (year.saturating_sub(1), month + 12)
    } else {
        (year, month)
    };
    let weekday =
        (day + 13 * (month + 1) / 5 + year + year / 4 + year / 400 + 6 * (year / 100)) % 7;
    let names = [
        tr("Samedi"),
        tr("Dimanche"),
        tr("Lundi"),
        tr("Mardi"),
        tr("Mercredi"),
        tr("Jeudi"),
        tr("Vendredi"),
    ];
    names[weekday as usize].to_owned()
}

/// Texte pour le modèle : unités et jours explicites, pour qu'il n'ait rien à calculer.
fn summary(place: &str, weather: &Value) -> String {
    let current = &weather["current"];
    let mut text = format!(
        "{place} {}{}, {} °C, {} {} °C, {} {} km/h.",
        tr("maintenant : "),
        sky(&current["weather_code"]),
        number(&current["temperature_2m"]),
        tr("ressenti"),
        number(&current["apparent_temperature"]),
        tr("vent"),
        number(&current["wind_speed_10m"]),
    );
    let daily = &weather["daily"];
    for (index, date) in list(&daily["time"]).iter().enumerate() {
        write!(
            text,
            " {}{}{}, {} {} {} °C, {}{}",
            day(index, date.as_str().unwrap_or_default()),
            tr(" : "),
            sky(&daily["weather_code"][index]),
            number(&daily["temperature_2m_min"][index]),
            tr("à"),
            number(&daily["temperature_2m_max"][index]),
            number(&daily["precipitation_probability_max"][index]),
            tr(" % de risque de précipitations."),
        )
        .expect("écrire dans une chaîne n'échoue pas");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jours_et_adresses() {
        assert_eq!(day(2, "2026-12-25"), "Vendredi");
        assert_eq!(day(2, "2027-01-02"), "Samedi");
        assert_eq!(day(2, "2028-02-29"), "Mardi");
        assert_eq!(day(2, "bientôt"), "bientôt");
        assert_eq!(
            encode("Trois-Rivières & co"),
            "Trois-Rivi%C3%A8res%20%26%20co"
        );
    }

    #[test]
    fn parle_anglais() {
        speak("en");
        let weather = json!({
            "current": { "temperature_2m": -3.2, "apparent_temperature": -8, "weather_code": 71, "wind_speed_10m": 12 },
            "hourly": { "time": ["2026-12-23T14:00"], "temperature_2m": [-3] },
            "daily": { "time": ["2026-12-23"], "weather_code": [0], "temperature_2m_min": [-9],
                "temperature_2m_max": [1], "precipitation_probability_max": [40] },
        });
        assert_eq!(
            summary("Quebec", &weather),
            "Quebec now: Snow, −3 °C, feels like −8 °C, wind 12 km/h. \
             Today: Clear sky, −9 to 1 °C, 40% chance of precipitation."
        );
        assert_eq!(hours(&weather)["labels"], json!(["14:00"]));
        assert_eq!(day(2, "2026-12-25"), "Friday");
    }

    #[test]
    fn valeurs_absentes() {
        assert_eq!(number(&json!(-0.3)), "0");
        assert_eq!(number(&json!(-7.6)), "−8");
        let empty = json!({});
        assert_eq!(hours(&empty)["values"], json!([]));
        assert!(summary("Ici", &empty).contains("–"));
    }
}
