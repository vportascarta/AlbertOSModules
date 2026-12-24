//! Règles du module, sans réseau : entités, permissions, services et textes.

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// Entités décrites au modèle en une fois : au-delà, un petit modèle s'y perd.
const MAX_FOUND: usize = 40;

/// Entité de Home Assistant.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub id: String,
    pub name: String,
    pub state: String,
    pub unit: String,
    pub class: String,
    /// Précision utile : luminosité, température mesurée ou visée.
    pub detail: String,
}

impl Entity {
    /// Lit un état tel que Home Assistant l'envoie.
    pub fn parse(value: &Value) -> Option<Self> {
        let id = value["entity_id"].as_str()?.to_owned();
        let attributes = &value["attributes"];
        let text = |name: &str| attributes[name].as_str().unwrap_or_default().to_owned();
        let name = Some(text("friendly_name")).filter(|name| !name.is_empty());
        let mut details = Vec::new();
        if let Some(brightness) = attributes["brightness"].as_f64() {
            details.push(format!("{:.0} %", brightness / 255.0 * 100.0));
        }
        if let Some(current) = attributes["current_temperature"].as_f64() {
            details.push(format!("mesure {}°", decimal(current)));
        }
        if let Some(target) = attributes["temperature"].as_f64() {
            // Pour la météo, c'est la température de l'air.
            details.push(if id.starts_with("weather.") {
                format!("{}°", decimal(target))
            } else {
                format!("consigne {}°", decimal(target))
            });
        }
        Some(Self {
            name: name.unwrap_or_else(|| id.clone()),
            state: value["state"].as_str()?.to_owned(),
            unit: text("unit_of_measurement"),
            class: text("device_class"),
            detail: details.join(", "),
            id,
        })
    }

    pub fn domain(&self) -> &str {
        self.id.split('.').next().unwrap_or_default()
    }

    /// État en français, avec son unité.
    pub fn readable(&self) -> String {
        let state = match (self.domain(), self.state.as_str()) {
            (_, "unavailable") => "indisponible",
            (_, "unknown") => "inconnu",
            ("binary_sensor", "on") => "actif",
            ("binary_sensor", "off") => "inactif",
            (_, "on") => "allumé",
            (_, "off") => "éteint",
            ("cover", "open") => "ouvert",
            ("cover", "opening") => "en ouverture",
            ("cover", "closed") => "fermé",
            ("cover", "closing") => "en fermeture",
            ("lock", "locked") => "verrouillé",
            ("lock", "unlocked") => "déverrouillé",
            ("climate", "heat") => "chauffage",
            ("climate", "cool") => "climatisation",
            ("climate", "heat_cool" | "auto") => "automatique",
            ("climate", "dry") => "déshumidification",
            ("climate", "fan_only") => "ventilation",
            ("weather", state) => weather(state),
            (_, "home") => "à la maison",
            (_, "not_home") => "absent",
            (_, state) => state,
        };
        let mut text = if self.unit.is_empty() {
            state.to_owned()
        } else {
            format!("{} {}", state.replace('.', ","), self.unit)
        };
        if !self.detail.is_empty() {
            text = format!("{text} ({})", self.detail);
        }
        text
    }
}

/// Conditions météo de Home Assistant.
fn weather(state: &str) -> &str {
    match state {
        "clear-night" => "nuit claire",
        "cloudy" => "nuageux",
        "exceptional" => "conditions exceptionnelles",
        "fog" => "brouillard",
        "hail" => "grêle",
        "lightning" => "orage",
        "lightning-rainy" => "orage et pluie",
        "partlycloudy" => "partiellement nuageux",
        "pouring" => "forte pluie",
        "rainy" => "pluie",
        "snowy" => "neige",
        "snowy-rainy" => "neige et pluie",
        "sunny" => "ensoleillé",
        "windy" | "windy-variant" => "venteux",
        other => other,
    }
}

/// Une décimale au plus, avec la virgule française.
fn decimal(value: f64) -> String {
    format!("{}", (value * 10.0).round() / 10.0).replace('.', ",")
}

/// Liste d'entités permises : `light.salon`, `light.*` ou `*`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Patterns(Vec<String>);

