//! Ce que la personne et le modèle lisent : heures, durées, phrases et widgets.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

use crate::google::{Drive, Place, place};
use crate::plan::{Days, Route, Trip, Watch};
use crate::traductions::tr;

/// Google demande d'être nommé près de ce qu'il fournit.
const CREDIT: &str = "Google Maps";

/// Met chaque valeur à la place de son nom entre accolades.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::new();
    let mut rest = text;
    // Une valeur reçue de Google peut contenir des accolades : ne les relis pas.
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        let (name, after) = after.split_once('}').unwrap_or((after, ""));
        let value = values.iter().find(|(known, _)| *known == name);
        filled.push_str(value.map_or(name, |(_, value)| value));
        rest = after;
    }
    filled + rest
}

/// Minutes entières d'un nombre de secondes, une au moins.
fn minutes(seconds: i64) -> i64 {
    ((seconds + 30) / 60).max(1)
}

pub fn duration(seconds: i64) -> String {
    let minutes = minutes(seconds);
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

pub fn clock(minutes: i64) -> String {
    let (hour, minute) = (minutes / 60, format!("{:02}", minutes % 60));
    let text = if minutes % 60 == 0 {
        tr("{hour} h")
    } else {
        tr("{hour} h {minute}")
    };
    fill(text, &[("hour", &hour.to_string()), ("minute", &minute)])
}

pub fn time(moment: Timestamp, zone: &TimeZone) -> String {
    let moment = moment.to_zoned_datetime(zone.clone());
    clock(i64::from(moment.hour()) * 60 + i64::from(moment.minute()))
}

/// Nombre à une décimale, avec la virgule ou le point de la langue.
fn decimal(value: f64) -> String {
    format!("{value:.1}").replace('.', tr(","))
}

pub fn distance(meters: i64) -> String {
    if meters < 1_000 {
        return format!("{meters} m");
    }
    #[expect(clippy::cast_precision_loss, reason = "des kilomètres")]
    let kilometers = meters as f64 / 1_000.0;
    if meters < 100_000 {
        format!("{} km", decimal(kilometers))
    } else {
        format!("{kilometers:.0} km")
    }
}

fn weekday(rank: usize) -> &'static str {
    match rank {
        0 => tr("lundi"),
        1 => tr("mardi"),
        2 => tr("mercredi"),
        3 => tr("jeudi"),
        4 => tr("vendredi"),
        5 => tr("samedi"),
        _ => tr("dimanche"),
    }
}

fn day(date: Date, today: Date) -> &'static str {
    if date == today {
        tr("aujourd'hui")
    } else if today.tomorrow().is_ok_and(|tomorrow| tomorrow == date) {
        tr("demain")
    } else {
        weekday(usize::from(
            date.weekday().to_monday_zero_offset().unsigned_abs(),
        ))
    }
}

pub fn days(days: Days) -> String {
    match days {
        Days::ALL => tr("tous les jours").to_owned(),
        Days::WEEK => tr("du lundi au vendredi").to_owned(),
        Days::WEEKEND => tr("samedi et dimanche").to_owned(),
        _ => {
            let names: Vec<_> = (0..7).filter(|rank| days.has(*rank)).map(weekday).collect();
            names.join(", ")
        }
    }
}

/// Durée et trafic, comme « 34 min, dont 10 min de trafic ».
pub fn traffic(drive: &Drive) -> String {
    let total = duration(drive.seconds);
    if drive.delay() < 60 {
        return total;
    }
    fill(
        tr("{total}, dont {delay} de trafic"),
        &[("total", &total), ("delay", &duration(drive.delay()))],
    )
}

fn tone(drive: &Drive) -> &'static str {
    if drive.is_heavy() { "warning" } else { "good" }
}

fn image(id: &str, title: &str, alt: &str, data: &str) -> Value {
    json!({ "type": "image", "id": id, "title": title, "alt": alt, "data": data })
}

/// Moment où tout se situe.
pub struct Moment<'a> {
    pub now: Timestamp,
    pub zone: &'a TimeZone,
    pub margin: i64,
}

