//! Demandes à Radio Browser, annuaire libre de stations tenu par ses utilisateurs.

use std::cell::Cell;
use std::fmt::Write;

use serde_json::Value;

use crate::bindings::albertos::module::{http, log};
use crate::parse;
use crate::traductions::tr;

/// Serveurs du service. Tous donnent la même chose ; le dernier mène à celui qui est en marche.
pub const SERVERS: [&str; 3] = [
    "de1.api.radio-browser.info",
    "fi1.api.radio-browser.info",
    "all.api.radio-browser.info",
];
/// Le service demande aux programmes de se nommer.
const NAME: &str = concat!("AlbertOS-radio/", env!("CARGO_PKG_VERSION"));

thread_local! {
    /// Rang du serveur qui a répondu en dernier.
    static LAST: Cell<usize> = const { Cell::new(0) };
}

/// Lit `path` ; un serveur en panne laisse la place au suivant.
pub fn get(path: &str) -> Result<Value, String> {
    let headers = [("User-Agent".to_owned(), NAME.to_owned())];
    let first = LAST.get();
    for step in 0..SERVERS.len() {
        let place = (first + step) % SERVERS.len();
        let url = format!("https://{}/json/{path}", SERVERS[place]);
        match http::request("GET", &url, &headers, None).and_then(|body| parse(&body)) {
            Ok(answer) => {
                LAST.set(place);
                return Ok(answer);
            }
            Err(error) => log::write(&format!("{} : {error}", SERVERS[place])),
        }
    }
    Err(tr("Radio Browser ne répond pas").to_owned())
}

/// Stations à demander.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wish<'a> {
    pub country: &'a str,
    pub name: &'a str,
    pub tag: &'a str,
    pub language: &'a str,
    pub limit: usize,
    pub offset: usize,
}

impl Wish<'_> {
    /// Chemin de la demande : les plus écoutées d'abord, sans celles en panne.
    pub fn path(&self) -> String {
        let mut path = format!(
            "stations/search?hidebroken=true&order=clickcount&reverse=true&limit={}&offset={}",
            self.limit, self.offset
        );
        let filters = [
            ("countrycode", self.country),
            ("name", self.name),
            ("tag", self.tag),
            ("language", self.language),
        ];
        for (key, value) in filters {
            if !value.is_empty() {
                write!(path, "&{key}={}", encode(value)).expect("écrire dans une chaîne");
            }
        }
        // « rock » ne doit pas ramener « rockabilly ».
        if !self.tag.is_empty() {
            path.push_str("&tagExact=true");
        }
        path
    }
}

/// Encode un texte pour une adresse.
pub fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}").expect("écrire dans une chaîne n'échoue pas");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demande_les_plus_ecoutees() {
        let wish = Wish {
            country: "CA",
            tag: "hip hop",
            limit: 50,
            offset: 100,
            ..Wish::default()
        };
        assert_eq!(
            wish.path(),
            "stations/search?hidebroken=true&order=clickcount&reverse=true&limit=50&offset=100\
             &countrycode=CA&tag=hip%20hop&tagExact=true"
        );
    }
}
