//! Règles du module, sans réseau : entités, permissions, services et textes.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::commands::{self, SETTINGS};
use crate::traductions::tr;

/// Entités décrites au modèle en une fois : au-delà, un petit modèle s'y perd.
const MAX_FOUND: usize = 40;

/// Décimales au plus : Home Assistant en propose six.
const MAX_DECIMALS: u8 = 10;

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
    /// Luminosité, volume ou vitesse de 0 à 100, ou température visée ; absent si
    /// l'appareil n'en a pas.
    pub level: Option<f64>,
    /// Température mesurée, ou ouverture d'un volet de 0 à 100.
    pub measure: Option<f64>,
    /// Températures permises : minimum, maximum et pas.
    pub range: Option<(f64, f64, f64)>,
    /// Modes d'un thermostat.
    pub modes: Vec<String>,
    /// Nombre de vitesses d'un ventilateur.
    pub speeds: u32,
    /// Ce que sait faire un lecteur : bits `supported_features` de Home Assistant.
    pub features: u64,
    pub muted: bool,
    /// Couleur d'une lampe allumée, écrite `#rrggbb`.
    pub color: Option<String>,
    /// Teinte de 0 à 360 ; absente si la lampe n'a pas de couleurs.
    pub hue: Option<f64>,
    pub white: Option<White>,
    /// Attributs des commandes particulières, tels que Home Assistant les envoie.
    pub settings: Value,
}

/// Blancs d'une lampe, du plus chaud au plus froid, en kelvins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct White {
    pub warmest: f64,
    pub coldest: f64,
    /// Absent quand la lampe montre une couleur.
    pub now: Option<f64>,
}

impl White {
    /// Lit les limites de la lampe, à défaut celles de Home Assistant.
    fn parse(attributes: &Value) -> Option<Self> {
        let number = |name: &str| attributes[name].as_f64();
        let white = Self {
            warmest: number("min_color_temp_kelvin").unwrap_or(2000.0),
            coldest: number("max_color_temp_kelvin").unwrap_or(6535.0),
            now: number("color_temp_kelvin"),
        };
        (white.warmest < white.coldest).then_some(white)
    }
}

impl Entity {
    /// Lit un état tel que Home Assistant l'envoie.
    pub fn parse(value: &Value) -> Option<Self> {
        let id = value["entity_id"].as_str()?.to_owned();
        let attributes = &value["attributes"];
        let text = |name: &str| attributes[name].as_str().unwrap_or_default().to_owned();
        let name = Some(text("friendly_name")).filter(|name| !name.is_empty());
        let number = |name: &str| attributes[name].as_f64();
        let light = id.starts_with("light.");
        let lights = |wanted: fn(&str) -> bool| {
            let modes = attributes["supported_color_modes"].as_array();
            let mut modes = modes.into_iter().flatten().filter_map(Value::as_str);
            light && modes.any(wanted)
        };
        let colored = lights(|mode| matches!(mode, "hs" | "xy" | "rgb" | "rgbw" | "rgbww"));
        let whites = lights(|mode| mode == "color_temp");
        let level = match id.split('.').next() {
            Some("light") => {
                let dimmable = lights(|mode| !matches!(mode, "onoff" | "unknown"));
                number("brightness")
                    .map(|level| (level / 255.0 * 100.0).round())
                    .or(dimmable.then_some(0.0))
            }
            Some("media_player") => number("volume_level").map(|level| (level * 100.0).round()),
            Some("climate") => number("temperature"),
            Some("fan") => number("percentage"),
            _ => None,
        };
        let range = number("min_temp")
            .zip(number("max_temp"))
            .map(|(low, high)| (low, high, number("target_temp_step").unwrap_or(0.5)))
            .filter(|(low, high, step)| low < high && *step > 0.0 && *step <= high - low);
        let modes = attributes["hvac_modes"].as_array().into_iter().flatten();
        let modes = modes.filter_map(Value::as_str).map(str::to_owned);
        let mut details: Vec<String> = ["media_title", "media_artist"]
            .into_iter()
            .map(text)
            .filter(|text| !text.is_empty())
            .collect();
        if let Some(brightness) = attributes["brightness"].as_f64() {
            details.push(format!("{:.0} %", brightness / 255.0 * 100.0));
        }
        if let Some(current) = attributes["current_temperature"].as_f64() {
            details.push(format!("{} {}°", tr("mesure"), decimal(current)));
        }
        if let Some(target) = attributes["temperature"].as_f64() {
            // Pour la météo, c'est la température de l'air.
            details.push(if id.starts_with("weather.") {
                format!("{}°", decimal(target))
            } else {
                format!("{} {}°", tr("consigne"), decimal(target))
            });
        }
        Some(Self {
            name: name.unwrap_or_else(|| id.clone()),
            state: value["state"].as_str()?.to_owned(),
            unit: text("unit_of_measurement"),
            class: text("device_class"),
            detail: details.join(", "),
            level,
            measure: match id.split('.').next() {
                Some("weather") => number("temperature"),
                Some("cover") => number("current_position"),
                _ => number("current_temperature"),
            },
            range,
            modes: modes.collect(),
            speeds: speeds(number("percentage_step")),
            features: attributes["supported_features"].as_u64().unwrap_or(0),
            muted: attributes["is_volume_muted"] == true,
            color: light.then(|| hex(&attributes["rgb_color"])).flatten(),
            hue: colored.then(|| attributes["hs_color"][0].as_f64().unwrap_or(0.0)),
            settings: SETTINGS
                .iter()
                .filter_map(|name| Some(((*name).to_owned(), attributes.get(name)?.clone())))
                .collect(),
            white: White::parse(attributes).filter(|_| whites),
            id,
        })
    }

    pub fn domain(&self) -> &str {
        self.id.split('.').next().unwrap_or_default()
    }

    /// Ce que veut dire un capteur à deux états, selon sa nature.
    fn contact(&self) -> &str {
        let on = self.state == "on";
        match self.class.as_str() {
            _ if !matches!(self.state.as_str(), "on" | "off") => &self.state,
            "door" | "garage_door" | "opening" | "window" if on => tr("ouvert"),
            "door" | "garage_door" | "opening" | "window" => tr("fermé"),
            "motion" | "occupancy" | "presence" if on => tr("quelqu'un"),
            "motion" | "occupancy" | "presence" => tr("personne"),
            "moisture" if on => tr("eau détectée"),
            "moisture" => tr("sec"),
            "smoke" | "gas" | "carbon_monoxide" | "problem" | "safety" if on => tr("alerte"),
            "smoke" | "gas" | "carbon_monoxide" | "problem" | "safety" => tr("rien à signaler"),
            "battery" if on => tr("faible"),
            "battery" => tr("chargée"),
            _ if on => tr("actif"),
            _ => tr("inactif"),
        }
    }