impl Patterns {
    pub fn parse(text: &str) -> Self {
        Self(
            text.split([',', ' ', '\n'])
                .map(str::trim)
                .filter(|pattern| !pattern.is_empty())
                .map(str::to_owned)
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn matches(&self, id: &str) -> bool {
        self.0.iter().any(|pattern| {
            pattern
                .strip_suffix('*')
                .map_or(pattern == id, |prefix| id.starts_with(prefix))
        })
    }
}

/// Réglages de permission.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    pub visible: Patterns,
    pub controllable: Patterns,
    pub confirm: Patterns,
    /// Lance scènes, scripts et boutons sans demander.
    pub free_scenes: bool,
}

impl Rules {
    /// Une action commandable reste visible, sinon le modèle ne la trouverait pas.
    pub fn is_visible(&self, id: &str) -> bool {
        self.visible.matches(id) || self.controllable.matches(id)
    }

    /// Serrures, alarmes et portes d'accès exigent toujours un toucher à l'écran.
    ///
    /// Une scène ou un script peut cacher une serrure, et une ouverture sans nature
    /// connue peut être un garage : sans avis contraire, ils demandent aussi.
    pub fn is_sensitive(&self, entity: &Entity) -> bool {
        matches!(entity.domain(), "lock" | "alarm_control_panel")
            || entity.domain() == "cover"
                && !matches!(
                    entity.class.as_str(),
                    "awning" | "blind" | "curtain" | "shade" | "shutter"
                )
            || !self.free_scenes && matches!(entity.domain(), "scene" | "script" | "button")
            || self.confirm.matches(&entity.id)
    }
}

/// Appel de service prêt à envoyer.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    pub path: String,
    pub body: Value,
    /// Action en français, à l'infinitif.
    pub label: String,
}

/// Actions proposées au modèle.
pub const ACTIONS: [&str; 11] = [
    "turn_on",
    "turn_off",
    "toggle",
    "set_brightness",
    "set_temperature",
    "open",
    "close",
    "stop",
    "lock",
    "unlock",
    "activate",
];

/// Traduit une action en service ; seules les combinaisons connues passent.
pub fn service(entity: &Entity, action: &str, value: Option<f64>) -> Result<Service, String> {
    let domain = entity.domain();
    let on_off = matches!(
        domain,
        "light" | "switch" | "fan" | "input_boolean" | "climate" | "media_player" | "humidifier"
    );
    let number = |low: f64, high: f64| {
        value
            .filter(|value| (low..=high).contains(value))
            .ok_or_else(|| format!("indique une valeur entre {low} et {high}"))
    };
    let mut body = json!({ "entity_id": entity.id });
    let (name, verb) = match (action, domain) {
        ("turn_on", _) if on_off => ("turn_on", "Allumer"),
        ("turn_off", _) if on_off => ("turn_off", "Éteindre"),
        ("toggle", _) if on_off => ("toggle", "Basculer"),
        ("set_brightness", "light") => {
            body["brightness_pct"] = json!(number(0.0, 100.0)?);
            ("turn_on", "Régler")
        }
        ("set_temperature", "climate") => {
            // Bornes larges pour couvrir °C et °F ; Home Assistant applique les siennes.
            body["temperature"] = json!(number(5.0, 95.0)?);
            ("set_temperature", "Régler")
        }
        ("open", "cover") => ("open_cover", "Ouvrir"),
        ("close", "cover") => ("close_cover", "Fermer"),
        ("stop", "cover") => ("stop_cover", "Arrêter"),
        ("lock", "lock") => ("lock", "Verrouiller"),
        ("unlock", "lock") => ("unlock", "Déverrouiller"),
        ("activate", "scene" | "script") => ("turn_on", "Activer"),
        ("activate", "button") => ("press", "Activer"),
        _ => {
            return Err(format!("action {action} impossible pour {}", entity.id));
        }
    };
    Ok(Service {
        path: format!("{domain}/{name}"),
        body,
        label: format!("{verb} : {}", entity.name),
    })
}

/// Action faite par un toucher sur la tuile.
pub fn tap(entity: &Entity) -> Option<&'static str> {
    Some(match (entity.domain(), entity.state.as_str()) {
        ("light" | "switch" | "fan" | "input_boolean", _) => "toggle",
        ("cover", "open") => "close",
        ("cover", "closed") => "open",
        ("lock", "locked") => "unlock",
        ("lock", "unlocked") => "lock",
        ("scene" | "script" | "button", _) => "activate",
        _ => return None,
    })
}

