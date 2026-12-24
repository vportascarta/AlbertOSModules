//! Jours fériés, module d'AlbertOS en Rust.

mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

use std::cell::RefCell;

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
const PROVINCES: [(&str, &str); 4] = [
    ("QC", "Québec"),
    ("ON", "Ontario"),
    ("NB", "Nouveau-Brunswick"),
    ("MB", "Manitoba"),
];

thread_local! {
    /// Le module reste chargé : sa mémoire dure entre les appels.
    static PROVINCE: RefCell<String> = RefCell::new("QC".to_owned());
}

struct Holidays;

impl Guest for Holidays {
    fn describe() -> String {
        json!({
            "name": "Jours fériés",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Prochains jours fériés de ta province.",
            "hosts": [{ "host": "canada-holidays.ca", "why": "Lire les jours fériés" }],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": PROVINCES.map(|(value, label)| json!({ "value": value, "label": label })),
            }],
            "refresh_seconds": 21_600,
            "tools": [{
                "name": "next_holidays",
                "title": "Prochains jours fériés",
                "description": "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
                "parameters": { "type": "object", "properties": {} }
            }]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let chosen = config["province"].as_str().unwrap_or_default();
        if !PROVINCES.iter().any(|(id, _)| *id == chosen) {
            return Err(format!("province inconnue : {chosen}"));
        }
        PROVINCE.set(chosen.to_owned());
        Ok(())
    }

    fn call(tool: String, _args: String) -> Result<Reply, String> {
        if tool != "next_holidays" {
            return Err(format!("outil inconnu : {tool}"));
        }
        let days = upcoming()?;
        let text: Vec<_> = days
            .iter()
            .map(|[name, when]| format!("{name}, {when}"))
            .collect();
        Ok(Reply {
            summary: format!("Prochains jours fériés : {}.", text.join(" ; ")),
            widgets: json!([{ "type": "table", "title": "Jours fériés", "columns": ["Jour", "Date"], "rows": days }])
                .to_string(),
        })
    }

    fn refresh() -> Result<String, String> {
        let days = upcoming()?;
        let [name, when] = days.first().ok_or("aucun jour férié à venir")?;
        Ok(
            json!([{ "type": "kpi", "title": "Prochain congé", "value": name, "detail": when }])
                .to_string(),
        )
    }

    fn on_action(id: String) -> Result<(), String> {
        Err(format!("bouton inconnu : {id}"))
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
        bindings::log(&format!("jours fériés : {error}"));
        "le service des jours fériés ne répond pas".to_owned()
    })?;
    read(&parse(&body)?).ok_or_else(|| "réponse inattendue du service des jours fériés".to_owned())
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
                day["nameFr"].as_str()?.to_owned(),
                spell(day["date"].as_str()?)?,
            ])
        })
        .collect()
}

/// « 2026-12-25 » devient « vendredi 25 décembre ».
fn spell(date: &str) -> Option<String> {
    let mut parts = date.split('-').map(|part| part.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let name = MONTHS.get(month.checked_sub(1)?)?;
    // Jour de la semaine, formule de Sakamoto.
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month - 1];
    let year = if month < 3 { year - 1 } else { year };
    let weekday = DAYS[(year + year / 4 - year / 100 + year / 400 + shift + day) % 7];
    let day = if day == 1 {
        "1er".to_owned()
    } else {
        day.to_string()
    };
    Some(format!("{weekday} {day} {name}"))
}

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| format!("réponse illisible : {error}"))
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
            "nextHoliday": { "date": "2027-06-24", "nameFr": "Fête nationale" },
        }});
        let days = read(&body).unwrap();
        assert_eq!(days[0], ["Fête nationale", "jeudi 24 juin"]);
        assert_eq!(days[1], ["Fête du Canada", "jeudi 1er juillet"]);
        assert_eq!(days.len(), 2);
    }
}