    /// État en toutes lettres, sans unité ni précision.
    pub fn state_text(&self) -> &str {
        match (self.domain(), self.state.as_str()) {
            (_, "unavailable") => tr("indisponible"),
            (_, "unknown") => tr("inconnu"),
            ("alarm_control_panel", state) => commands::alarm(state),
            ("update", "on") => tr("mise à jour disponible"),
            ("update", "off") => tr("à jour"),
            ("vacuum", "cleaning") => tr("nettoyage en cours"),
            ("vacuum", "docked") => tr("à sa base"),
            ("vacuum", "returning") => tr("retour à sa base"),
            ("vacuum", "error") => tr("en erreur"),
            ("binary_sensor", _) => self.contact(),
            ("media_player" | "vacuum", "idle") => tr("inactif"),
            (_, "on") => tr("allumé"),
            (_, "off") => tr("éteint"),
            ("cover", "open") => tr("ouvert"),
            ("cover", "opening") => tr("en ouverture"),
            ("cover", "closed") => tr("fermé"),
            ("cover", "closing") => tr("en fermeture"),
            ("lock", "locked") => tr("verrouillé"),
            ("lock", "unlocked") => tr("déverrouillé"),
            ("climate", "heat") => tr("chauffage"),
            ("climate", "cool") => tr("climatisation"),
            ("climate", "heat_cool" | "auto") => tr("automatique"),
            ("climate", "dry") => tr("déshumidification"),
            ("climate", "fan_only") => tr("ventilation"),
            ("weather", state) => weather(state),
            ("media_player", "playing") => tr("en lecture"),
            ("media_player" | "vacuum", "paused") => tr("en pause"),
            ("media_player", "standby") => tr("en veille"),
            ("media_player", "buffering") => tr("en chargement"),
            (_, "home") => tr("à la maison"),
            (_, "not_home") => tr("absent"),
            (_, state) => state,
        }
    }

    /// État en toutes lettres, avec son unité et sa précision.
    pub fn readable(&self) -> String {
        let state = self.state_text();
        let mut text = if self.unit.is_empty() {
            state.to_owned()
        } else {
            format!("{} {}", point(state), self.unit)
        };
        if !self.detail.is_empty() {
            text = format!("{text} ({})", self.detail);
        }
        text
    }
}

/// Écrit `[255, 128, 0]` sous la forme `#ff8000`.
fn hex(rgb: &Value) -> Option<String> {
    let channel = |index: usize| {
        rgb[index]
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
    };
    let (red, green, blue) = (channel(0)?, channel(1)?, channel(2)?);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}

/// Vitesses d'un ventilateur d'après l'écart entre deux, en pour cent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "de 1 à 100, une fois l'écart vérifié"
)]
fn speeds(step: Option<f64>) -> u32 {
    step.filter(|step| (1.0..=100.0).contains(step))
        .map_or(0, |step| (100.0 / step).round() as u32)
}

/// Conditions météo de Home Assistant.
fn weather(state: &str) -> &str {
    match state {
        "clear-night" => tr("nuit claire"),
        "cloudy" => tr("nuageux"),
        "exceptional" => tr("conditions exceptionnelles"),
        "fog" => tr("brouillard"),
        "hail" => tr("grêle"),
        "lightning" => tr("orage"),
        "lightning-rainy" => tr("orage et pluie"),
        "partlycloudy" => tr("partiellement nuageux"),
        "pouring" => tr("forte pluie"),
        "rainy" => tr("pluie"),
        "snowy" => tr("neige"),
        "snowy-rainy" => tr("neige et pluie"),
        "sunny" => tr("ensoleillé"),
        "windy" | "windy-variant" => tr("venteux"),
        other => other,
    }
}

/// Une décimale au plus, dans l'écriture de la langue.
fn decimal(value: f64) -> String {
    point(&format!("{}", (value * 10.0).round() / 10.0))
}

/// Écrit un nombre avec la virgule française ou le point anglais.
fn point(number: &str) -> String {
    number.replace('.', tr(","))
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
        // Une mise à jour redémarre l'appareil et ne se défait pas toujours.
        matches!(entity.domain(), "lock" | "alarm_control_panel" | "update")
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
    /// Action à l'infinitif, dans la langue de l'appareil.
    pub label: String,
}

/// Actions proposées au modèle. L'écran en a d'autres, dont un petit modèle se passe.
pub const ACTIONS: &[&str] = &[
    "turn_on",
    "turn_off",
    "toggle",
    "set_brightness",
    "set_hue",
    "set_color_temperature",
    "set_temperature",
    "set_humidity",
    "set_value",
    "select_option",
    "open",
    "close",
    "stop",
    "set_position",
    "set_tilt",
    "lock",
    "unlock",
    "activate",
    "play",
    "pause",
    "next",
    "previous",
    "mute",
    "unmute",
    "set_volume",
    "set_speed",
    "start",
    "return_to_base",
    "locate",
    "install",
    "arm_home",
    "arm_away",
    "arm_night",
    "disarm",
];

/// Valeur donnée, si elle est dans les limites.
pub fn within(value: Option<f64>, low: f64, high: f64) -> Result<f64, String> {
    value
        .filter(|value| (low..=high).contains(value))
        .ok_or_else(|| {
            format!(
                "{} {low} {} {high}",
                tr("indique une valeur entre"),
                tr("et")
            )
        })
}

