//! Base du module : les caméras et leurs réglages. Leur mot de passe n'y est jamais.

use serde_json::Value as Json;

use crate::bindings::albertos::module::database::{self, Answer, Error, Value};
use crate::traductions::tr;

/// Crée les tables. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    let sql = "CREATE TABLE IF NOT EXISTS cameras (id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL)";
    run(sql, &[])?;
    // Abonnement ouvert dans chaque caméra, pour le reprendre après un redémarrage.
    let sql = "CREATE TABLE IF NOT EXISTS subscriptions (camera INTEGER PRIMARY KEY, place TEXT NOT NULL)";
    run(sql, &[]).map(drop)
}

/// Adresse de l'abonnement laissé ouvert dans une caméra.
pub fn subscription(camera: i64) -> Option<String> {
    let sql = "SELECT place FROM subscriptions WHERE camera = ?";
    let answer = run(sql, &[Value::Integer(camera)]).ok()?;
    match answer.rows.into_iter().next()?.into_iter().next()? {
        Value::Text(place) => Some(place),
        _ => None,
    }
}

/// Retient l'abonnement ouvert dans une caméra ; rien l'oublie.
pub fn keep_subscription(camera: i64, place: Option<&str>) -> Result<(), String> {
    let camera = Value::Integer(camera);
    match place {
        Some(place) => {
            let sql = "INSERT OR REPLACE INTO subscriptions (camera, place) VALUES (?, ?)";
            run(sql, &[camera, Value::Text(place.to_owned())])
        }
        None => run("DELETE FROM subscriptions WHERE camera = ?", &[camera]),
    }
    .map(drop)
}

fn run(sql: &str, params: &[Value]) -> Result<Answer, String> {
    database::execute(sql, params).map_err(|error| match error {
        Error::Full => tr("la place accordée au module est pleine").to_owned(),
        Error::TooMuch(reason) | Error::Forbidden(reason) | Error::Sql(reason) => {
            tr("la base du module refuse : {reason}").replace("{reason}", &reason)
        }
    })
}

/// Toutes les caméras, dans l'ordre de leur ajout.
pub fn cameras() -> Result<Vec<(i64, Json)>, String> {
    let answer = run("SELECT id, content FROM cameras ORDER BY id", &[])?;
    let rows = answer
        .rows
        .into_iter()
        .filter_map(|row| match row.as_slice() {
            [Value::Integer(id), Value::Text(content)] => {
                Some((*id, serde_json::from_str(content).ok()?))
            }
            _ => None,
        });
    Ok(rows.collect())
}

/// Ajoute une caméra, ou change celle de numéro `id` ; rend son numéro.
pub fn save(id: Option<i64>, content: &Json) -> Result<i64, String> {
    let content = Value::Text(content.to_string());
    match id {
        Some(id) => {
            let sql = "UPDATE cameras SET content = ? WHERE id = ?";
            run(sql, &[content, Value::Integer(id)])?;
            Ok(id)
        }
        None => Ok(run("INSERT INTO cameras (content) VALUES (?)", &[content])?.inserted),
    }
}

pub fn remove(id: i64) -> Result<(), String> {
    run("DELETE FROM cameras WHERE id = ?", &[Value::Integer(id)]).map(drop)
}
