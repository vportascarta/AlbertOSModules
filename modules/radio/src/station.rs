//! Une station, telle que la page Média la montre.

use serde_json::{Value, json};

/// Signes gardés d'un nom : certaines stations y mettent toute leur publicité.
const LONGEST: usize = 80;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub about: String,
    pub cover: String,
    pub url: String,
}

impl Station {
    /// Lit une station du service ; sans nom ou sans adresse, elle ne sert à rien.
    pub fn read(found: &Value) -> Option<Self> {
        let text = |key: &str| clean(found[key].as_str().unwrap_or_default());
        let place = Some(text("state")).filter(|state| !state.is_empty());
        let place = place.unwrap_or_else(|| text("countrycode"));
        let tags = found["tags"].as_str().unwrap_or_default().split(',');
        let tags = tags.map(clean).filter(|tag| !tag.is_empty()).take(2);
        let tags = tags.collect::<Vec<_>>().join(", ");
        let about = [place, tags].into_iter().filter(|part| !part.is_empty());
        let url = Some(text("url_resolved")).filter(|url| !url.is_empty());
        let station = Self {
            id: text("stationuuid"),
            name: text("name"),
            about: about.collect::<Vec<_>>().join(" · "),
            cover: cover(&text("favicon")),
            url: url.unwrap_or_else(|| text("url")),
        };
        (!station.id.is_empty() && !station.name.is_empty() && !station.url.is_empty())
            .then_some(station)
    }

    pub fn entry(&self) -> Value {
        json!({ "id": self.id, "title": self.name, "subtitle": self.about, "cover": self.cover })
    }

    /// Ce qu'il faut jouer. Le titre en cours, quand la station l'envoie, vient du flux.
    pub fn play(&self) -> Value {
        json!({
            "url": self.url, "live": true, "genre": "radio",
            "title": self.name, "subtitle": self.about, "cover": self.cover,
        })
    }
}

/// Une seule ligne, sans espaces en trop.
fn clean(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(LONGEST).collect()
}

/// Logo, s'il est assez grand pour servir de couverture : une icône d'onglet ne l'est pas.
fn cover(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let small = path.to_ascii_lowercase();
    let known = ["png", "jpg", "jpeg", "webp"]
        .iter()
        .any(|end| small.ends_with(&format!(".{end}")));
    let web = url.starts_with("https://") || url.starts_with("http://");
    if known && web && !small.contains("favicon") {
        url.to_owned()
    } else {
        String::new()
    }
}

/// Réunit des listes, dans l'ordre et sans répéter une station.
pub fn merge(lists: impl IntoIterator<Item = Value>) -> Vec<Station> {
    let mut all: Vec<Station> = Vec::new();
    for list in lists {
        let found = list.as_array().map_or(&[][..], Vec::as_slice);
        for station in found.iter().filter_map(Station::read) {
            let same = |known: &Station| {
                known.id == station.id || (known.name == station.name && known.url == station.url)
            };
            if !all.iter().any(same) {
                all.push(station);
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Réponse du service, raccourcie.
    const FOUND: &str = r#"[
        {"stationuuid":"b7aefb22-0ab1-403d-950e-237773113269",
         "name":"Radio Canada Ici Musique  - Québec City, QC",
         "url":"https://rcavliveaudio.akamaized.net/hls/live/2006650/M-7QQUE0_QUE/master.m3u8",
         "url_resolved":"https://rcavliveaudio.akamaized.net/hls/live/2006650/M-7QQUE0_QUE/master.m3u8",
         "favicon":"https://ici.radio-canada.ca/favicon.ico","tags":"blues,classical,jazz,world music",
         "countrycode":"CA","state":"Quebec","codec":"AAC","bitrate":48,"hls":1,"lastcheckok":1},
        {"stationuuid":"x","name":"\tSans état\n","url":"http://exemple.ca/a","url_resolved":"",
         "favicon":"https://exemple.ca/logo.PNG?v=2","tags":"","countrycode":"FR","state":""},
        {"stationuuid":"y","name":"Sans adresse","url":"","url_resolved":""}
    ]"#;

    #[test]
    fn lit_les_stations_du_service() {
        let found: Value = serde_json::from_str(FOUND).unwrap();
        let all = merge([found.clone(), found]);
        assert_eq!(all.len(), 2, "sans répéter, ni garder celle sans adresse");
        assert_eq!(all[0].name, "Radio Canada Ici Musique - Québec City, QC");
        assert_eq!(all[0].about, "Quebec · blues, classical");
        assert_eq!(
            all[0].cover, "",
            "une icône d'onglet n'est pas une couverture"
        );
        assert_eq!(
            (all[1].name.as_str(), all[1].about.as_str()),
            ("Sans état", "FR")
        );
        assert_eq!(all[1].url, "http://exemple.ca/a");
        assert_eq!(all[1].cover, "https://exemple.ca/logo.PNG?v=2");
        assert_eq!(all[1].play()["live"], true);
    }

    #[test]
    fn coupe_un_nom_interminable() {
        assert_eq!(clean(&"é ".repeat(300)).chars().count(), LONGEST);
    }
}