/// Traduit une action en service ; seules les combinaisons connues passent.
pub fn service(entity: &Entity, action: &str, value: Option<f64>) -> Result<Service, String> {
    let domain = entity.domain();
    let on_off = matches!(
        domain,
        "light" | "switch" | "fan" | "input_boolean" | "climate" | "media_player" | "humidifier"
    );
    let number = |low: f64, high: f64| within(value, low, high);
    let mut body = json!({ "entity_id": entity.id });
    let (name, verb) = match (action, domain) {
        ("turn_on", _) if on_off => ("turn_on", tr("Allumer")),
        ("turn_off", _) if on_off => ("turn_off", tr("Éteindre")),
        ("toggle", _) if on_off => ("toggle", tr("Basculer")),
        ("set_brightness", "light") => {
            body["brightness_pct"] = json!(number(0.0, 100.0)?);
            ("turn_on", tr("Régler"))
        }
        ("set_hue", "light") if entity.hue.is_some() => {
            // Une couleur franche : la teinte d'un blanc ne se verrait pas.
            body["hs_color"] = json!([number(0.0, 360.0)?, 100]);
            ("turn_on", tr("Changer la couleur"))
        }
        ("set_color_temperature", "light") if let Some(white) = entity.white => {
            body["color_temp_kelvin"] = json!(number(white.warmest, white.coldest)?.round());
            ("turn_on", tr("Changer le blanc"))
        }
        ("set_temperature", "climate") => {
            // Bornes larges pour couvrir °C et °F ; Home Assistant applique les siennes.
            body["temperature"] = json!(number(5.0, 95.0)?);
            ("set_temperature", tr("Régler"))
        }
        ("set_speed", "fan") => {
            body["percentage"] = json!(number(0.0, 100.0)?.round());
            ("set_percentage", tr("Régler la vitesse"))
        }
        // Cran d'un ventilateur, tel que le montre la tuile.
        ("set_notch", "fan") => {
            let speeds = f64::from(entity.speeds.max(1));
            body["percentage"] = json!((number(0.0, speeds)? / speeds * 100.0).round());
            ("set_percentage", tr("Régler la vitesse"))
        }
        // Seulement un mode que l'appareil annonce.
        (
            "mode_off" | "mode_heat" | "mode_cool" | "mode_heat_cool" | "mode_auto" | "mode_dry"
            | "mode_fan_only",
            "climate",
        ) if entity
            .modes
            .iter()
            .any(|mode| action.strip_prefix("mode_") == Some(mode)) =>
        {
            body["hvac_mode"] = json!(action.trim_start_matches("mode_"));
            ("set_hvac_mode", tr("Changer le mode"))
        }
        ("set_volume", "media_player") => {
            body["volume_level"] = json!(number(0.0, 100.0)? / 100.0);
            ("volume_set", tr("Régler le volume"))
        }
        ("mute" | "unmute", "media_player") => {
            body["is_volume_muted"] = json!(action == "mute");
            (
                "volume_mute",
                if action == "mute" {
                    tr("Couper le son")
                } else {
                    tr("Remettre le son")
                },
            )
        }
        ("play", "media_player") => ("media_play", tr("Lire")),
        ("pause", "media_player") => ("media_pause", tr("Mettre en pause")),
        ("stop", "media_player") => ("media_stop", tr("Arrêter")),
        ("next", "media_player") => ("media_next_track", tr("Passer au suivant")),
        ("previous", "media_player") => ("media_previous_track", tr("Revenir au précédent")),
        ("open", "cover") => ("open_cover", tr("Ouvrir")),
        ("close", "cover") => ("close_cover", tr("Fermer")),
        ("stop", "cover") => ("stop_cover", tr("Arrêter")),
        ("lock", "lock") => ("lock", tr("Verrouiller")),
        ("unlock", "lock") => ("unlock", tr("Déverrouiller")),
        ("activate", "scene" | "script") => ("turn_on", tr("Activer")),
        ("activate", "button") => ("press", tr("Activer")),
        _ => {
            let (name, verb, fields) =
                commands::order(entity, action, value)?.ok_or_else(|| {
                    format!("action {action} {} {}", tr("impossible pour"), entity.id)
                })?;
            if let (Some(body), Value::Object(fields)) = (body.as_object_mut(), fields) {
                body.extend(fields);
            }
            (name, verb)
        }
    };
    Ok(Service {
        path: format!("{domain}/{name}"),
        body,
        label: format!("{verb}{}{}", tr(" : "), entity.name),
    })
}

/// Action faite par un toucher sur la tuile.
pub fn tap(entity: &Entity) -> Option<&'static str> {
    Some(match (entity.domain(), entity.state.as_str()) {
        ("light" | "switch" | "fan" | "input_boolean" | "humidifier", _) => "toggle",
        ("cover", "open") => "close",
        ("cover", "closed") => "open",
        ("lock", "locked") => "unlock",
        ("lock", "unlocked") => "lock",
        ("scene" | "script" | "button", _) => "activate",
        _ => return None,
    })
}

/// Température et modes d'un thermostat, d'après ce qu'il annonce.
pub fn thermostat(entity: &Entity) -> Option<Value> {
    if entity.domain() != "climate" {
        return None;
    }
    let button = |mode: &String| {
        let (icon, label) = match mode.as_str() {
            "off" => ("power", tr("Éteindre")),
            "heat" => ("flame", tr("Chauffage")),
            "cool" => ("snowflake", tr("Climatisation")),
            "heat_cool" => ("sun-snow", tr("Chauffage ou climatisation")),
            "auto" => ("clock", tr("Automatique")),
            "dry" => ("droplets", tr("Déshumidification")),
            "fan_only" => ("fan", tr("Ventilation")),
            _ => return None,
        };
        Some(
            json!({ "id": format!("do:mode_{mode}:{}", entity.id), "icon": icon, "label": label,
            "on": *mode == entity.state, "tint": climate_tint(mode) }),
        )
    };
    let mut buttons: Vec<Value> = entity.modes.iter().filter_map(button).collect();
    // Un seul mode ne laisse rien à choisir.
    if buttons.len() < 2 {
        buttons.clear();
    }
    // Éteint, ou réglé entre deux températures, il n'en vise aucune.
    let target = entity
        .level
        .zip(entity.range)
        .map(|(level, (low, high, step))| {
            json!({ "id": format!("do:set_temperature:{}", entity.id), "label": tr("Consigne"),
            "value": level.clamp(low, high), "min": low, "max": high, "step": step,
            "unit": "°", "icon": "thermometer", "tint": climate_tint(&entity.state) })
        });
    let mut sliders: Vec<Value> = target.into_iter().collect();
    // Entre deux températures, il a une consigne pour chacune.
    sliders.extend(commands::target_sliders(entity));
    if buttons.is_empty() && sliders.is_empty() {
        return None;
    }
    Some(json!({ "title": entity.name, "detail": entity.state_text(),
        "icon": climate_icon(&entity.state), "on": entity.state != "off",
        "tint": climate_tint(&entity.state),
        "value": entity.measure.map_or_else(String::new, decimal), "unit": "°",
        "buttons": buttons, "sliders": sliders }))
}

