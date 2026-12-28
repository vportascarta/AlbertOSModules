//! Base du module : les flux suivis et leurs épisodes.

use crate::bindings::albertos::module::database::{self, Answer, Error, Statement, Value};
use crate::feed::{Episode, Feed};
use crate::traductions::tr;

/// Épisodes montrés d'un coup.
pub const PAGE: usize = 50;
/// Épisodes écrits dans une même transaction.
const LOT: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Show {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub cover: String,
    /// Dernière lecture du flux, en secondes depuis 1970.
    pub read: i64,
}

/// Crée les tables. La personne peut tout effacer : le module repart alors de rien.
pub fn open() -> Result<(), String> {
    run(
        "CREATE TABLE IF NOT EXISTS shows (id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT NOT NULL UNIQUE, title TEXT NOT NULL, cover TEXT NOT NULL, read INTEGER NOT NULL)",
        &[],
    )?;
    run(
        "CREATE TABLE IF NOT EXISTS episodes (key TEXT PRIMARY KEY, show INTEGER NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, time INTEGER NOT NULL, length INTEGER NOT NULL, cover TEXT NOT NULL, chapters TEXT NOT NULL)",
        &[],
    )?;
    run(
        "CREATE INDEX IF NOT EXISTS episodes_show ON episodes (show, time)",
        &[],
    )
    .map(drop)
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

pub fn shows() -> Result<Vec<Show>, String> {
    let sql = "SELECT id, url, title, cover, read FROM shows ORDER BY title COLLATE NOCASE";
    let rows = run(sql, &[])?.rows.into_iter();
    let rows = rows.filter_map(|row| match row.as_slice() {
        [
            Value::Integer(id),
            Value::Text(url),
            Value::Text(title),
            Value::Text(cover),
            Value::Integer(read),
        ] => Some(Show {
            id: *id,
            url: url.clone(),
            title: title.clone(),
            cover: cover.clone(),
            read: *read,
        }),
        _ => None,
    });
    Ok(rows.collect())
}

/// Ajoute un balado, ou change celui de numéro `id` ; rend son numéro.
pub fn save(id: Option<i64>, url: &str, title: &str) -> Result<i64, String> {
    let Some(id) = id else {
        let sql = "INSERT INTO shows (url, title, cover, read) VALUES (?, ?, '', 0)";
        return Ok(run(sql, &[text(url), text(title)])?.inserted);
    };
    // Une autre adresse est un autre flux : ses épisodes ne restent pas.
    run(
        "DELETE FROM episodes WHERE show = (SELECT id FROM shows WHERE id = ? AND url <> ?)",
        &[Value::Integer(id), text(url)],
    )?;
    let sql = "UPDATE shows SET url = ?, title = ?, read = 0 WHERE id = ?";
    run(sql, &[text(url), text(title), Value::Integer(id)])?;
    Ok(id)
}

pub fn remove(id: i64) -> Result<(), String> {
    run("DELETE FROM episodes WHERE show = ?", &[Value::Integer(id)])?;
    run("DELETE FROM shows WHERE id = ?", &[Value::Integer(id)]).map(drop)
}

/// Remplace les épisodes d'un balado par ceux de `feed`, lu à `now`.
pub fn fill(show: i64, feed: &Feed, now: i64) -> Result<(), String> {
    let mut steps = vec![Statement {
        sql: "DELETE FROM episodes WHERE show = ?".to_owned(),
        params: vec![Value::Integer(show)],
    }];
    steps.extend(feed.episodes.iter().map(|episode| Statement {
        sql: "INSERT OR REPLACE INTO episodes VALUES (?, ?, ?, ?, ?, ?, ?, ?)".to_owned(),
        params: vec![
            text(&episode.key),
            Value::Integer(show),
            text(&episode.title),
            text(&episode.url),
            Value::Integer(episode.time),
            Value::Integer(episode.length),
            text(&episode.cover),
            text(&episode.chapters),
        ],
    }));
    steps.push(Statement {
        sql: "UPDATE shows SET cover = ?, read = ? WHERE id = ?".to_owned(),
        params: vec![text(&feed.cover), Value::Integer(now), Value::Integer(show)],
    });
    for lot in steps.chunks(LOT) {
        database::batch(lot).map_err(said)?;
    }
    Ok(())
}

/// Note une lecture ratée, pour ne pas la refaire à chaque toucher.
pub fn missed(show: i64, now: i64) -> Result<(), String> {
    let sql = "UPDATE shows SET read = ? WHERE id = ?";
    run(sql, &[Value::Integer(now), Value::Integer(show)]).map(drop)
}

/// Un épisode, avec le titre et l'image de son balado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub episode: Episode,
    pub show: String,
}

fn find(filter: &str, params: &[Value]) -> Result<Vec<Found>, String> {
    let sql = format!(
        "SELECT e.key, e.title, e.url, e.time, e.length, CASE e.cover WHEN '' THEN s.cover ELSE e.cover END, e.chapters, s.title
         FROM episodes e JOIN shows s ON s.id = e.show WHERE {filter}"
    );
    let rows = run(&sql, params)?.rows.into_iter();
    let rows = rows.filter_map(|row| match row.as_slice() {
        [
            Value::Text(key),
            Value::Text(title),
            Value::Text(url),
            Value::Integer(time),
            Value::Integer(length),
            Value::Text(cover),
            Value::Text(chapters),
            Value::Text(show),
        ] => Some(Found {
            episode: Episode {
                key: key.clone(),
                title: title.clone(),
                url: url.clone(),
                time: *time,
                length: *length,
                cover: cover.clone(),
                chapters: chapters.clone(),
            },
            show: show.clone(),
        }),
        _ => None,
    });
    Ok(rows.collect())
}

fn range(page: usize) -> [Value; 2] {
    // Un de plus que la page : il dit s'il y a une suite.
    [PAGE + 1, page * PAGE].map(|number| Value::Integer(i64::try_from(number).unwrap_or(0)))
}

pub fn episodes(show: i64, page: usize) -> Result<Vec<Found>, String> {
    let [limit, offset] = range(page);
    find(
        "e.show = ? ORDER BY e.time DESC LIMIT ? OFFSET ?",
        &[Value::Integer(show), limit, offset],
    )
}

pub fn latest(page: usize) -> Result<Vec<Found>, String> {
    let [limit, offset] = range(page);
    find("1 ORDER BY e.time DESC LIMIT ? OFFSET ?", &[limit, offset])
}

/// Épisodes dont le titre, ou celui du balado, contient `words`.
pub fn search(words: &str, page: usize) -> Result<Vec<Found>, String> {
    let [limit, offset] = range(page);
    let words = text(words);
    find(
        "instr(lower(e.title), lower(?)) OR instr(lower(s.title), lower(?)) ORDER BY e.time DESC LIMIT ? OFFSET ?",
        &[words.clone(), words, limit, offset],
    )
}

pub fn episode(key: &str) -> Result<Option<Found>, String> {
    Ok(find("e.key = ?", &[text(key)])?.into_iter().next())
}
