//! Jours fériés, module d'AlbertOS en Rust.

mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

use std::cell::{Cell, RefCell};

use bindings::{Guest, Reply};
use serde_json::{Value, json};

const DAYS: [&str; 7] = [
    "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
];
const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const DAYS_EN: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const PROVINCES: [(&str, &str); 4] = [
    ("QC", "Québec"),
    ("ON", "Ontario"),
    ("NB", "Nouveau-Brunswick"),
    ("MB", "Manitoba"),
];

thread_local! {
    /// Le module reste chargé : sa mémoire dure entre les appels.
    static ENGLISH: Cell<bool> = const { Cell::new(false) };
    static PROVINCE: RefCell<String> = RefCell::new("QC".to_owned());
}

/// Choisit le texte dans la langue de l'appareil.
fn tr(french: &'static str, english: &'static str) -> &'static str {
    if ENGLISH.get() { english } else { french }
}

struct Holidays;

impl Guest for Holidays {
    fn describe() -> String {
        // Un texte montré à la personne peut être donné dans plusieurs langues.
        json!({
            "name": { "fr": "Jours fériés", "en": "Public holidays" },
            "version": env!("CARGO_PKG_VERSION"),
            "description": {
                "fr": "Prochains jours fériés de ta province.",
                "en": "Upcoming public holidays in your province."
            },
            "hosts": [{
                "host": "canada-holidays.ca",
                "why": { "fr": "Lire les jours fériés", "en": "Read the public holidays" }
            }],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": PROVINCES.map(|(value, label)| json!({ "value": value, "label": label })),
            }],
            "refresh_seconds": 21_600,
            "tools": [{
                "name": "next_holidays",
                "title": { "fr": "Prochains jours fériés", "en": "Upcoming public holidays" },
                "description": {
"fr": "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
"en": "Gives the upcoming public holidays in the province of the home, until the end of the year."
},
                "parameters": { "type": "object", "properties": {} }
            }]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        ENGLISH.set(
            config["language"]
                .as_str()
                .is_some_and(|code| code.starts_with("en")),
        );
        let chosen = config["province"].as_str().unwrap_or_default();
        if !PROVINCES.iter().any(|(id, _)| *id == chosen) {
            return Err(format!(
                "{}{chosen}",
                tr("province inconnue : ", "unknown province: ")
            ));
        }
        PROVINCE.set(chosen.to_owned());
        Ok(())
    }

    fn call(tool: String, _args: String) -> Result<Reply, String> {
        if tool != "next_holidays" {
            return Err(format!(
                "{}{tool}",
                tr("outil inconnu : ", "unknown tool: ")
            ));
        }
        let days = upcoming()?;
        let text: Vec<_> = days
            .iter()
            .map(|[name, when]| format!("{name}, {when}"))
            .collect();
        Ok(Reply {
            summary: format!("{}{}.", tr("Prochains jours fériés : ", "Upcoming public holidays: "), text.join(" ; ")),
            widgets: json!([{ "type": "table", "title": tr("Jours fériés", "Public holidays"), "columns": [tr("Jour", "Holiday"), "Date"], "rows": days }])
                .to_string(),
        })
    }

    fn refresh() -> Result<String, String> {
        let days = upcoming()?;
        let [name, when] = days
            .first()
            .ok_or(tr("aucun jour férié à venir", "no upcoming public holiday"))?;
        Ok(
            json!([{ "type": "kpi", "id": "next", "title": tr("Prochain congé", "Next holiday"), "value": name, "detail": when }])
                .to_string(),
        )
    }

    fn on_action(id: String) -> Result<(), String> {
        Err(format!(
            "{}{id}",
            tr("bouton inconnu : ", "unknown button: ")
        ))
    }

    fn on_message(_socket: u32, _message: String) -> bool {
        false
    }

    fn on_close(_socket: u32) {}
}

bindings::export!(Holidays with_types_in bindings);

/// Nom et date des jours fériés à venir.
fn upcoming() -> Result<Vec<[String; 2]>, String> {
    let url =
        PROVINCE.with_borrow(|id| format!("https://canada-holidays.ca/api/v1/provinces/{id}"));
    let body = bindings::http_request("GET", &url, &[], None).map_err(|error| {
        bindings::log(&format!(
            "{}{error}",
            tr("jours fériés : ", "public holidays: ")
        ));
        tr(
            "le service des jours fériés ne répond pas",
            "the public holiday service isn't responding",
        )
        .to_owned()
    })?;
    read(&parse(&body)?).ok_or_else(|| {
        tr(
            "réponse inattendue du service des jours fériés",
            "unexpected reply from the public holiday service",
        )
        .to_owned()
    })
}

/// Lit la réponse ; l'API dit elle-même quel jour est le prochain.
fn read(body: &Value) -> Option<Vec<[String; 2]>> {
    let province = &body["province"];
    let next = province["nextHoliday"]["date"].as_str()?;
    let days = province["holidays"].as_array()?.iter();
    days.filter(|day| day["date"].as_str().is_some_and(|date| date > next))
        .fold(vec![&province["nextHoliday"]], |mut days, day| {
            days.push(day);
            days
        })
        .into_iter()
        .map(|day| {
            Some([
                day[tr("nameFr", "nameEn")].as_str()?.to_owned(),
                spell(day["date"].as_str()?)?,
            ])
        })
        .collect()
}

/// « 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 ».
fn spell(date: &str) -> Option<String> {
    let mut parts = date.split('-').map(|part| part.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let english = ENGLISH.get();
    let months = if english { MONTHS_EN } else { MONTHS };
    let name = months.get(month.checked_sub(1)?)?;
    // Jour de la semaine, formule de Sakamoto.
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month - 1];
    let year = if month < 3 { year - 1 } else { year };
    let days = if english { DAYS_EN } else { DAYS };
    let weekday = days[(year + year / 4 - year / 100 + year / 400 + shift + day) % 7];
    if english {
        return Some(format!("{weekday}, {name} {day}"));
    }
    let day = if day == 1 {
        "1er".to_owned()
    } else {
        day.to_string()
    };
    Some(format!("{weekday} {day} {name}"))
}

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| {
        format!(
            "{}{error}",
            tr("réponse illisible : ", "unreadable reply: ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garde_les_jours_a_venir() {
        let body = json!({ "province": {
            "holidays": [
                { "date": "2027-01-01", "nameFr": "Jour de l’An" },
                { "date": "2027-06-24", "nameFr": "Fête nationale" },
                { "date": "2027-07-01", "nameFr": "Fête du Canada" },
            ],
            "nextHoliday": { "date": "2027-06-24", "nameFr": "Fête nationale", "nameEn": "National Holiday" },
        }});
        let days = read(&body).unwrap();
        assert_eq!(days[0], ["Fête nationale", "jeudi 24 juin"]);
        assert_eq!(days[1], ["Fête du Canada", "jeudi 1er juillet"]);
        assert_eq!(days.len(), 2);

        ENGLISH.set(true);
        let next = &body["province"]["nextHoliday"];
        let body = json!({ "province": { "holidays": [], "nextHoliday": next } });
        assert_eq!(
            read(&body).unwrap(),
            [["National Holiday", "Thursday, June 24"]]
        );
    }
}