/// Curseur d'un ventilateur qui a plusieurs vitesses : par crans s'il y en a peu.
pub fn fan(entity: &Entity) -> Option<Value> {
    if entity.domain() != "fan" || entity.speeds < 2 {
        return None;
    }
    let on = entity.state == "on";
    let level = entity.level.filter(|_| on).unwrap_or(0.0).clamp(0.0, 100.0);
    let (action, value, max, unit) = if entity.speeds <= 10 {
        let speeds = f64::from(entity.speeds);
        let notch = (level / 100.0 * speeds).round();
        ("set_notch", notch, speeds, format!("/ {speeds}"))
    } else {
        ("set_speed", level.round(), 100.0, "%".to_owned())
    };
    Some(
        json!({ "id": format!("do:{action}:{}", entity.id), "label": entity.name,
        "value": value, "max": max, "unit": unit, "icon": "fan",
        "toggle": format!("tap:{}", entity.id), "on": on }),
    )
}

/// Ce que la tuile montre d'un appareil : son état, et ses commandes s'il le permet.
pub fn group(entity: &Entity, controllable: bool) -> Value {
    if controllable && entity.state != "unavailable" {
        if let Some(sliders) = colors(entity) {
            return json!({ "sliders": sliders });
        }
        if let Some(slider) = dimmer(entity).or_else(|| fan(entity)) {
            return json!({ "sliders": [slider] });
        }
        let special = commands::player(entity).or_else(|| thermostat(entity));
        if let Some(group) = special.or_else(|| commands::group(entity)) {
            return group;
        }
        if entity.domain() == "cover" {
            return commands::cover(entity);
        }
        if let Some(action) = tap(entity) {
            return toggle(entity, action);
        }
    }
    reading(entity)
}

/// Appareil à un seul bouton : l'icône dit l'état, le nom du bouton ce qu'il fera.
pub fn toggle(entity: &Entity, action: &str) -> Value {
    let on = entity.state == "on";
    let (icon, tint, lit) = match (entity.domain(), entity.state.as_str()) {
        ("lock", "locked") => ("lock", "good", true),
        ("lock", _) => ("lock-open", "danger", true),
        ("light", "on") => ("lightbulb", "light", true),
        ("light", _) => ("lightbulb-off", "light", false),
        ("fan", _) => ("fan", "accent", on),
        ("humidifier", _) => ("droplets", "cool", on),
        ("switch", _) if entity.class == "outlet" => ("plug", "accent", on),
        _ if action == "activate" => ("sparkles", "accent", false),
        _ => ("power", "accent", on),
    };
    let verb = match action {
        "unlock" => tr("Déverrouiller"),
        "lock" => tr("Verrouiller"),
        "activate" => tr("Activer"),
        _ if on => tr("Éteindre"),
        _ => tr("Allumer"),
    };
    // L'état d'une scène est la date de son dernier emploi : elle n'apprend rien.
    let detail = if action == "activate" {
        ""
    } else {
        entity.state_text()
    };
    json!({ "title": entity.name, "detail": detail, "buttons": [
        { "id": format!("tap:{}", entity.id), "icon": icon, "tint": tint, "on": lit,
          "label": format!("{verb} {}", entity.name) }] })
}

/// État d'un appareil sans commande : icône, couleur, et mesure en grand.
pub fn reading(entity: &Entity) -> Value {
    let on = entity.state == "on";
    let number = entity.state.parse::<f64>().ok();
    let class = entity.class.as_str();
    let (icon, tint, lit) = match (entity.domain(), class) {
        _ if matches!(entity.state.as_str(), "unavailable" | "unknown") => {
            ("unplug", "accent", false)
        }
        ("weather", _) => weather_icon(&entity.state),
        ("climate", _) => (
            climate_icon(&entity.state),
            climate_tint(&entity.state),
            entity.state != "off",
        ),
        ("light", _) if on => ("lightbulb", "light", true),
        ("light", _) => ("lightbulb-off", "light", false),
        ("lock", _) if entity.state == "locked" => ("lock", "good", true),
        ("lock", _) => ("lock-open", "danger", true),
        ("cover", _) => (cover_icon(entity), "accent", entity.state != "closed"),
        ("media_player", _) => ("speaker", "accent", entity.state == "playing"),
        ("person" | "device_tracker", _) if entity.state == "home" => ("house", "good", true),
        ("person" | "device_tracker", _) => ("map-pin", "accent", false),
        ("fan", _) => ("fan", "accent", on),
        ("humidifier", _) => ("droplets", "cool", on),
        ("vacuum", _) => match entity.state.as_str() {
            "error" => ("bot", "danger", true),
            state => ("bot", "accent", state == "cleaning"),
        },
        ("update", _) => ("circle-arrow-up", "accent", on),
        ("select" | "input_select", _) => ("list", "accent", false),
        ("alarm_control_panel", _) => match entity.state.as_str() {
            "triggered" => ("shield-alert", "danger", true),
            "disarmed" => ("shield-off", "accent", false),
            "pending" | "arming" | "disarming" => ("shield", "warning", true),
            _ => ("shield-check", "good", true),
        },
        ("binary_sensor", "door" | "garage_door" | "opening" | "window") if on => {
            ("door-open", "warning", true)
        }
        ("binary_sensor", "door" | "garage_door" | "opening" | "window") => {
            ("door-closed", "accent", false)
        }
        ("binary_sensor", "motion" | "occupancy" | "presence") => ("footprints", "accent", on),
        ("binary_sensor", "moisture") => ("droplets", "danger", on),
        ("binary_sensor", "smoke" | "gas" | "carbon_monoxide" | "problem" | "safety") => {
            ("triangle-alert", "danger", on)
        }
        (_, "battery") if number.is_some_and(|level| level < 20.0) || on => {
            ("battery-low", "danger", true)
        }
        (_, "battery") => ("battery", "good", number.is_some()),
        (_, "temperature") => ("thermometer", "accent", false),
        (_, "humidity" | "moisture") => ("droplets", "cool", number.is_some()),
        (_, "power" | "energy" | "current" | "voltage") => ("zap", "accent", false),
        (_, "illuminance") => ("sun", "accent", false),
        (_, "carbon_dioxide" | "aqi" | "pm25" | "pm10") => ("wind", "accent", false),
        _ => ("gauge", "accent", on),
    };
    let mut group = json!({ "title": entity.name, "icon": icon, "tint": tint, "on": lit });
    let measure = entity.measure.filter(|_| entity.domain() != "cover");
    if let Some(measure) = measure {
        group["value"] = json!(decimal(measure));
        group["unit"] = json!("°");
        group["detail"] = json!(entity.state_text());
    } else if number.is_some() {
        group["value"] = json!(point(&entity.state));
        group["unit"] = json!(entity.unit);
    } else {
        group["detail"] = json!(entity.readable());
    }
    let level = match (entity.domain(), class) {
        ("cover", _) => entity.measure,
        (_, "battery" | "humidity" | "moisture") => number,
        _ => None,
    };
    if let Some(level) = level.filter(|level| (0.0..=100.0).contains(level)) {
        group["level"] = json!(level);
    }
    group
}