impl Moment<'_> {
    fn today(&self) -> Date {
        self.now.to_zoned_datetime(self.zone.clone()).date()
    }
}

/// Tuile d'un module sans trajet, ou en panne.
pub fn note(body: &str) -> Value {
    json!({ "type": "text", "id": "next", "title": tr("Trajets"), "body": body })
}

/// Prochain départ, et ses boutons pendant que le trafic se suit.
pub fn next(trip: &Trip, watch: &Watch, moment: &Moment) -> Vec<Value> {
    let Moment { now, zone, margin } = *moment;
    let day = day(trip.date, moment.today());
    let (Some(drive), Some(leave)) = (watch.known(), watch.leave(trip, margin)) else {
        return vec![json!({
            "type": "kpi",
            "id": "next",
            "title": trip.route.name,
            "value": time(trip.arrival, zone),
            "detail": if watch.unreachable {
                fill(tr("Heure d'arrivée, {day} ; aucune route en voiture"), &[("day", day)])
            } else if watch.tried.is_some() {
                fill(tr("Heure d'arrivée, {day} ; trafic inconnu"), &[("day", day)])
            } else {
                fill(tr("Heure d'arrivée, {day}"), &[("day", day)])
            },
        })];
    };
    let active = watch.is_active(trip, margin, now);
    let traffic = traffic(drive);
    let (detail, tone) = if now >= leave {
        (tr("Pars maintenant : {traffic}. {credit}"), "danger")
    } else if active {
        (tr("Départ {day} : {traffic}. {credit}"), tone(drive))
    } else {
        (tr("Départ {day} : {traffic}. {credit}"), "neutral")
    };
    let mut widgets = vec![json!({
        "type": "kpi",
        "id": "next",
        "title": trip.route.name,
        "value": time(leave, zone),
        "detail": fill(detail, &[("day", day), ("traffic", &traffic), ("credit", CREDIT)]),
        "tone": tone,
    })];
    if active {
        let target = format!("{}:{}", trip.route.id, trip.date);
        widgets.push(json!({
            "type": "actions",
            "id": "next-actions",
            "title": trip.route.name,
            "actions": [
                { "id": format!("left:{target}"), "label": tr("C'est parti"), "tone": "good" },
                { "id": format!("skip:{target}"), "label": tr("Pas cette fois") },
            ],
        }));
    }
    widgets
}

/// Trajets qui restent aujourd'hui, s'il y en a plusieurs.
pub fn today<'a>(
    trips: impl Iterator<Item = (&'a Trip, Option<Timestamp>)>,
    moment: &Moment,
) -> Option<Value> {
    let today = moment.today();
    let rows: Vec<Value> = trips
        .filter(|(trip, _)| trip.date == today)
        .map(|(trip, leave)| {
            let leave = leave.map_or_else(|| "–".to_owned(), |leave| time(leave, moment.zone));
            json!([trip.route.name, leave])
        })
        .collect();
    (rows.len() > 1).then(|| {
        json!({
            "type": "table",
            "id": "today",
            "title": tr("Trajets du jour"),
            "columns": [tr("Trajet"), tr("Départ")],
            "rows": rows,
        })
    })
}

/// Carte du prochain trajet.
pub fn route_map(route: &Route, data: &str) -> Value {
    let alt = fill(
        tr("Carte du trajet vers {place}"),
        &[("place", &route.destination.text)],
    );
    image("map", tr("Carte"), &alt, data)
}

