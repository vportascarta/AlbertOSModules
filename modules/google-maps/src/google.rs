//! Les trois services de Google Maps : lieux, trajets et cartes.

use std::fmt::Write;

use jiff::Timestamp;
use serde_json::{Value, json};

use crate::bindings::albertos::module::{credentials, http, log};
use crate::traductions::tr;

/// Faux serveur, `hôte:port`, choisi à la compilation : voir `essais/faux_google.py`.
const TRIAL: Option<&str> = option_env!("GOOGLE_MAPS_ESSAI");
pub const PLACES: &str = "places.googleapis.com";
pub const ROUTES: &str = "routes.googleapis.com";
pub const MAPS: &str = "maps.googleapis.com";

/// Rayon où chercher d'abord un lieu, en mètres ; le plus grand que Google permet.
const NEARBY: f64 = 50_000.0;
/// Longueur d'adresse acceptée par Google pour une carte.
const MAX_URL: usize = 16_000;
/// Champs demandés pour situer un lieu ; ceux de [`DETAILS`] coûtent plus cher.
const POSITION: &str =
    "places.id,places.displayName,places.formattedAddress,places.location,places.timeZone";
const DETAILS: &str = "places.id,places.displayName,places.formattedAddress,places.location,\
     places.timeZone,places.businessStatus,places.rating,places.userRatingCount,\
     places.nationalPhoneNumber,places.websiteUri,places.currentOpeningHours";

/// Accès à Google : l'identifiant de la clé, que ce module ne voit pas, et la langue des
/// réponses.
#[derive(Clone, Default)]
pub struct Google {
    pub key: String,
    pub language: &'static str,
}

/// Lieu situé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    pub zone: String,
}

/// Trajet en voiture ; les durées sont en secondes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub seconds: i64,
    /// Durée sans trafic.
    pub usual: i64,
    pub meters: i64,
    /// Route principale, comme « A-20 O ».
    pub road: String,
    /// Tracé, dans le codage de Google.
    pub line: String,
}

impl Drive {
    /// Temps perdu dans le trafic.
    pub fn delay(&self) -> i64 {
        (self.seconds - self.usual).max(0)
    }

    /// Vrai si le trafic mérite d'être signalé.
    pub fn is_heavy(&self) -> bool {
        self.delay() >= 600 || (self.delay() >= 300 && self.delay() * 4 >= self.usual)
    }
}

impl Google {
    /// Cherche un lieu, d'abord autour de `near` et selon les usages de `country` ; rend les
    /// réponses brutes, la meilleure en tête. `details` ajoute heures, téléphone, site et note.
    pub fn search(
        &self,
        query: &str,
        near: Option<&Place>,
        country: &str,
        details: bool,
    ) -> Result<Vec<Value>, String> {
        let mut body = json!({
            "textQuery": query,
            "languageCode": self.language,
            "pageSize": if details { 3 } else { 1 },
        });
        if let Some(near) = near {
            body["locationBias"] = json!({ "circle": {
                "center": { "latitude": near.latitude, "longitude": near.longitude },
                "radius": NEARBY,
            } });
        }
        if country.len() == 2 {
            body["regionCode"] = country.into();
        }
        let mask = if details { DETAILS } else { POSITION };
        let mut answer = self.post(PLACES, "/v1/places:searchText", mask, &body)?;
        match answer["places"].take() {
            Value::Array(places) => Ok(places),
            _ => Ok(Vec::new()),
        }
    }

    /// Situe un lieu ; rien si Google ne le connaît pas.
    pub fn locate(
        &self,
        query: &str,
        near: Option<&Place>,
        country: &str,
    ) -> Result<Option<Place>, String> {
        let places = self.search(query, near, country, false)?;
        Ok(places.first().and_then(place))
    }

    /// Trajet entre deux lieux, par leur identifiant ; rien si aucune route n'y mène. Sans
    /// `departure`, part maintenant.
    pub fn drive(
        &self,
        origin: &str,
        destination: &str,
        departure: Option<Timestamp>,
    ) -> Result<Option<Drive>, String> {
        let mut body = json!({
            "origin": { "placeId": origin },
            "destination": { "placeId": destination },
            "travelMode": "DRIVE",
            "routingPreference": "TRAFFIC_AWARE",
            "languageCode": self.language,
        });
        if let Some(departure) = departure {
            // Google refuse les fractions de plus de neuf chiffres, et n'en a pas besoin.
            body["departureTime"] = departure.strftime("%Y-%m-%dT%H:%M:%SZ").to_string().into();
        }
        let mask = "routes.duration,routes.staticDuration,routes.distanceMeters,\
             routes.description,routes.polyline.encodedPolyline";
        let answer = self.post(ROUTES, "/directions/v2:computeRoutes", mask, &body)?;
        Ok(drive(&answer))
    }

