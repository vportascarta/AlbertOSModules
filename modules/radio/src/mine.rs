//! Stations ajoutées à la main, dans la base du module.

use serde_json::{Value as Json, json};

use crate::bindings::albertos::module::database::{self, Answer, Error, Value};
use crate::station::Station;
use crate::traductions::{all, tr};

/// Début de l'identifiant d'une station de cette liste.
pub const PREFIX: &str = "mine:";
const MOST: usize = 50;

/// Description de la liste, pour la page d'administration.
pub fn list() -> Json {
    json!({
        "name": "stations",
        "title": all("Mes stations"),
        "hint": all("Pour une station absente de Radio Browser. Donne l'adresse du flux, pas celle du site."),
        "fields": [
            { "key": "name", "label": all("Nom"), "required": true },
            { "key": "url", "label": all("Adresse du flux"), "kind": "url", "for": ["media"], "required": true },
        ],
    })
}

/// Crée la table. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    let sql = "CREATE TABLE IF NOT EXISTS stations (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, url TEXT NOT NULL)";
    run(sql, &[]).map(drop)
}

fn run(sql: &str, params: &[Value]) -> Result<Answer, String> {
    database::execute(sql, params).map_err(|error| match error {
        Error::Full => tr("la place accordée au module est pleine").to_owned(),
        Error::TooMuch(reason) | Error::Forbidden(reason) | Error::Sql(reason) => {
            tr("la base du module refuse : {reason}").replace("{reason}", &reason)
        }
    })
}

pub fn stations() -> Result<Vec<Station>, String> {
    let answer = run("SELECT id, name, url FROM stations ORDER BY name", &[])?;
    let rows = answer
        .rows
        .into_iter()
        .filter_map(|row| match row.as_slice() {
            [Value::Integer(id), Value::Text(name), Value::Text(url)] => Some(Station {
                id: format!("{PREFIX}{id}"),
                name: name.clone(),
                url: url.clone(),
                ..Station::default()
            }),
            _ => None,
        });
    Ok(rows.collect())
}

/// Nom et adresse saisis, ou ce qui manque.
fn checked(values: &Json) -> Result<(String, String), String> {
    let text = |key: &str| values[key].as_str().unwrap_or_default().trim().to_owned();
    let (name, url) = (text("name"), text("url"));
    if name.is_empty() {
        return Err(tr("donne un nom à la station").to_owned());
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(tr("l'adresse du flux commence par http:// ou https://").to_owned());
    }
    Ok((name, url))
}

/// Répond à la page d'administration.
pub fn answer(gesture: &str, args: &Json) -> Result<Json, String> {
    let id = args["id"].as_str().and_then(|id| id.parse::<i64>().ok());
    match gesture {
        "list" => {
            let rows = stations()?.into_iter().map(|station| {
                json!({
                    "id": station.id.trim_start_matches(PREFIX),
                    "title": station.name,
                    "detail": station.url,
                    "values": { "name": station.name, "url": station.url },
                })
            });
            Ok(rows.collect())
        }
        "save" => {
            let (name, url) = checked(&args["values"])?;
            let (name, url) = (Value::Text(name), Value::Text(url));
            let id = if let Some(id) = id {
                let sql = "UPDATE stations SET name = ?, url = ? WHERE id = ?";
                run(sql, &[name, url, Value::Integer(id)])?;
                id
            } else {
                if stations()?.len() >= MOST {
                    return Err(tr("cinquante stations au plus").to_owned());
                }
                run(
                    "INSERT INTO stations (name, url) VALUES (?, ?)",
                    &[name, url],
                )?
                .inserted
            };
            Ok(json!({ "id": id.to_string() }))
        }
        "delete" => {
            let id = id.ok_or_else(|| tr("cette station n'existe plus").to_owned())?;
            run("DELETE FROM stations WHERE id = ?", &[Value::Integer(id)])?;
            Ok(json!({}))
        }
        _ => Err(tr("action inconnue").to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_une_adresse_qui_n_en_est_pas_une() {
        let values = |url: &str| json!({ "name": " Ma radio ", "url": url });
        let fine = checked(&values(" http://192.168.1.5:8000/flux ")).unwrap();
        assert_eq!(
            fine,
            (
                "Ma radio".to_owned(),
                "http://192.168.1.5:8000/flux".to_owned()
            )
        );
        checked(&values("file:///etc/passwd")).unwrap_err();
        checked(&json!({ "url": "http://a.ca" })).unwrap_err();
    }
}