/// Réponse sur une durée de trajet : phrase pour le modèle, puis widgets.
pub fn travel(
    from: &str,
    to: &Place,
    drive: &Drive,
    map: Option<&str>,
    moment: &Moment,
) -> (String, Vec<Value>) {
    let arrival = moment.now + jiff::SignedDuration::from_secs(drive.seconds);
    let arrival = time(arrival, moment.zone);
    let (traffic, distance) = (traffic(drive), distance(drive.meters));
    let mut summary = fill(
        tr(
            "De {from} à {to} ({address}), en voiture : {traffic}, {distance}. En partant maintenant, arrivée vers {arrival}.",
        ),
        &[
            ("from", from),
            ("to", &to.name),
            ("address", &to.address),
            ("traffic", &traffic),
            ("distance", &distance),
            ("arrival", &arrival),
        ],
    );
    if !drive.road.is_empty() {
        summary.push(' ');
        summary.push_str(&fill(tr("Par {road}."), &[("road", &drive.road)]));
    }
    let detail = fill(
        tr("{traffic} ; {distance}. Arrivée vers {arrival}. {credit}"),
        &[
            ("traffic", &traffic),
            ("distance", &distance),
            ("arrival", &arrival),
            ("credit", CREDIT),
        ],
    );
    let mut widgets = vec![json!({
        "type": "kpi",
        "id": "travel",
        "title": to.name,
        "value": duration(drive.seconds),
        "detail": detail,
        "tone": tone(drive),
    })];
    if let Some(map) = map {
        let alt = fill(tr("Carte du trajet vers {place}"), &[("place", &to.name)]);
        widgets.push(image("travel-map", tr("Carte"), &alt, map));
    }
    (summary, widgets)
}

/// État d'un lieu, comme « Ouvert jusqu'à 21 h » ; rien si ses heures sont inconnues.
fn opening(found: &Value, zone: &TimeZone, now: Timestamp) -> Option<(String, bool)> {
    match found["businessStatus"].as_str() {
        Some("CLOSED_PERMANENTLY") => return Some((tr("Fermé pour de bon").to_owned(), false)),
        Some("CLOSED_TEMPORARILY") => return Some((tr("Fermé temporairement").to_owned(), false)),
        _ => {}
    }
    let hours = &found["currentOpeningHours"];
    let open = hours["openNow"].as_bool()?;
    let next = &hours[if open {
        "nextCloseTime"
    } else {
        "nextOpenTime"
    }];
    let next: Option<Timestamp> = next.as_str().and_then(|next| next.parse().ok());
    let Some(next) = next else {
        let text = if open { tr("Ouvert") } else { tr("Fermé") };
        return Some((text.to_owned(), open));
    };
    let local = next.to_zoned_datetime(zone.clone()).date();
    let today = now.to_zoned_datetime(zone.clone()).date();
    let text = match (open, local == today) {
        (true, true) => tr("Ouvert jusqu'à {time}"),
        (true, false) => tr("Ouvert jusqu'à {time}, {day}"),
        (false, true) => tr("Fermé, ouvre à {time}"),
        (false, false) => tr("Fermé, ouvre à {time}, {day}"),
    };
    let values = [("time", &*time(next, zone)), ("day", day(local, today))];
    Some((fill(text, &values), open))
}

/// Adresse de site courte : sans protocole ni paramètres.
fn site(address: &str) -> &str {
    let address = address.split_once("://").map_or(address, |(_, rest)| rest);
    let address = address.split(['?', '#']).next().unwrap_or(address);
    address.trim_start_matches("www.").trim_end_matches('/')
}