/// Cherche par nom ou identifiant, sans tenir compte des accents ni de la casse.
pub fn search<'a>(entities: &'a BTreeMap<String, Entity>, query: &str) -> Vec<&'a Entity> {
    let query = fold(query);
    // Les mots de liaison empêcheraient « lampe du salon » de trouver « Lampe salon ».
    let words: Vec<&str> = query
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.len() > 2 && !matches!(*word, "les" | "des" | "aux" | "dans" | "sur"))
        .collect();
    let score = |entity: &Entity| {
        let text = fold(&format!("{} {}", entity.name, entity.id));
        words
            .iter()
            .filter(|word| text.contains(word.trim_end_matches('s')))
            .count()
    };
    let mut scored: Vec<(usize, &Entity)> = entities
        .values()
        .map(|entity| (score(entity), entity))
        .collect();
    // Garde les meilleures correspondances, même si aucune n'a tous les mots.
    let best = scored.iter().map(|(score, _)| *score).max().unwrap_or(0);
    scored.retain(|(score, _)| *score == best && (best > 0 || words.is_empty()));
    scored.truncate(MAX_FOUND);
    scored.into_iter().map(|(_, entity)| entity).collect()
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(id: &str, name: &str, state: &str, class: &str) -> Entity {
        Entity::parse(&json!({ "entity_id": id, "state": state,
            "attributes": { "friendly_name": name, "device_class": class } }))
        .unwrap()
    }

    #[test]
    fn permissions() {
        let rules = Rules {
            visible: Patterns::parse("sensor.*, climate.salon"),
            controllable: Patterns::parse("light.*"),
            confirm: Patterns::parse("switch.four"),
            free_scenes: false,
        };
        assert!(rules.is_visible("sensor.x") && rules.is_visible("light.x"));
        assert!(!rules.is_visible("climate.salon2") && !rules.controllable.matches("sensor.x"));
        for (id, class, sensitive) in [
            ("lock.entree", "", true),
            ("cover.garage", "garage", true),
            ("cover.store", "blind", false),
            ("switch.four", "", true),
            ("light.salon", "", false),
            ("cover.inconnu", "", true),
            ("scene.nuit", "", true),
            ("script.partir", "", true),
        ] {
            assert_eq!(
                rules.is_sensitive(&entity(id, "x", "on", class)),
                sensitive,
                "{id}"
            );
        }
        let free = Rules {
            free_scenes: true,
            ..rules
        };
        assert!(!free.is_sensitive(&entity("scene.nuit", "x", "on", "")));
        assert!(free.is_sensitive(&entity("lock.entree", "x", "locked", "")));
    }

    #[test]
    fn services_connus_seulement() {
        let light = entity("light.salon", "Lampe", "off", "");
        let dimmed = service(&light, "set_brightness", Some(40.0)).unwrap();
        assert_eq!(dimmed.path, "light/turn_on");
        assert_eq!(
            dimmed.body,
            json!({ "entity_id": "light.salon", "brightness_pct": 40.0 })
        );
        service(&light, "set_brightness", None).unwrap_err();
        service(&light, "set_brightness", Some(400.0)).unwrap_err();
        service(&light, "unlock", None).unwrap_err();
        service(&light, "../config", None).unwrap_err();
    }

    #[test]
    fn recherche_tolerante() {
        let entities: BTreeMap<_, _> = [
            entity("light.salon", "Lampe salon", "on", ""),
            entity("light.cuisine", "Plafonnier cuisine", "on", ""),
            entity("light.entree", "Lumière entrée", "on", ""),
        ]
        .into_iter()
        .map(|entity| (entity.id.clone(), entity))
        .collect();
        let found = |query| -> Vec<&str> {
            search(&entities, query)
                .iter()
                .map(|entity| entity.id.as_str())
                .collect()
        };
        assert_eq!(found("la lampe du salon"), ["light.salon"]);
        assert_eq!(found("lumieres de l'ENTREE"), ["light.entree"]);
        assert_eq!(found("").len(), 3);
        assert!(found("piscine").is_empty());
    }

    #[test]
    fn etats_lisibles() {
        let light =
            json!({ "entity_id": "light.a", "state": "on", "attributes": { "brightness": 102 } });
        assert_eq!(Entity::parse(&light).unwrap().readable(), "allumé (40 %)");
        let sensor = json!({ "entity_id": "sensor.a", "state": "21.5",
            "attributes": { "unit_of_measurement": "°C" } });
        assert_eq!(Entity::parse(&sensor).unwrap().readable(), "21,5 °C");
        let weather = json!({ "entity_id": "weather.maison", "state": "partlycloudy",
            "attributes": { "temperature": -3.0 } });
        assert_eq!(
            Entity::parse(&weather).unwrap().readable(),
            "partiellement nuageux (-3°)"
        );
        assert_eq!(Entity::parse(&json!({ "state": "on" })), None);
    }
}
