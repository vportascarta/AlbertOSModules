//! Ce que la personne et le modèle lisent : jours, heures, phrases et widgets.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::ical::Event;
use crate::traductions::tr;

/// Rendez-vous de la page de repos.
const TILE: usize = 5;

/// Un rendez-vous à l'heure de la maison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub event: Event,
    pub agenda: String,
    /// Premier et dernier jour.
    pub from: Date,
    pub to: Date,
}

impl Shown {
    pub fn new(event: Event, agenda: String, zone: &TimeZone) -> Self {
        let zone = if event.whole { &TimeZone::UTC } else { zone };
        let day = |at: i64| moment(at).to_zoned_datetime(zone.clone()).date();
        // Ce qui finit à minuit ne touche pas le jour suivant.
        let last = event.start.max(event.end - 1);
        Self {
            from: day(event.start),
            to: day(last),
            event,
            agenda,
        }
    }
}

fn moment(at: i64) -> Timestamp {
    Timestamp::from_second(at).unwrap_or_default()
}

pub fn time(at: i64, zone: &TimeZone) -> String {
    let at = moment(at).to_zoned_datetime(zone.clone());
    let text = if at.minute() == 0 {
        tr("{hour} h")
    } else {
        tr("{hour} h {minute}")
    };
    text.replace("{hour}", &at.hour().to_string())
        .replace("{minute}", &format!("{:02}", at.minute()))
}

fn weekday(date: Date) -> &'static str {
    match date.weekday().to_monday_zero_offset() {
        0 => tr("lundi"),
        1 => tr("mardi"),
        2 => tr("mercredi"),
        3 => tr("jeudi"),
        4 => tr("vendredi"),
        5 => tr("samedi"),
        _ => tr("dimanche"),
    }
}

/// Le jour en abrégé au-dessus de son numéro, comme sur un calendrier.
fn short(date: Date) -> String {
    let name = match date.weekday().to_monday_zero_offset() {
        0 => tr("lun."),
        1 => tr("mar."),
        2 => tr("mer."),
        3 => tr("jeu."),
        4 => tr("ven."),
        5 => tr("sam."),
        _ => tr("dim."),
    };
    format!("{name}\n{}", date.day())
}

fn month(date: Date) -> &'static str {
    match date.month() {
        1 => tr("janvier"),
        2 => tr("février"),
        3 => tr("mars"),
        4 => tr("avril"),
        5 => tr("mai"),
        6 => tr("juin"),
        7 => tr("juillet"),
        8 => tr("août"),
        9 => tr("septembre"),
        10 => tr("octobre"),
        11 => tr("novembre"),
        _ => tr("décembre"),
    }
}

/// « jeudi 24 décembre ».
pub fn long(date: Date) -> String {
    let day = match date.day() {
        1 => tr("1er").to_owned(),
        day => day.to_string(),
    };
    tr("{weekday} {day} {month}")
        .replace("{weekday}", weekday(date))
        .replace("{day}", &day)
        .replace("{month}", month(date))
}

/// « aujourd'hui », « demain », ou rien.
fn soon(date: Date, today: Date) -> &'static str {
    match (date - today).get_days() {
        0 => tr("aujourd'hui"),
        1 => tr("demain"),
        _ => "",
    }
}

/// « de 9 h 30 à 10 h », ou « toute la journée ».
fn hours(shown: &Shown, zone: &TimeZone) -> String {
    let event = &shown.event;
    if event.whole {
        return if shown.from == shown.to {
            tr("toute la journée").to_owned()
        } else {
            tr("jusqu'au {date}").replace("{date}", &long(shown.to))
        };
    }
    let start = time(event.start, zone);
    if event.end <= event.start {
        return tr("à {time}").replace("{time}", &start);
    }
    let mut end = time(event.end, zone);
    if shown.from != shown.to {
        end = format!("{end}, {}", long(shown.to));
    }
    tr("de {start} à {end}")
        .replace("{start}", &start)
        .replace("{end}", &end)
}

pub fn title(event: &Event) -> &str {
    if event.title.is_empty() {
        tr("Sans titre")
    } else {
        &event.title
    }
}