/// Réponse sur un lieu. `found` est la liste de Google, la meilleure réponse en tête.
pub fn about(
    found: &[Value],
    map: Option<&str>,
    now: Timestamp,
    zone: &TimeZone,
) -> (String, Vec<Value>) {
    let best = &found[0];
    let read = place(best).unwrap_or_default();
    let zone = TimeZone::get(&read.zone).unwrap_or_else(|_| zone.clone());
    let state = opening(best, &zone, now);
    let rating = best["rating"].as_f64().map(|rating| {
        let votes = best["userRatingCount"].as_i64().unwrap_or(0).to_string();
        fill(
            tr("{rating} sur 5 ({votes} avis)"),
            &[("rating", &decimal(rating)), ("votes", &votes)],
        )
    });
    let phone = best["nationalPhoneNumber"].as_str();
    let website = best["websiteUri"].as_str().map(site);
    let hours: Vec<&str> = best["currentOpeningHours"]["weekdayDescriptions"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(Value::as_str)
        .collect();

    let mut facts = vec![format!("{}, {}", read.name, read.address)];
    let mut lines = vec![read.address.clone()];
    facts.extend(state.as_ref().map(|(state, _)| state.clone()));
    facts.push(match &rating {
        Some(rating) => fill(tr("Note : {rating}"), &[("rating", rating)]),
        None => tr("Aucune note").to_owned(),
    });
    for (label, value) in [(tr("Téléphone"), phone), (tr("Site"), website)] {
        if let Some(value) = value {
            facts.push(format!("{label}{}{value}", tr(" : ")));
            lines.push(value.to_owned());
        }
    }
    if !hours.is_empty() {
        facts.push(format!(
            "{}{}{}",
            tr("Heures"),
            tr(" : "),
            hours.join(" ; ")
        ));
    }
    let others: Vec<String> = found[1..]
        .iter()
        .filter_map(place)
        .map(|other| format!("{} ({})", other.name, other.address))
        .collect();
    if !others.is_empty() {
        facts.push(format!(
            "{}{}{}",
            tr("Autres réponses possibles"),
            tr(" : "),
            others.join(" ; ")
        ));
    }

    let detail = rating.map_or_else(|| CREDIT.to_owned(), |rating| format!("{rating}. {CREDIT}"));
    let mut widgets = vec![match state {
        Some((state, open)) => json!({
            "type": "kpi", "id": "place", "title": read.name, "value": state, "detail": detail,
            "tone": if open { "good" } else { "warning" },
        }),
        None => json!({ "type": "text", "id": "place", "title": read.name, "body": detail }),
    }];
    widgets.push(json!({
        "type": "text", "id": "place-facts", "title": tr("Coordonnées"),
        "body": lines.join("\n"),
    }));
    if let Some(map) = map {
        widgets.push(image("place-map", tr("Carte"), &read.address, map));
    }
    let hours: Vec<Value> = hours
        .iter()
        .filter_map(|line| line.split_once(": "))
        .map(|(day, hours)| json!([day, hours]))
        .collect();
    if !hours.is_empty() {
        widgets.push(json!({
            "type": "table", "id": "place-hours", "title": tr("Heures"),
            "columns": [tr("Jour"), tr("Ouverture")], "rows": hours,
        }));
    }
    (facts.join(". ") + ".", widgets)
}

/// Un trajet en une phrase.
pub fn describe(route: &Route) -> String {
    let home = tr("la maison");
    let from = route
        .origin
        .as_ref()
        .map_or(home, |origin| origin.text.as_str());
    fill(
        tr("{name} : de {from} à {to}, {days}, arrivée à {time}"),
        &[
            ("name", &route.name),
            ("from", from),
            ("to", &route.destination.text),
            ("days", &days(route.days)),
            ("time", &clock(route.arrive.into())),
        ],
    )
}

/// Tableau des trajets.
pub fn list(routes: &[Route]) -> Value {
    let rows: Vec<Value> = routes
        .iter()
        .map(|route| json!([route.name, days(route.days), clock(route.arrive.into())]))
        .collect();
    json!({
        "type": "table",
        "id": "routes",
        "title": tr("Trajets"),
        "columns": [tr("Trajet"), tr("Jours"), tr("Arrivée")],
        "rows": rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Stop;
    use crate::traductions::speak;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn toronto() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    #[test]
    fn met_en_forme() {
        assert_eq!(duration(20), "1 min");
        assert_eq!(duration(2_040), "34 min");
        assert_eq!(duration(3_900), "1 h 05");
        assert_eq!(clock(540), "9 h");
        assert_eq!(clock(485), "8 h 05");
        assert_eq!(distance(850), "850 m");
        assert_eq!(distance(12_440), "12,4 km");
        assert_eq!(distance(254_000), "254 km");
        assert_eq!(days(Days(0b10_0001)), "lundi, samedi");
        speak("en");
        assert_eq!(clock(540), "9:00");
        assert_eq!(distance(12_440), "12.4 km");
        assert_eq!(days(Days::WEEK), "Monday to Friday");
    }

    #[test]
    fn remplit_sans_relire_les_valeurs() {
        assert_eq!(fill("{a} et {b}", &[("a", "{b}"), ("b", "2")]), "{b} et 2");
    }

    #[test]
    fn montre_le_prochain_depart() {
        let zone = toronto();
        let trip = Trip {
            route: Route {
                id: 3,
                name: "Travail".to_owned(),
                origin: None,
                destination: Stop {
                    text: "bureau".to_owned(),
                    id: "ChIJ".to_owned(),
                },
                days: Days::WEEK,
                arrive: 540,
            },
            date: "2027-01-08".parse().unwrap(),
            arrival: at("2027-01-08T14:00:00Z"),
        };
        let moment = |now| Moment {
            now: at(now),
            zone: &zone,
            margin: 10,
        };
        let mut watch = Watch::default();
        let tile = next(&trip, &watch, &moment("2027-01-07T15:00:00Z"));
        assert_eq!(tile[0]["value"], "9 h");
        assert_eq!(tile[0]["detail"], "Heure d'arrivée, demain");
        let drive = Drive {
            seconds: 2_040,
            usual: 1_440,
            ..Drive::default()
        };
        watch.drive = Some((drive, at("2027-01-08T12:30:00Z")));
        let tile = next(&trip, &watch, &moment("2027-01-08T12:30:00Z"));
        assert_eq!(tile[0]["value"], "8 h 16");
        assert_eq!(tile[0]["tone"], "warning");
        assert_eq!(
            tile[0]["detail"],
            "Départ aujourd'hui : 34 min, dont 10 min de trafic. Google Maps"
        );
        assert_eq!(tile[1]["actions"][0]["id"], "left:3:2027-01-08");
        let tile = next(&trip, &watch, &moment("2027-01-08T13:16:00Z"));
        assert_eq!(tile[0]["tone"], "danger");
        // Longtemps avant, ni couleur ni boutons.
        let tile = next(&trip, &watch, &moment("2027-01-08T08:00:00Z"));
        assert_eq!((tile.len(), &tile[0]["tone"]), (1, &json!("neutral")));
    }

    #[test]
    fn decrit_un_lieu() {
        let found = [
            json!({
                "id": "ChIJ1", "displayName": { "text": "Pharmacie {du} Coin" },
                "formattedAddress": "1 rue Principale, Montréal", "timeZone": { "id": "America/Toronto" },
                "location": { "latitude": 45.5, "longitude": -73.6 },
                "businessStatus": "OPERATIONAL", "rating": 4.4, "userRatingCount": 120,
                "nationalPhoneNumber": "(514) 555-0100",
                "websiteUri": "https://www.exemple.ca/magasin/?utm=google",
                "currentOpeningHours": { "openNow": true, "nextCloseTime": "2027-01-09T02:00:00Z",
                    "weekdayDescriptions": ["lundi: 09:00 – 21:00", "mardi: Fermé"] },
            }),
            json!({ "id": "ChIJ2", "displayName": { "text": "Autre" }, "formattedAddress": "2 rue B",
                "location": { "latitude": 45.6, "longitude": -73.6 } }),
        ];
        let now = at("2027-01-08T20:00:00Z");
        let (summary, widgets) = about(&found, None, now, &TimeZone::UTC);
        assert_eq!(
            summary,
            "Pharmacie {du} Coin, 1 rue Principale, Montréal. Ouvert jusqu'à 21 h. \
             Note : 4,4 sur 5 (120 avis). Téléphone : (514) 555-0100. Site : exemple.ca/magasin. \
             Heures : lundi: 09:00 – 21:00 ; mardi: Fermé. Autres réponses possibles : Autre (2 rue B)."
        );
        assert_eq!(widgets[0]["tone"], "good");
        assert_eq!(
            widgets[1]["body"],
            "1 rue Principale, Montréal\n(514) 555-0100\nexemple.ca/magasin"
        );
        assert_eq!(widgets[2]["rows"][1], json!(["mardi", "Fermé"]));
        // Un lieu dont on ne sait presque rien.
        let (summary, widgets) = about(&found[1..], None, now, &TimeZone::UTC);
        assert_eq!(summary, "Autre, 2 rue B. Aucune note.");
        assert_eq!(widgets[0]["type"], "text");
    }
}
