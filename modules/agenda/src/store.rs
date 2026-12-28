//! Base du module : les agendas suivis, et ce qui y a lieu.

use crate::bindings::albertos::module::database::{self, Answer, Error, Statement, Value};
use crate::ical::Event;
use crate::traductions::tr;

/// Rendez-vous écrits dans une même transaction.
const LOT: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agenda {
    pub id: i64,
    pub url: String,
    pub name: String,
    /// Dernière lecture réussie, en secondes depuis 1970 ; 0 si elle est à refaire.
    pub read: i64,
}

/// Crée les tables. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    run(
        "CREATE TABLE IF NOT EXISTS agendas (id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT NOT NULL UNIQUE, name TEXT NOT NULL, read INTEGER NOT NULL)",
        &[],
    )?;
    run(
        "CREATE TABLE IF NOT EXISTS events (agenda INTEGER NOT NULL, key TEXT NOT NULL, title TEXT NOT NULL, place TEXT NOT NULL, start INTEGER NOT NULL, finish INTEGER NOT NULL, whole INTEGER NOT NULL, PRIMARY KEY (agenda, key))",
        &[],
    )?;
    run(
        "CREATE INDEX IF NOT EXISTS events_start ON events (start)",
        &[],
    )?;
    // Une heure sans fuseau dépend de celui de l'appareil, qui a pu changer.
    run("UPDATE agendas SET read = 0", &[]).map(drop)
}

fn said(error: Error) -> String {
    match error {
        Error::Full => tr("la place accordée au module est pleine").to_owned(),
        Error::TooMuch(reason) | Error::Forbidden(reason) | Error::Sql(reason) => {
            tr("la base du module refuse : {reason}").replace("{reason}", &reason)
        }
    }
}

fn run(sql: &str, params: &[Value]) -> Result<Answer, String> {
    database::execute(sql, params).map_err(said)
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

pub fn agendas() -> Result<Vec<Agenda>, String> {
    let sql = "SELECT id, url, name, read FROM agendas ORDER BY name COLLATE NOCASE";
    let rows = run(sql, &[])?.rows.into_iter();
    let rows = rows.filter_map(|row| match row.as_slice() {
        [
            Value::Integer(id),
            Value::Text(url),
            Value::Text(name),
            Value::Integer(read),
        ] => Some(Agenda {
            id: *id,
            url: url.clone(),
            name: name.clone(),
            read: *read,
        }),
        _ => None,
    });
    Ok(rows.collect())
}

/// Ajoute ou change un agenda, et rend son numéro.
pub fn save(id: Option<i64>, url: &str, name: &str) -> Result<i64, String> {
    if let Some(id) = id {
        let params = [text(url), text(name), Value::Integer(id)];
        run(
            "UPDATE agendas SET url = ?, name = ?, read = 0 WHERE id = ?",
            &params,
        )?;
        return Ok(id);
    }
    let sql = "INSERT INTO agendas (url, name, read) VALUES (?, ?, 0) RETURNING id";
    let answer = run(sql, &[text(url), text(name)])?;
    match answer.rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(id)) => Ok(*id),
        _ => Err(tr("action inconnue").to_owned()),
    }
}

pub fn remove(id: i64) -> Result<(), String> {
    let gone = |sql: &str| Statement {
        sql: sql.to_owned(),
        params: vec![Value::Integer(id)],
    };
    let statements = [
        gone("DELETE FROM events WHERE agenda = ?"),
        gone("DELETE FROM agendas WHERE id = ?"),
    ];
    database::batch(&statements).map_err(said)
}

/// Remplace ce qui a lieu dans un agenda.
pub fn fill(id: i64, events: &[Event], now: i64) -> Result<(), String> {
    run("DELETE FROM events WHERE agenda = ?", &[Value::Integer(id)])?;
    for lot in events.chunks(LOT) {
        let statements: Vec<Statement> = lot
            .iter()
            .map(|event| Statement {
                sql: "INSERT OR REPLACE INTO events VALUES (?, ?, ?, ?, ?, ?, ?)".to_owned(),
                params: vec![
                    Value::Integer(id),
                    text(&event.key),
                    text(&event.title),
                    text(&event.place),
                    Value::Integer(event.start),
                    Value::Integer(event.end),
                    Value::Integer(event.whole.into()),
                ],
            })
            .collect();
        database::batch(&statements).map_err(said)?;
    }
    let params = [Value::Integer(now), Value::Integer(id)];
    run("UPDATE agendas SET read = ? WHERE id = ?", &params).map(drop)
}

/// Ce qui a lieu entre `from` et `to`, avec le nom de son agenda, le plus tôt d'abord.
pub fn events(from: i64, to: i64) -> Result<Vec<(Event, String)>, String> {
    let sql = "SELECT e.key, e.title, e.place, e.start, e.finish, e.whole, a.name FROM events e JOIN agendas a ON a.id = e.agenda WHERE e.start < ? AND max(e.finish, e.start + 1) > ? ORDER BY e.start, e.finish, e.title LIMIT 5000";
    let rows = run(sql, &[Value::Integer(to), Value::Integer(from)])?;
    let rows = rows.rows.into_iter();
    let rows = rows.filter_map(|row| match row.as_slice() {
        [
            Value::Text(key),
            Value::Text(title),
            Value::Text(place),
            Value::Integer(start),
            Value::Integer(end),
            Value::Integer(whole),
            Value::Text(agenda),
        ] => {
            let event = Event {
                key: key.clone(),
                title: title.clone(),
                place: place.clone(),
                start: *start,
                end: *end,
                whole: *whole == 1,
            };
            Some((event, agenda.clone()))
        }
        _ => None,
    });
    Ok(rows.collect())
}