/// Une ligne par rendez-vous, pour le modèle. `several` : nomme aussi l'agenda.
pub fn summary(found: &[Shown], several: bool, zone: &TimeZone) -> String {
    let lines = found.iter().map(|shown| {
        let mut line = format!(
            "- {}, {}{}{}",
            long(shown.from),
            hours(shown, zone),
            tr(" : "),
            title(&shown.event)
        );
        if !shown.event.place.is_empty() {
            line = format!("{line} ({})", shown.event.place);
        }
        if several {
            line = format!("{line} [{}]", shown.agenda);
        }
        line
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn timeline(id: &str, title: &str, items: &[Value]) -> Value {
    json!({ "type": "timeline", "id": id, "title": title, "items": items })
}

/// Un rendez-vous d'une liste. Avec `today`, la colonne de gauche dit le jour, et l'heure
/// passe dessous ; sans lui, la carte est déjà celle d'un jour.
fn item(shown: &Shown, today: Option<Date>, zone: &TimeZone) -> Value {
    let event = &shown.event;
    let hour = if event.whole {
        hours(shown, zone)
    } else {
        time(event.start, zone)
    };
    let (left, when) = match today {
        Some(today) => {
            let day = shown.from.max(today);
            (short(day), [soon(day, today).to_owned(), hour])
        }
        None if event.whole => (String::new(), [String::new(), hour]),
        None => (hour, Default::default()),
    };
    let detail = when.into_iter().chain([event.place.clone()]);
    let detail: Vec<String> = detail.filter(|part| !part.is_empty()).collect();
    json!({ "time": left, "label": title(event), "detail": detail.join(" · ") })
}

/// La page de repos : ce qui vient.
pub fn tile(coming: &[Shown], today: Date, zone: &TimeZone) -> Value {
    if coming.is_empty() {
        let body = tr("Rien dans les sept prochains jours.");
        return json!([{ "type": "text", "id": "next", "title": tr("Agenda"), "body": body }]);
    }
    let items = coming.iter().take(TILE);
    let items: Vec<Value> = items.map(|shown| item(shown, Some(today), zone)).collect();
    json!([timeline("next", tr("Agenda"), &items)])
}

/// La réponse à l'écran : une carte par jour.
pub fn cards(found: &[Shown], zone: &TimeZone) -> Value {
    let days = found.chunk_by(|one, other| one.from == other.from);
    let cards = days.take(8).map(|day| {
        let items = day.iter().take(20).map(|shown| item(shown, None, zone));
        timeline("day", &long(day[0].from), &items.collect::<Vec<_>>())
    });
    cards.collect()
}

/// Premier instant d'un jour, à la maison.
pub fn midnight(date: Date, zone: &TimeZone) -> i64 {
    let start = date.to_zoned_datetime(zone.clone());
    start.map_or(0, |start| start.timestamp().as_second())
}

/// Vrai si ce rendez-vous touche une des `days` journées qui commencent à `from`.
pub fn within(shown: &Shown, from: Date, days: i64) -> bool {
    let until = from.checked_add(days.days()).unwrap_or(Date::MAX);
    shown.to >= from && shown.from < until
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    fn shown(title: &str, start: &str, minutes: i64, whole: bool) -> Shown {
        let start = start.parse::<Timestamp>().unwrap().as_second();
        let event = Event {
            key: title.to_owned(),
            title: title.to_owned(),
            place: "Salle 2".to_owned(),
            start,
            end: start + minutes * 60,
            whole,
        };
        Shown::new(event, "Travail".to_owned(), &zone())
    }

    #[test]
    fn dit_le_jour_et_l_heure_de_la_maison() {
        let late = shown("Film", "2026-12-25T02:30:00Z", 90, false);
        let trip = shown("Voyage", "2026-12-28T00:00:00Z", 3 * 1440, true);
        let text = summary(&[late.clone(), trip.clone()], true, &zone());
        assert_eq!(
            text,
            "- jeudi 24 décembre, de 21 h 30 à 23 h : Film (Salle 2) [Travail]\n\
             - lundi 28 décembre, jusqu'au mercredi 30 décembre : Voyage (Salle 2) [Travail]"
        );
        let day = |day| Date::new(2026, 12, day).unwrap();
        assert_eq!(long(Date::new(2027, 1, 1).unwrap()), "vendredi 1er janvier");
        assert!(within(&late, day(24), 1) && !within(&late, day(25), 1));
        assert!(within(&trip, day(30), 1) && !within(&trip, day(31), 7));
    }

    #[test]
    fn la_tuile_dit_quel_jour() {
        let today = Date::new(2026, 12, 24).unwrap();
        let trip = shown("Voyage", "2026-12-23T00:00:00Z", 3 * 1440, true);
        let film = shown("Film", "2026-12-26T15:00:00Z", 0, false);
        let tile = tile(&[trip, film], today, &zone());
        let items = tile[0]["items"].as_array().unwrap();
        // Une journée entière dit son jour comme les autres, et non rien.
        assert_eq!(
            (&items[0]["time"], &items[0]["detail"]),
            (
                &json!("jeu.\n24"),
                &json!("aujourd'hui · jusqu'au vendredi 25 décembre · Salle 2")
            )
        );
        assert_eq!(
            (&items[1]["time"], &items[1]["detail"]),
            (&json!("sam.\n26"), &json!("10 h · Salle 2"))
        );
        assert_eq!(super::tile(&[], today, &zone())[0]["type"], "text");
    }
}