    /// Carte du tracé `line`, ou d'un seul point, en base64. Une carte manquante n'empêche
    /// jamais de répondre : l'échec va au journal.
    pub fn map(&self, line: &str, ends: &[(f64, f64)]) -> Option<String> {
        let mut path = format!(
            "/maps/api/staticmap?size=480x270&scale=2&format=jpg&language={}",
            self.language
        );
        for (rank, (latitude, longitude)) in ends.iter().enumerate() {
            let color = if rank + 1 == ends.len() {
                "red"
            } else {
                "blue"
            };
            write!(
                path,
                "&markers=color:{color}%7C{latitude:.6},{longitude:.6}"
            )
            .ok()?;
        }
        if ends.len() == 1 {
            path.push_str("&zoom=15");
        }
        let line = format!("&path=weight:5%7Ccolor:0x1a73e8%7Cenc:{}", encode(line));
        // La clé prend la place de sa marque à l'envoi ; celles de Google ont 39 signes.
        let key = self.mark(credentials::Form::Url).ok()?;
        if ends.len() > 1 && path.len() + line.len() + key.len().max(60) < MAX_URL {
            path.push_str(&line);
        }
        write!(path, "&key={key}").ok()?;
        match http::fetch("GET", &address(MAPS, &path), &[], None) {
            Ok(answer) if answer.status == 200 && is_picture(&answer.body) => {
                Some(base64(&answer.body))
            }
            Ok(answer) => {
                let detail = String::from_utf8_lossy(&answer.body);
                let detail: String = detail.chars().take(300).collect();
                log::write(&format!("staticmap: HTTP {} {detail}", answer.status));
                None
            }
            Err(error) => {
                log::write(&format!("staticmap: {error}"));
                None
            }
        }
    }

    /// Marque qu'AlbertOS remplace par la clé à l'envoi.
    fn mark(&self, form: credentials::Form) -> Result<String, String> {
        credentials::marker(&self.key, credentials::Part::Secret, form).map_err(|error| {
            log::write(&format!("{error:?}"));
            tr("indique la clé Google Maps").to_owned()
        })
    }

    fn post(&self, host: &str, path: &str, mask: &str, body: &Value) -> Result<Value, String> {
        let headers = [
            ("Content-Type".to_owned(), "application/json".to_owned()),
            (
                "X-Goog-Api-Key".to_owned(),
                self.mark(credentials::Form::Plain)?,
            ),
            ("X-Goog-FieldMask".to_owned(), mask.to_owned()),
        ];
        let body = body.to_string().into_bytes();
        let answer =
            http::fetch("POST", &address(host, path), &headers, Some(&body)).map_err(|error| {
                log::write(&format!("{host}: {error}"));
                tr("Google Maps ne répond pas").to_owned()
            })?;
        let content = serde_json::from_slice(&answer.body).unwrap_or(Value::Null);
        if (200..300).contains(&answer.status) && content.is_object() {
            return Ok(content);
        }
        let detail = content["error"]["message"].as_str().unwrap_or_default();
        log::write(&format!("{host}: HTTP {} {detail}", answer.status));
        Err(refusal(answer.status, detail))
    }
}

/// Phrase pour la personne ; le détail de Google, en anglais, reste au journal.
fn refusal(status: u16, detail: &str) -> String {
    match status {
        429 => tr("la limite d'appels à Google Maps est atteinte").to_owned(),
        401 | 403 => {
            tr("Google Maps refuse la clé : vérifie-la, et les services qu'elle permet").to_owned()
        }
        400 if detail.contains("API key") => {
            tr("Google Maps refuse la clé : vérifie-la, et les services qu'elle permet").to_owned()
        }
        _ => tr("Google Maps répond par l'erreur {code}").replace("{code}", &status.to_string()),
    }
}

fn address(host: &str, path: &str) -> String {
    match TRIAL {
        Some(server) => format!("http://{server}{path}"),
        None => format!("https://{host}{path}"),
    }
}

/// Lit un lieu ; rien s'il n'est pas situé.
pub fn place(found: &Value) -> Option<Place> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Some(Place {
        id: found["id"].as_str()?.to_owned(),
        name: text(&found["displayName"]["text"]),
        address: text(&found["formattedAddress"]),
        latitude: found["location"]["latitude"].as_f64()?,
        longitude: found["location"]["longitude"].as_f64()?,
        zone: text(&found["timeZone"]["id"]),
    })
}