fn weather_icon(state: &str) -> (&'static str, &'static str, bool) {
    match state {
        "sunny" => ("sun", "light", true),
        "clear-night" => ("moon", "cool", true),
        "partlycloudy" => ("cloud-sun", "light", true),
        "fog" => ("cloud-fog", "accent", false),
        "hail" => ("cloud-hail", "cool", true),
        "lightning" | "lightning-rainy" => ("cloud-lightning", "warning", true),
        "pouring" | "rainy" => ("cloud-rain", "cool", true),
        "snowy" | "snowy-rainy" => ("cloud-snow", "cool", true),
        "windy" | "windy-variant" => ("wind", "accent", false),
        "exceptional" => ("triangle-alert", "danger", true),
        _ => ("cloud", "accent", false),
    }
}

fn climate_icon(mode: &str) -> &'static str {
    match mode {
        "heat" => "flame",
        "cool" => "snowflake",
        "heat_cool" => "sun-snow",
        "dry" => "droplets",
        "fan_only" => "fan",
        _ => "thermometer",
    }
}

fn climate_tint(mode: &str) -> &'static str {
    match mode {
        "heat" => "heat",
        "cool" | "dry" => "cool",
        _ => "accent",
    }
}

fn cover_icon(entity: &Entity) -> &'static str {
    if matches!(entity.class.as_str(), "garage" | "gate") {
        "warehouse"
    } else {
        "blinds"
    }
}

/// Morceau en cours, ou ce que fait le lecteur s'il n'en a pas.
pub fn state_or(entity: &Entity) -> &str {
    if entity.detail.is_empty() {
        entity.state_text()
    } else {
        &entity.detail
    }
}

/// Pièces de la maison, telles que Home Assistant les range.
#[derive(Debug, Default)]
pub struct Rooms {
    names: BTreeMap<String, String>,
    /// Pièce de chaque appareil.
    devices: BTreeMap<String, String>,
    /// Pièce propre à une entité, puis son appareil.
    entities: BTreeMap<String, (String, String)>,
    /// Autres noms des pièces, puis des entités, choisis dans Home Assistant.
    nicknames: BTreeMap<String, Vec<String>>,
    aliases: BTreeMap<String, Vec<String>>,
    /// Nom de chaque appareil : il n'a pas d'alias à lui, mais la personne peut le renommer.
    device_names: BTreeMap<String, String>,
}

/// Lit une liste d'alias. Un `null` y tient la place du nom habituel.
fn aliases(item: &Value) -> Vec<String> {
    let list = item["aliases"].as_array().into_iter().flatten();
    list.filter_map(Value::as_str)
        .map(|alias| alias.trim().to_owned())
        .filter(|alias| !alias.is_empty())
        .collect()
}

impl Rooms {
    /// Lit un des registres : `area`, `device` ou `entity`.
    pub fn read(&mut self, registry: &str, list: &Value) {
        let items = list.as_array().into_iter().flatten();
        let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
        match registry {
            "area" => {
                let named = items
                    .clone()
                    .map(|item| (text(item, "area_id"), aliases(item)));
                self.nicknames = named.collect();
                self.names = items
                    .map(|item| (text(item, "area_id"), text(item, "name")))
                    .collect();
            }
            "device" => {
                let named = items.clone().map(|item| {
                    let own = text(item, "name_by_user");
                    let name = if own.is_empty() {
                        text(item, "name")
                    } else {
                        own
                    };
                    (text(item, "id"), name)
                });
                self.device_names = named.collect();
                self.devices = items
                    .map(|item| (text(item, "id"), text(item, "area_id")))
                    .collect();
            }
            _ => {
                self.entities = items
                    .map(|item| {
                        let place = (text(item, "area_id"), text(item, "device_id"));
                        (text(item, "entity_id"), place)
                    })
                    .collect();
            }
        }
    }

    /// Nom et identifiant de la pièce d'une entité, à défaut celle de son appareil.
    pub fn of(&self, id: &str) -> Option<(&str, &str)> {
        let (area, device) = self.entities.get(id)?;
        let area = if area.is_empty() {
            self.devices.get(device)?
        } else {
            area
        };
        let (id, name) = self.names.get_key_value(area)?;
        Some((name, id))
    }

    /// Oublie les alias, avant de les redemander.
    pub fn forget_aliases(&mut self) {
        self.aliases.clear();
    }

    /// Retient les alias d'entités, rangées par identifiant.
    pub fn read_aliases(&mut self, entries: &Value) {
        let entries = entries.as_object().into_iter().flatten();
        let named = entries.map(|(id, entry)| (id.clone(), aliases(entry)));
        self.aliases
            .extend(named.filter(|(_, names)| !names.is_empty()));
    }

    /// Autres noms d'une entité : ses alias, puis son appareil si son nom ne le dit pas déjà.
    pub fn known_as(&self, entity: &Entity) -> Vec<&str> {
        let own = self.aliases.get(&entity.id).into_iter().flatten();
        let device = self.entities.get(&entity.id);
        let device = device.and_then(|(_, device)| self.device_names.get(device));
        let device = device.filter(|name| !fold(&entity.name).contains(&fold(name)));
        own.chain(device).map(String::as_str).collect()
    }

