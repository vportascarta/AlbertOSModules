//! Base du module : les caméras et leurs réglages. Leur mot de passe n'y est jamais.

use serde_json::Value as Json;

use crate::bindings::albertos::module::database::{self, Answer, Error, Value};
use crate::traductions::tr;

/// Crée la table. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    let sql = "CREATE TABLE IF NOT EXISTS cameras (id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL)";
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
