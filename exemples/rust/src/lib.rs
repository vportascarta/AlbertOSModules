//! Jours fériés, module d'AlbertOS en Rust.

mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

use std::cell::RefCell;

use bindings::albertos::module::database::{self, Value as Cell};
use bindings::albertos::module::{http, log};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use serde_json::{Value, json};

/// Langues du module, après le français qui sert de clé.
const LANGUAGES: [&str; 4] = ["en", "es", "it", "pt"];
/// Chaque texte français, puis ses traductions dans l'ordre de `LANGUAGES`.
const TEXTS: [(&str, [&str; 4]); 17] = [
    (
        "Jours fériés",
        ["Public holidays", "Festivos", "Giorni festivi", "Feriados"],
    ),
    (
        "Prochains jours fériés de ta province.",
        [
            "Upcoming public holidays in your province.",
            "Próximos festivos de tu provincia.",
            "Prossimi giorni festivi della tua provincia.",
            "Próximos feriados da sua província.",
        ],
    ),
    (
        "Lire les jours fériés",
        [
            "Read the public holidays",
            "Leer los festivos",
            "Leggere i giorni festivi",
            "Ler os feriados",
        ],
    ),
    (
        "Prochains jours fériés",
        [
            "Upcoming public holidays",
            "Próximos festivos",
            "Prossimi giorni festivi",
            "Próximos feriados",
        ],
    ),
    (
        "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
        [
            "Gives the upcoming public holidays in the province of the home, until the end of the year.",
            "Da los próximos festivos de la provincia de la casa, hasta fin de año.",
            "Dà i prossimi giorni festivi della provincia di casa, fino alla fine dell'anno.",
            "Informa os próximos feriados da província da casa, até o fim do ano.",
        ],
    ),
    (
        "province inconnue : ",
        [
            "unknown province: ",
            "provincia desconocida: ",
            "provincia sconosciuta: ",
            "província desconhecida: ",
        ],
    ),
    (
        "outil inconnu : ",
        [
            "unknown tool: ",
            "herramienta desconocida: ",
            "strumento sconosciuto: ",
            "ferramenta desconhecida: ",
        ],
    ),
    (
        "bouton inconnu : ",
        [
            "unknown button: ",
            "botón desconocido: ",
            "pulsante sconosciuto: ",
            "botão desconhecido: ",
        ],
    ),
    (
        "Prochains jours fériés : ",
        [
            "Upcoming public holidays: ",
            "Próximos festivos: ",
            "Prossimi giorni festivi: ",
            "Próximos feriados: ",
        ],
    ),
    ("Jour", ["Holiday", "Festivo", "Festività", "Feriado"]),
    ("Date", ["Date", "Fecha", "Data", "Data"]),
    (
        "Prochain congé",
        [
            "Next holiday",
            "Próximo festivo",
            "Prossima festività",
            "Próximo feriado",
        ],
    ),
    (
        "jours fériés : ",
        [
            "public holidays: ",
            "festivos: ",
            "giorni festivi: ",
            "feriados: ",
        ],
    ),
    (
        "le service des jours fériés ne répond pas",
        [
            "the public holiday service isn't responding",
            "el servicio de festivos no responde",
            "il servizio dei giorni festivi non risponde",
            "o serviço de feriados não responde",
        ],
    ),
    (
        "aucun jour férié à venir",
        [
            "no upcoming public holiday",
            "ningún festivo próximo",
            "nessun giorno festivo in arrivo",
            "nenhum feriado próximo",
        ],
    ),
    (
        "réponse inattendue du service des jours fériés",
        [
            "unexpected reply from the public holiday service",
            "respuesta inesperada del servicio de festivos",
            "risposta inattesa del servizio dei giorni festivi",
            "resposta inesperada do serviço de feriados",
        ],
    ),
    (
        "réponse illisible : ",
        [
            "unreadable reply: ",
            "respuesta ilegible: ",
            "risposta illeggibile: ",
            "resposta ilegível: ",
        ],
    ),
];
/// Écriture d'une date : langue, jours, mois, ordre et premier du mois.
const DATES: [(&str, [&str; 7], [&str; 12], &str, &str); 5] = [
    (
        "fr",
        [
            "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
        ],
        [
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
        ],
        "{weekday} {day} {month}",
        "1er",
    ),
    (
        "en",
        [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ],
        [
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
        ],
        "{weekday}, {month} {day}",
        "1",
    ),
    (
        "es",
        [
            "domingo",
            "lunes",
            "martes",
            "miércoles",
            "jueves",
            "viernes",
            "sábado",
        ],
        [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        "{weekday}, {day} de {month}",
        "1",
    ),
    (
        "it",
        [
            "domenica",
            "lunedì",
            "martedì",
            "mercoledì",
            "giovedì",
            "venerdì",
            "sabato",
        ],
        [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
        "{weekday} {day} {month}",
        "1º",
    ),
    (
        "pt",
        [
            "domingo",
            "segunda-feira",
            "terça-feira",
            "quarta-feira",
            "quinta-feira",
            "sexta-feira",
            "sábado",
        ],
        [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        "{weekday}, {day} de {month}",
        "1º",
    ),
];
const PROVINCES: [(&str, &str); 4] = [
    ("QC", "Québec"),
    ("ON", "Ontario"),
    ("NB", "Nouveau-Brunswick"),
    ("MB", "Manitoba"),
];

thread_local! {
    /// Le module reste chargé : sa mémoire dure entre les appels.
    static LANGUAGE: RefCell<String> = RefCell::new("fr".to_owned());
    static PROVINCE: RefCell<String> = RefCell::new("QC".to_owned());
}

fn translations(french: &str) -> Option<[&'static str; 4]> {
    let (_, texts) = TEXTS.iter().find(|(known, _)| *known == french)?;
    Some(*texts)
}

/// Texte dans la langue de l'appareil ; le français sert de repli.
fn tr(french: &'static str) -> &'static str {
    let place = LANGUAGE.with_borrow(|code| LANGUAGES.iter().position(|known| known == code));
    place
        .and_then(|place| Some(translations(french)?[place]))
        .unwrap_or(french)
}

/// Texte dans toutes les langues, pour la description : `all("…")`.
fn all(french: &str) -> Value {
    let mut texts = json!({ "fr": french });
    for (code, text) in LANGUAGES
        .iter()
        .zip(translations(french).into_iter().flatten())
    {
        texts[code] = json!(text);
    }
    texts
}

struct Holidays;

impl Guest for Holidays {
    fn describe() -> String {
        // Un texte montré à la personne peut être donné dans plusieurs langues.
        json!({
            // Le même d'une version à l'autre. Mets ton nom d'auteur à la place d'« exemple ».
            "id": "exemple.jours-feries",
            "name": all("Jours fériés"),
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Prochains jours fériés de ta province."),
            // Ce que la personne lui permet, avec la raison de chaque demande.
            "permissions": [
                { "name": "http", "why": all("Lire les jours fériés"), "hosts": ["canada-holidays.ca"] },
                // Une base SQLite privée, pour retenir la dernière réponse.
                { "name": "database" },
            ],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": PROVINCES.map(|(value, label)| json!({ "value": value, "label": label })),
            }],
            "refresh_seconds": 21_600,
            "tools": [{
                "name": "next_holidays",
                "title": all("Prochains jours fériés"),
                "description": all("Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année."),
                "parameters": { "type": "object", "properties": {} }
            }]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let language = config["language"].as_str().unwrap_or("fr");
        // « pt-BR » vaut « pt ».
        LANGUAGE.set(language.split('-').next().unwrap_or("fr").to_owned());
        let chosen = config["province"].as_str().unwrap_or_default();
        if !PROVINCES.iter().any(|(id, _)| *id == chosen) {
            return Err(format!("{}{chosen}", tr("province inconnue : ")));
        }
        PROVINCE.set(chosen.to_owned());
        // La personne peut effacer ces données à tout moment : la table se recrée ici.
        let table = "CREATE TABLE IF NOT EXISTS replies (province TEXT PRIMARY KEY, body TEXT)";
        database::execute(table, &[]).map_err(broken)?;
        Ok(())
    }

    fn call(tool: String, _args: String) -> Result<Reply, String> {
        if tool != "next_holidays" {
            return Err(format!("{}{tool}", tr("outil inconnu : ")));
        }
        let days = upcoming()?;
        let text: Vec<_> = days
            .iter()
            .map(|[name, when]| format!("{name}, {when}"))
            .collect();
        Ok(Reply {
            summary: format!("{}{}.", tr("Prochains jours fériés : "), text.join(" ; ")),
            widgets: json!([{ "type": "table", "title": tr("Jours fériés"), "columns": [tr("Jour"), tr("Date")], "rows": days }])
                .to_string(), images: Vec::new() })
    }

    fn refresh() -> Result<String, String> {
        let days = upcoming()?;
        let [name, when] = days.first().ok_or(tr("aucun jour férié à venir"))?;
        Ok(
            json!([{ "type": "kpi", "id": "next", "title": tr("Prochain congé"), "value": name, "detail": when }])
                .to_string(),
        )
    }

    fn on_action(id: String) -> Result<(), String> {
        Err(format!("{}{id}", tr("bouton inconnu : ")))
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

    // Permissions, identifiants et tâches : ce module ne s'en sert pas.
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

bindings::export!(Holidays with_types_in bindings);

/// Nom et date des jours fériés à venir. Sans réseau, la dernière réponse gardée suffit.
fn upcoming() -> Result<Vec<[String; 2]>, String> {
    let province = PROVINCE.with_borrow(Clone::clone);
    let url = format!("https://canada-holidays.ca/api/v1/provinces/{province}");
    match download(&url) {
        Ok(body) => keep(&province, body)?,
        Err(error) => log::write(&format!("{}{error}", tr("jours fériés : "))),
    }
    let body = kept(&province)?.ok_or(tr("le service des jours fériés ne répond pas"))?;
    read(&parse(&body)?)
        .ok_or_else(|| tr("réponse inattendue du service des jours fériés").to_owned())
}

/// Demande les jours fériés. Après le dernier de l'année, ce sont ceux de la suivante.
fn download(url: &str) -> Result<String, String> {
    let body = http::request("GET", url, &[], None)?;
    match year_over(&parse(&body)?) {
        Some(year) => http::request("GET", &format!("{url}?year={}", year + 1), &[], None),
        None => Ok(body),
    }
}

/// Année de cette réponse, si tous ses jours fériés sont passés.
fn year_over(body: &Value) -> Option<u16> {
    let province = &body["province"];
    if province["nextHoliday"].is_object() {
        return None;
    }
    let last = province["holidays"].as_array()?.last()?;
    last["date"].as_str()?.get(..4)?.parse().ok()
}

/// Retient une réponse. Les valeurs se donnent à part, jamais dans le texte SQL.
fn keep(province: &str, body: String) -> Result<(), String> {
    let values = [Cell::Text(province.to_owned()), Cell::Text(body)];
    let sql = "INSERT OR REPLACE INTO replies (province, body) VALUES (?, ?)";
    database::execute(sql, &values).map(drop).map_err(broken)
}

/// Dernière réponse retenue pour cette province.
fn kept(province: &str) -> Result<Option<String>, String> {
    let sql = "SELECT body FROM replies WHERE province = ?";
    let found = database::execute(sql, &[Cell::Text(province.to_owned())]).map_err(broken)?;
    Ok(match found.rows.first().and_then(|row| row.first()) {
        Some(Cell::Text(body)) => Some(body.clone()),
        _ => None,
    })
}

fn broken(error: database::Error) -> String {
    format!("{}{error:?}", tr("jours fériés : "))
}

/// Lit la réponse ; l'API dit elle-même quel jour est le prochain, sauf pour une année à venir.
fn read(body: &Value) -> Option<Vec<[String; 2]>> {
    let province = &body["province"];
    let days = province["holidays"].as_array()?;
    let first = province.get("nextHoliday").or(days.first())?;
    let next = first["date"].as_str()?;
    // Le service nomme les jours en français et en anglais seulement.
    let french = LANGUAGE.with_borrow(|code| !LANGUAGES.contains(&code.as_str()));
    let name = if french { "nameFr" } else { "nameEn" };
    days.iter()
        .filter(|day| day["date"].as_str().is_some_and(|date| date > next))
        .fold(vec![first], |mut days, day| {
            days.push(day);
            days
        })
        .into_iter()
        .map(|day| {
            Some([
                day[name].as_str()?.to_owned(),
                spell(day["date"].as_str()?)?,
            ])
        })
        .collect()
}

/// « 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 ».
fn spell(date: &str) -> Option<String> {
    let mut parts = date.split('-').map(|part| part.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    // Jour de la semaine, formule de Sakamoto.
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4].get(month.checked_sub(1)?)?;
    let year = if month < 3 { year - 1 } else { year };
    let weekday = (year + year / 4 - year / 100 + year / 400 + shift + day) % 7;
    let (_, days, months, order, first) = LANGUAGE.with_borrow(|code| {
        let found = DATES.iter().find(|(known, ..)| known == code);
        found.unwrap_or(&DATES[0])
    });
    let day = day.to_string();
    let day = if day == "1" { first } else { day.as_str() };
    let text = order.replace("{weekday}", days[weekday]);
    Some(
        text.replace("{day}", day)
            .replace("{month}", months[month - 1]),
    )
}

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| format!("{}{error}", tr("réponse illisible : ")))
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
        assert_eq!(year_over(&body), None);

        // Le 26 décembre, l'API n'a plus de prochain jour : l'année suivante commence au premier.
        let mut over = body.clone();
        over["province"]
            .as_object_mut()
            .unwrap()
            .remove("nextHoliday");
        assert_eq!(year_over(&over), Some(2027));
        assert_eq!(read(&over).unwrap().len(), 3);

        let next = &body["province"]["nextHoliday"];
        let body = json!({ "province": { "holidays": [], "nextHoliday": next } });
        for (code, when) in [
            ("en", "Thursday, June 24"),
            ("es", "jueves, 24 de junio"),
            ("it", "giovedì 24 giugno"),
            ("pt", "quinta-feira, 24 de junho"),
        ] {
            LANGUAGE.set(code.to_owned());
            assert_eq!(read(&body).unwrap(), [["National Holiday", when]]);
        }
        assert_eq!(tr("Jour"), "Feriado");
        assert_eq!(all("Jour")["it"], "Festività");
        // Une langue inconnue s'affiche en français.
        LANGUAGE.set("de".to_owned());
        assert_eq!(spell("2027-07-01").unwrap(), "jeudi 1er juillet");
        assert_eq!(tr("Jour"), "Jour");
    }
}