    /// Tout ce qui peut désigner une entité, pour la chercher.
    fn words(&self, entity: &Entity) -> String {
        let mut words = vec![entity.name.as_str(), &entity.id];
        words.extend(self.known_as(entity));
        if let Some((room, id)) = self.of(&entity.id) {
            words.push(room);
            let nicknames = self.nicknames.get(id).into_iter().flatten();
            words.extend(nicknames.map(String::as_str));
        }
        words.join(" ")
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// Choix d'affichage faits dans Home Assistant, lus dans le registre des entités.
#[derive(Debug, Default)]
pub struct Display {
    hidden: BTreeSet<String>,
    /// Décimales de chaque capteur qui en a un nombre fixé.
    decimals: BTreeMap<String, u8>,
}

impl Display {
    /// Lit le registre `entity`.
    pub fn read(&mut self, list: &Value) {
        *self = Self::default();
        for item in list.as_array().into_iter().flatten() {
            let Some(id) = item["entity_id"].as_str() else {
                continue;
            };
            if item["hidden_by"].is_string() {
                self.hidden.insert(id.to_owned());
            }
            // Le choix de la personne passe avant celui de l'intégration.
            let options = &item["options"]["sensor"];
            let decimals = options["display_precision"]
                .as_u64()
                .or_else(|| options["suggested_display_precision"].as_u64())
                .and_then(|decimals| u8::try_from(decimals).ok());
            if let Some(decimals) = decimals {
                self.decimals
                    .insert(id.to_owned(), decimals.min(MAX_DECIMALS));
            }
        }
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.contains(id)
    }

    /// L'entité avec sa mesure arrondie comme dans Home Assistant.
    pub fn rounded(&self, entity: &Entity) -> Entity {
        let mut entity = entity.clone();
        let number = entity
            .state
            .parse()
            .ok()
            .filter(|state: &f64| state.is_finite());
        if let Some((number, &decimals)) = number.zip(self.decimals.get(&entity.id)) {
            let scale = 10_f64.powi(decimals.into());
            // `+ 0.0` évite d'écrire « -0 ».
            let number = (number * scale).round() / scale + 0.0;
            entity.state = format!("{number:.*}", usize::from(decimals));
        }
        entity
    }
}

/// « Salon Plafonnier », dans la carte du salon, s'y lit « Plafonnier ».
pub fn short(name: &str, room: &str) -> String {
    let rest = name
        .get(..room.len())
        .filter(|start| fold(start) == fold(room))
        .and_then(|_| name[room.len()..].strip_prefix(' '))
        .map(str::trim)
        .filter(|rest| !rest.is_empty());
    let Some(rest) = rest else {
        return name.to_owned();
    };
    let mut letters = rest.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// Curseur d'une lampe dont l'intensité se règle.
pub fn dimmer(entity: &Entity) -> Option<Value> {
    let level = entity.level.filter(|_| entity.domain() == "light")?;
    let on = entity.state == "on";
    Some(
        json!({ "id": format!("do:set_brightness:{}", entity.id), "label": entity.name,
        "value": if on { level.clamp(0.0, 100.0) } else { 0.0 }, "unit": "%",
        "icon": if on { "lightbulb" } else { "lightbulb-off" }, "tint": "light",
        "toggle": format!("tap:{}", entity.id), "on": on }),
    )
}

/// Intensité, couleur et blanc d'une lampe allumée, un curseur à la fois.
///
/// Éteinte, elle ne garde que son intensité : la carte reste courte.
fn colors(entity: &Entity) -> Option<Vec<Value>> {
    if entity.state != "on" || entity.hue.is_none() && entity.white.is_none() {
        return None;
    }
    let mut dimmer = dimmer(entity)?;
    dimmer["color"] = json!(entity.color);
    // Même lampe, même icône : seul le réglage change.
    let slider = |action: &str, icon: &str, label: &str, range: Value| {
        let mut slider = dimmer.clone();
        slider["id"] = json!(format!("do:{action}:{}", entity.id));
        slider["tab"] = json!({ "icon": icon, "label": label });
        if let (Some(slider), Value::Object(range)) = (slider.as_object_mut(), range) {
            slider.extend(range);
        }
        slider
    };
    let mut sliders = vec![slider("set_brightness", "sun", tr("Intensité"), json!({}))];
    if let Some(hue) = entity.hue {
        let range = json!({ "value": hue.clamp(0.0, 360.0), "max": 360, "unit": "",
            "colors": RAINBOW });
        sliders.push(slider("set_hue", "palette", tr("Couleur"), range));
    }
    if let Some(white) = entity.white {
        let (low, high) = (white.warmest, white.coldest);
        let shades = (0..=6).map(|step| kelvin(low + (high - low) * f64::from(step) / 6.0));
        let range = json!({ "value": white.now.unwrap_or(f64::midpoint(low, high)).clamp(low, high),
            "min": low, "max": high, "step": (high - low).min(50.0),
            // Sans unité, l'écran n'écrit pas une valeur que la lampe n'a pas.
            "unit": if white.now.is_some() { "K" } else { "" },
            "colors": shades.collect::<Vec<_>>() });
        sliders.push(slider(
            "set_color_temperature",
            "thermometer-sun",
            tr("Blanc"),
            range,
        ));
    }
    Some(sliders)
}

/// Teintes de 0 à 360, de 60 en 60.
const RAINBOW: [&str; 7] = [
    "#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000",
];

/// Couleur approchée d'un blanc, par la formule de Tanner Helland, celle de Home Assistant.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "de 0 à 255, une fois borné"
)]
fn kelvin(kelvin: f64) -> String {
    let heat = kelvin / 100.0;
    let red = if heat <= 66.0 {
        255.0
    } else {
        329.698_727_446 * (heat - 60.0).powf(-0.133_204_759_2)
    };
    let green = if heat <= 66.0 {
        99.470_802_586_1 * heat.ln() - 161.119_568_166_1
    } else {
        288.122_169_528_3 * (heat - 60.0).powf(-0.075_514_849_2)
    };
    let blue = if heat >= 66.0 {
        255.0
    } else if heat <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (heat - 10.0).ln() - 305.044_792_730_7
    };
    let [red, green, blue] =
        [red, green, blue].map(|channel| channel.round().clamp(0.0, 255.0) as u8);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Mots de liaison de chaque langue, sans accent ; ceux de deux lettres sont déjà écartés.
const LINKS: [&str; 33] = [
    "les", "des", "aux", "dans", "sur", "the", "and", "for", "with", "los", "las", "del", "con",
    "para", "por", "una", "gli", "dei", "del", "della", "delle", "nel", "nella", "sul", "sulla",
    "per", "dos", "das", "com", "nos", "nas", "uma", "pela",
];

/// Cherche par nom, alias, appareil, pièce ou identifiant, sans tenir compte des accents ni de
/// la casse.
pub fn search<'a>(
    entities: impl Iterator<Item = &'a Entity>,
    rooms: &Rooms,
    query: &str,
) -> Vec<&'a Entity> {
    let query = fold(query);
    // Les mots de liaison empêcheraient « lampe du salon » de trouver « Lampe salon ».
    let words: Vec<&str> = query
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.len() > 2 && !LINKS.contains(word))
        .collect();
    let score = |entity: &Entity| {
        let text = fold(&rooms.words(entity));
        words
            .iter()
            .filter(|word| text.contains(word.trim_end_matches('s')))
            .count()
    };
    let mut scored: Vec<(usize, &Entity)> =
        entities.map(|entity| (score(entity), entity)).collect();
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
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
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
    fn lampes_et_lecteurs_se_reglent() {
        let lamp = |state: &str, attributes: Value| {
            Entity::parse(
                &json!({ "entity_id": "light.a", "state": state, "attributes": attributes }),
            )
            .unwrap()
        };
        let dim = json!({ "supported_color_modes": ["brightness"], "brightness": 102 });
        assert_eq!(dimmer(&lamp("on", dim)).unwrap()["value"], 40.0);
        let off = json!({ "supported_color_modes": ["color_temp"], "brightness": null });
        assert_eq!(dimmer(&lamp("off", off)).unwrap()["value"], 0.0);
        let simple = json!({ "supported_color_modes": ["onoff"] });
        assert_eq!(dimmer(&lamp("on", simple)), None);

        // Pause, volume, muet, précédent, suivant, arrêt et lecture.
        let features = 1 | 4 | 8 | 16 | 32 | 4096 | 16_384;
        let speaker = |state: &str| {
            Entity::parse(
                &json!({ "entity_id": "media_player.salon", "state": state, "attributes": {
                "friendly_name": "Salon", "media_title": "Gymnopédie", "volume_level": 0.35,
                "is_volume_muted": false, "supported_features": features } }),
            )
            .unwrap()
        };
        let card = commands::player(&speaker("playing")).unwrap();
        let icons: Vec<&str> = card["buttons"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|button| button["icon"].as_str())
            .collect();
        assert_eq!(icons, ["skip-back", "pause", "skip-forward", "volume-x"]);
        assert_eq!(card["sliders"][0]["value"], 35.0);
        assert_eq!(card["detail"], "Gymnopédie");
        // Éteint, il ne sait que s'allumer ; celui-ci ne le sait pas.
        assert_eq!(commands::player(&speaker("off")), None);
        let volume = service(&speaker("playing"), "set_volume", Some(20.0)).unwrap();
        assert_eq!(volume.path, "media_player/volume_set");
        assert_eq!(volume.body["volume_level"], 0.2);
        service(&speaker("playing"), "set_brightness", Some(20.0)).unwrap_err();
    }

    #[test]
    fn les_lampes_changent_de_couleur() {
        let lamp = |state: &str, modes: Value, more: Value| {
            let mut attributes = json!({ "supported_color_modes": modes, "brightness": 255 });
            attributes
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            Entity::parse(
                &json!({ "entity_id": "light.a", "state": state, "attributes": attributes }),
            )
            .unwrap()
        };
        let both = json!(["color_temp", "xy"]);
        let blue = json!({ "color_mode": "xy", "hs_color": [240.0, 100.0], "rgb_color": [0, 0, 255],
            "color_temp_kelvin": null, "min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 6535 });
        let blue = lamp("on", both.clone(), blue);
        let card = group(&blue, true);
        let sliders = card["sliders"].as_array().unwrap();
        let ids: Vec<&str> = sliders.iter().filter_map(|s| s["id"].as_str()).collect();
        assert_eq!(
            ids,
            [
                "do:set_brightness:light.a",
                "do:set_hue:light.a",
                "do:set_color_temperature:light.a"
            ]
        );
        assert_eq!(sliders[0]["color"], "#0000ff");
        assert_eq!(sliders[1]["value"], 240.0);
        // Elle montre une couleur : aucun blanc à annoncer.
        assert_eq!(sliders[2]["unit"], "");
        assert_eq!(sliders[2]["min"], 2202.0);
        assert!(
            sliders
                .iter()
                .all(|slider| slider["toggle"] == "tap:light.a")
        );

        let red = service(&blue, "set_hue", Some(0.0)).unwrap();
        assert_eq!(red.path, "light/turn_on");
        assert_eq!(red.body["hs_color"], json!([0.0, 100]));
        let warm = service(&blue, "set_color_temperature", Some(2700.0)).unwrap();
        assert_eq!(warm.body["color_temp_kelvin"], 2700.0);
        service(&blue, "set_color_temperature", Some(1000.0)).unwrap_err();

        // Éteinte, simple, ou en lecture seule : comme avant.
        let off = json!({ "hs_color": null, "rgb_color": null });
        let single = |entity: &Entity| group(entity, true)["sliders"].as_array().unwrap().len();
        assert_eq!(single(&lamp("off", both, off)), 1);
        let simple = lamp("on", json!(["brightness"]), json!({}));
        assert_eq!(single(&simple), 1);
        service(&simple, "set_hue", Some(0.0)).unwrap_err();
        assert_eq!(group(&blue, false)["sliders"], Value::Null);
        // Des blancs seulement.
        let white = lamp(
            "on",
            json!(["color_temp"]),
            json!({ "color_temp_kelvin": 4000 }),
        );
        assert_eq!(single(&white), 2);
        assert_eq!(group(&white, true)["sliders"][1]["unit"], "K");
        assert_eq!(kelvin(6600.0), "#ffffff");
        assert_eq!(kelvin(2000.0), "#ff890e");
    }

    #[test]
    fn thermostats_et_ventilateurs_se_reglent() {
        let climate = |state: &str, target: Value| {
            Entity::parse(
                &json!({ "entity_id": "climate.salon", "state": state, "attributes": {
                "hvac_modes": ["off", "heat", "cool"], "min_temp": 7, "max_temp": 30,
                "target_temp_step": 0.5, "current_temperature": 20.5, "temperature": target } }),
            )
            .unwrap()
        };
        let heating = climate("heat", json!(21));
        let card = thermostat(&heating).unwrap();
        assert_eq!(card["buttons"].as_array().unwrap().len(), 3);
        assert_eq!(card["buttons"][1]["on"], true);
        assert_eq!(card["sliders"][0]["max"], 30.0);
        // Éteint, il n'a pas de consigne, mais se rallume.
        let off = thermostat(&climate("off", Value::Null)).unwrap();
        assert_eq!(off["sliders"], json!([]));
        let cool = service(&heating, "mode_cool", None).unwrap();
        assert_eq!(cool.path, "climate/set_hvac_mode");
        assert_eq!(cool.body["hvac_mode"], "cool");
        // Un mode que l'appareil n'a pas.
        service(&heating, "mode_dry", None).unwrap_err();

        let ceiling = |step: f64| {
            Entity::parse(
                &json!({ "entity_id": "fan.a", "state": "on", "attributes": {
                "percentage": 66, "percentage_step": step } }),
            )
            .unwrap()
        };
        let three = ceiling(100.0 / 3.0);
        assert_eq!(fan(&three).unwrap()["value"], 2.0);
        assert_eq!(fan(&three).unwrap()["max"], 3.0);
        let slow = service(&three, "set_notch", Some(1.0)).unwrap();
        assert_eq!(slow.body["percentage"], 33.0);
        assert_eq!(fan(&ceiling(1.0)).unwrap()["max"], 100.0);
        // Une seule vitesse : un bouton suffit.
        assert_eq!(fan(&ceiling(100.0)), None);
    }

    #[test]
    fn chaque_etat_a_son_icone() {
        let look = |id: &str, state: &str, class: &str, unit: &str| {
            let entity = Entity::parse(&json!({ "entity_id": id, "state": state,
                "attributes": { "device_class": class, "unit_of_measurement": unit } }));
            group(&entity.unwrap(), false)
        };
        let low = look("sensor.b", "12", "battery", "%");
        assert_eq!(
            (&low["icon"], &low["level"]),
            (&json!("battery-low"), &json!(12.0))
        );
        let warm = look("sensor.t", "21.5", "temperature", "°C");
        assert_eq!(
            (&warm["value"], &warm["unit"]),
            (&json!("21,5"), &json!("°C"))
        );
        let door = look("binary_sensor.d", "on", "door", "");
        assert_eq!(
            (&door["icon"], &door["detail"]),
            (&json!("door-open"), &json!("ouvert"))
        );
        assert_eq!(look("lock.a", "unlocked", "", "")["tint"], "danger");
        assert_eq!(look("light.a", "unavailable", "", "")["icon"], "unplug");
        let lock = Entity::parse(&json!({ "entity_id": "lock.a", "state": "locked" })).unwrap();
        let button = &group(&lock, true)["buttons"][0];
        assert_eq!(
            (&button["icon"], &button["label"]),
            (&json!("lock"), &json!("Déverrouiller lock.a"))
        );
    }

    #[test]
    fn range_par_piece() {
        let mut rooms = Rooms::default();
        rooms.read("area", &json!([{ "area_id": "salon", "name": "Salon" }, { "area_id": "c", "name": "Cuisine" }]));
        rooms.read(
            "device",
            &json!([{ "id": "d1", "area_id": "c" }, { "id": "d2", "area_id": null }]),
        );
        rooms.read(
            "entity",
            &json!([{ "entity_id": "light.a", "area_id": "salon", "device_id": "d1" },
                { "entity_id": "light.b", "area_id": null, "device_id": "d1" },
                { "entity_id": "light.c", "area_id": null, "device_id": "d2" }]),
        );
        // La pièce choisie pour l'entité passe avant celle de son appareil.
        assert_eq!(rooms.of("light.a"), Some(("Salon", "salon")));
        assert_eq!(rooms.of("light.b"), Some(("Cuisine", "c")));
        assert_eq!(rooms.of("light.c"), None);
        assert_eq!(rooms.of("light.inconnue"), None);
        assert_eq!(short("Salon plafonnier", "Salon"), "Plafonnier");
        assert_eq!(short("Salon", "Salon"), "Salon");
        assert_eq!(short("Salonnette", "Salon"), "Salonnette");
    }

    #[test]
    fn arrondit_comme_home_assistant() {
        let mut display = Display::default();
        display.read(&json!([
            { "entity_id": "sensor.choisi", "hidden_by": null, "options":
                { "sensor": { "display_precision": 1, "suggested_display_precision": 3 } } },
            { "entity_id": "sensor.propose", "options":
                { "sensor": { "display_precision": null, "suggested_display_precision": 2 } } },
            { "entity_id": "sensor.entier", "options": { "sensor": { "display_precision": 0 } } },
            { "entity_id": "sensor.libre", "hidden_by": "user", "options": {} },
        ]));
        let shown = |id: &str, state: &str| {
            let entity = Entity::parse(&json!({ "entity_id": id, "state": state,
                "attributes": { "unit_of_measurement": "°C" } }));
            display.rounded(&entity.unwrap()).readable()
        };
        assert_eq!(shown("sensor.choisi", "21.25"), "21,3 °C");
        assert_eq!(shown("sensor.propose", "21.5"), "21,50 °C");
        assert_eq!(shown("sensor.entier", "-0.4"), "0 °C");
        assert_eq!(shown("sensor.libre", "21.4567"), "21,4567 °C");
        // Ce qui n'est pas un nombre reste tel quel.
        assert_eq!(shown("sensor.choisi", "nan"), "nan °C");
        assert!(display.is_hidden("sensor.libre") && !display.is_hidden("sensor.choisi"));
        // Un nouveau registre remplace l'ancien.
        display.read(&json!([]));
        assert!(!display.is_hidden("sensor.libre"));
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
            search(entities.values(), &Rooms::default(), query)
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

    #[test]
    fn parle_anglais() {
        crate::traductions::speak("en-CA");
        let sensor = json!({ "entity_id": "sensor.a", "state": "21.5",
            "attributes": { "unit_of_measurement": "°C" } });
        assert_eq!(Entity::parse(&sensor).unwrap().readable(), "21.5 °C");
        let lock = entity("lock.a", "Front door", "locked", "");
        assert_eq!(lock.state_text(), "locked");
        assert_eq!(
            service(&lock, "unlock", None).unwrap().label,
            "Unlock: Front door"
        );
        let entities: BTreeMap<_, _> = [(lock.id.clone(), lock)].into();
        assert_eq!(
            search(entities.values(), &Rooms::default(), "the front door").len(),
            1
        );
        crate::traductions::speak("es");
        assert_eq!(Entity::parse(&sensor).unwrap().readable(), "21,5 °C");
        // Une langue sans dossier s'affiche en français.
        crate::traductions::speak("de");
        assert_eq!(entities["lock.a"].state_text(), "verrouillé");
    }
}
