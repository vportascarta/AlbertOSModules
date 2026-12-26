//! Base du module : trajets, adresse de la maison et journées réglées.

use jiff::civil::Date;

use crate::bindings::albertos::module::database::{self, Answer, Error, Statement, Value};
use crate::google::Place;
use crate::plan::{Days, Route, Stop};
use crate::traductions::tr;

/// Jours où garder ce qui est réglé ; ensuite, la date est passée partout.
const KEPT: i64 = 3;

/// Crée les tables. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    for sql in [
        "CREATE TABLE IF NOT EXISTS routes (id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL, origin TEXT, origin_id TEXT, destination TEXT NOT NULL,
            destination_id TEXT NOT NULL, days INTEGER NOT NULL, arrive INTEGER NOT NULL)",
        "CREATE TABLE IF NOT EXISTS done (route INTEGER NOT NULL, date TEXT NOT NULL,
            PRIMARY KEY (route, date))",
        "CREATE TABLE IF NOT EXISTS home (address TEXT PRIMARY KEY, place TEXT NOT NULL,
            latitude REAL NOT NULL, longitude REAL NOT NULL, zone TEXT NOT NULL,
            found INTEGER NOT NULL)",
        "CREATE TABLE IF NOT EXISTS calls (day TEXT PRIMARY KEY, count INTEGER NOT NULL)",
    ] {
        run(sql, &[])?;
    }
    Ok(())
}

fn run(sql: &str, params: &[Value]) -> Result<Answer, String> {
    database::execute(sql, params).map_err(|error| explain(&error))
}

fn explain(error: &Error) -> String {
    match error {
        Error::Full => tr("la place accordée au module est pleine").to_owned(),
        Error::TooMuch(reason) | Error::Forbidden(reason) | Error::Sql(reason) => {
            tr("la base du module refuse : {reason}").replace("{reason}", reason)
        }
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Text(text) => Some(text.clone()),
        _ => None,
    }
}

fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Integer(number) => Some(*number),
        _ => None,
    }
}

fn real(value: &Value) -> Option<f64> {
    match value {
        Value::Real(number) => Some(*number),
        _ => None,
    }
}

/// Tous les trajets, dans l'ordre de leur ajout.
pub fn routes() -> Result<Vec<Route>, String> {
    let answer = run(
        "SELECT id, name, origin, origin_id, destination, destination_id, days, arrive
         FROM routes ORDER BY id",
        &[],
    )?;
    Ok(answer.rows.iter().filter_map(|row| route(row)).collect())
}

fn route(row: &[Value]) -> Option<Route> {
    let [
        id,
        name,
        origin,
        origin_id,
        destination,
        destination_id,
        days,
        arrive,
    ] = row
    else {
        return None;
    };
    let stop = |name: &Value, id: &Value| {
        Some(Stop {
            text: text(name)?,
            id: text(id)?,
        })
    };
    Some(Route {
        id: integer(id)?,
        name: text(name)?,
        origin: stop(origin, origin_id),
        destination: stop(destination, destination_id)?,
        days: Days(u8::try_from(integer(days)?).ok()?),
        arrive: i16::try_from(integer(arrive)?).ok()?,
    })
}

/// Ajoute un trajet, ou change celui qui porte déjà son numéro.
pub fn save(route: &Route) -> Result<(), String> {
    let origin = |part: fn(&Stop) -> &String| {
        let part = route.origin.as_ref().map(part);
        part.map_or(Value::Null, |part| Value::Text(part.clone()))
    };
    run(
        "INSERT OR REPLACE INTO routes VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            if route.id == 0 {
                Value::Null
            } else {
                Value::Integer(route.id)
            },
            Value::Text(route.name.clone()),
            origin(|stop| &stop.text),
            origin(|stop| &stop.id),
            Value::Text(route.destination.text.clone()),
            Value::Text(route.destination.id.clone()),
            Value::Integer(route.days.0.into()),
            Value::Integer(route.arrive.into()),
        ],
    )
    .map(drop)
}

/// Retire un trajet et ses journées.
pub fn remove(route: i64) -> Result<(), String> {
    let statement = |sql: &str| Statement {
        sql: sql.to_owned(),
        params: vec![Value::Integer(route)],
    };
    database::batch(&[
        statement("DELETE FROM routes WHERE id = ?"),
        statement("DELETE FROM done WHERE route = ?"),
    ])
    .map_err(|error| explain(&error))
}

/// Trajets réglés pour un jour : parti, ou pas ce jour-là.
pub fn done() -> Result<Vec<(i64, Date)>, String> {
    let answer = run("SELECT route, date FROM done", &[])?;
    let read = |row: &Vec<Value>| {
        let date = text(row.get(1)?)?.parse().ok()?;
        Some((integer(row.first()?)?, date))
    };
    Ok(answer.rows.iter().filter_map(read).collect())
}

/// Règle un trajet pour un jour, et oublie les jours anciens.
pub fn finish(route: i64, date: Date) -> Result<(), String> {
    let old = date.saturating_sub(jiff::Span::new().days(KEPT));
    run(
        "DELETE FROM done WHERE date < ?",
        &[Value::Text(old.to_string())],
    )?;
    run(
        "INSERT OR IGNORE INTO done VALUES (?, ?)",
        &[Value::Integer(route), Value::Text(date.to_string())],
    )
    .map(drop)
}

/// Appels de trajet faits le jour `day`.
pub fn calls(day: Date) -> Result<i64, String> {
    let answer = run(
        "SELECT count FROM calls WHERE day = ?",
        &[Value::Text(day.to_string())],
    )?;
    let count = answer.rows.first().and_then(|row| integer(row.first()?));
    Ok(count.unwrap_or(0))
}

/// Compte un appel de plus, et oublie les autres jours.
pub fn count_call(day: Date) -> Result<(), String> {
    let day = Value::Text(day.to_string());
    run(
        "DELETE FROM calls WHERE day <> ?",
        std::slice::from_ref(&day),
    )?;
    run(
        "INSERT INTO calls VALUES (?, 1) ON CONFLICT (day) DO UPDATE SET count = count + 1",
        &[day],
    )
    .map(drop)
}

/// Lieu de l'adresse `address`, s'il a été trouvé après `since`.
pub fn home(address: &str, since: i64) -> Result<Option<Place>, String> {
    let answer = run(
        "SELECT place, latitude, longitude, zone FROM home WHERE address = ? AND found > ?",
        &[Value::Text(address.to_owned()), Value::Integer(since)],
    )?;
    Ok(answer.rows.first().and_then(|row| {
        Some(Place {
            id: text(row.first()?)?,
            latitude: real(row.get(1)?)?,
            longitude: real(row.get(2)?)?,
            zone: text(row.get(3)?)?,
            ..Place::default()
        })
    }))
}

/// Retient le lieu de la maison, à la place de l'ancien.
pub fn keep_home(address: &str, place: &Place, now: i64) -> Result<(), String> {
    run("DELETE FROM home", &[])?;
    run(
        "INSERT INTO home VALUES (?, ?, ?, ?, ?, ?)",
        &[
            Value::Text(address.to_owned()),
            Value::Text(place.id.clone()),
            Value::Real(place.latitude),
            Value::Real(place.longitude),
            Value::Text(place.zone.clone()),
            Value::Integer(now),
        ],
    )
    .map(drop)
}