fn drive(answer: &Value) -> Option<Drive> {
    let route = &answer["routes"][0];
    let seconds = duration(&route["duration"])?;
    Some(Drive {
        seconds,
        usual: duration(&route["staticDuration"]).unwrap_or(seconds),
        // Absente si les deux lieux se touchent.
        meters: route["distanceMeters"].as_i64().unwrap_or(0),
        road: route["description"].as_str().unwrap_or_default().to_owned(),
        line: route["polyline"]["encodedPolyline"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    })
}

/// Lit une durée comme « 165s » ou « 3.5s ».
fn duration(value: &Value) -> Option<i64> {
    let whole = value.as_str()?.strip_suffix('s')?.split('.').next()?;
    whole.parse().ok()
}

/// Premier et dernier points d'un tracé codé par Google.
pub fn ends(line: &str) -> Vec<(f64, f64)> {
    let mut bytes = line.bytes();
    let mut step = || -> Option<i64> {
        let (mut value, mut shift) = (0_i64, 0_u32);
        loop {
            let chunk = i64::from(bytes.next()?.checked_sub(63)?);
            value |= (chunk & 0x1f).checked_shl(shift)?;
            if chunk < 0x20 {
                break;
            }
            shift += 5;
        }
        Some(if value & 1 == 1 {
            !(value >> 1)
        } else {
            value >> 1
        })
    };
    let (mut latitude, mut longitude) = (0_i64, 0_i64);
    let mut found: Vec<(f64, f64)> = Vec::new();
    while let (Some(north), Some(east)) = (step(), step()) {
        latitude = latitude.saturating_add(north);
        longitude = longitude.saturating_add(east);
        found.truncate(1);
        #[expect(clippy::cast_precision_loss, reason = "des degrés, en cent-millièmes")]
        found.push((latitude as f64 / 1e5, longitude as f64 / 1e5));
    }
    found
}

/// Encode un texte pour une adresse.
fn encode(text: &str) -> String {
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

/// Vrai pour un JPEG ou un PNG : Google rend parfois une erreur en texte.
fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8]) || bytes.starts_with(b"\x89PNG")
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |rank: usize| usize::from(chunk.get(rank).copied().unwrap_or(0));
        let all = byte(0) << 16 | byte(1) << 8 | byte(2);
        for rank in 0..4 {
            if rank <= chunk.len() {
                text.push(char::from(LETTERS[all >> (18 - 6 * rank) & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_un_trajet() {
        let answer = json!({ "routes": [{
            "distanceMeters": 12_400, "duration": "2040s", "staticDuration": "1440.5s",
            "description": "A-20 O", "polyline": { "encodedPolyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@" },
        }] });
        let read = drive(&answer).unwrap();
        assert_eq!((read.seconds, read.usual, read.delay()), (2040, 1440, 600));
        assert!(read.is_heavy());
        // Exemple de la documentation du codage.
        assert_eq!(ends(&read.line), [(38.5, -120.2), (43.252, -126.453)]);
        assert_eq!(drive(&json!({})), None);
        assert_eq!(drive(&json!({ "routes": [] })), None);
    }

    #[test]
    fn supporte_un_trace_abime() {
        assert_eq!(ends(""), []);
        assert_eq!(ends("é\u{1}"), []);
        assert_eq!(ends(&"~".repeat(200)), []);
    }

    #[test]
    fn signale_le_trafic_qui_compte() {
        let heavy = |seconds, usual| {
            Drive {
                seconds,
                usual,
                ..Drive::default()
            }
            .is_heavy()
        };
        assert!(!heavy(1_300, 1_200));
        assert!(heavy(1_500, 1_200));
        assert!(!heavy(7_500, 7_200));
        assert!(heavy(7_800, 7_200));
        assert!(!heavy(1_000, 1_200));
    }

    #[test]
    fn lit_un_lieu() {
        let found = json!({ "id": "ChIJ1", "displayName": { "text": "Pharmacie" },
            "location": { "latitude": 45.5, "longitude": -73.6 }, "timeZone": { "id": "America/Toronto" } });
        let read = place(&found).unwrap();
        assert_eq!(
            (read.name.as_str(), read.zone.as_str()),
            ("Pharmacie", "America/Toronto")
        );
        assert_eq!(place(&json!({ "id": "x" })), None);
    }

    #[test]
    fn code_en_base64() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
    }

    #[test]
    fn explique_un_refus() {
        assert!(
            refusal(
                400,
                "API key not valid. Please pass a valid API key. SECRET"
            )
            .contains("clé")
        );
        assert!(!refusal(403, "SECRET").contains("SECRET"));
        assert!(refusal(429, "").contains("limite"));
        assert!(refusal(500, "").contains("500"));
    }
}
