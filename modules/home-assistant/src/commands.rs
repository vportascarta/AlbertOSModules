//! Commandes reprises des cartes de Mushroom : volets, ventilateurs, humidificateurs,
//! aspirateurs, nombres, listes, mises à jour et alarmes.
//!
//! Une commande n'existe que si l'appareil l'annonce dans `supported_features`.

use serde_json::{Value, json};

use crate::home::{Entity, Service, reading, state_or, toggle, within};
use crate::traductions::tr;

/// Attributs lus ici. Les autres, comme l'avancement d'un morceau, changeraient la
/// tuile pour rien.
pub const SETTINGS: [&str; 21] = [
    "code_arm_required",
    "code_format",
    "current_humidity",
    "current_tilt_position",
    "direction",
    "humidity",
    "in_progress",
    "installed_version",
    "latest_version",
    "max",
    "max_humidity",
    "min",
    "min_humidity",
    "options",
    "oscillating",
    "repeat",
    "shuffle",
    "step",
    "target_humidity_step",
    "target_temp_high",
    "target_temp_low",
];

/// Choix proposés à l'écran pour une liste : au-delà, la carte ne se parcourt plus.
const MAX_CHOICES: usize = 60;

/// Modes d'armement : action, service, bit de `supported_features`, état et icône.
const ARMING: [(&str, &str, u64, &str, &str); 5] = [
    ("arm_home", "alarm_arm_home", 1, "armed_home", "house"),
    ("arm_away", "alarm_arm_away", 2, "armed_away", "log-out"),
    ("arm_night", "alarm_arm_night", 4, "armed_night", "moon"),
    (
        "arm_vacation",
        "alarm_arm_vacation",
        32,
        "armed_vacation",
        "plane",
    ),
    (
        "arm_custom",
        "alarm_arm_custom_bypass",
        16,
        "armed_custom_bypass",
        "shield",
    ),
];

/// Service, verbe et champs d'une action ; rien si l'appareil ne la connaît pas.
type Order = Option<(&'static str, &'static str, Value)>;

pub fn order(entity: &Entity, action: &str, value: Option<f64>) -> Result<Order, String> {
    let can = |bit: u64| entity.features & bit != 0;
    let simple = |name, verb| Some((name, verb, json!({})));
    Ok(match (entity.domain(), action) {
        ("cover", "set_position") if can(4) => {
            let position = within(value, 0.0, 100.0)?.round();
            let body = json!({ "position": position });
            Some(("set_cover_position", tr("Régler l'ouverture"), body))
        }
        ("cover", "set_tilt") if can(128) => {
            let body = json!({ "tilt_position": within(value, 0.0, 100.0)?.round() });
            Some(("set_cover_tilt_position", tr("Régler l'inclinaison"), body))
        }
        ("fan", "oscillate_on" | "oscillate_off") if can(2) => {
            let body = json!({ "oscillating": action == "oscillate_on" });
            Some(("oscillate", tr("Changer l'oscillation"), body))
        }
        ("fan", "forward" | "reverse") if can(4) => {
            let body = json!({ "direction": action });
            Some(("set_direction", tr("Changer le sens"), body))
        }
        ("humidifier", "set_humidity") => {
            let (low, high) = humidity_range(entity);
            let body = json!({ "humidity": within(value, low, high)?.round() });
            Some(("set_humidity", tr("Régler"), body))
        }
        ("climate", "set_low" | "set_high") => {
            let Some((low, high)) = targets(entity) else {
                return Ok(None);
            };
            let value = within(value, 5.0, 95.0)?;
            // Une consigne ne dépasse pas l'autre : Home Assistant refuserait.
            let (low, high) = if action == "set_low" {
                (value.min(high), high)
            } else {
                (low, value.max(low))
            };
            let body = json!({ "target_temp_low": low, "target_temp_high": high });
            Some(("set_temperature", tr("Régler"), body))
        }
        ("lock", "open") if can(1) => simple("open", tr("Ouvrir")),
        ("media_player", "shuffle_on" | "shuffle_off") if can(32_768) => {
            let body = json!({ "shuffle": action == "shuffle_on" });
            Some(("shuffle_set", tr("Changer la lecture aléatoire"), body))
        }
        ("media_player", "repeat_off" | "repeat_all" | "repeat_one") if can(262_144) => {
            let body = json!({ "repeat": action.trim_start_matches("repeat_") });
            Some(("repeat_set", tr("Changer la répétition"), body))
        }
        ("media_player", "volume_up") if can(1024) => simple("volume_up", tr("Monter le son")),
        ("media_player", "volume_down") if can(1024) => simple("volume_down", tr("Baisser le son")),
        ("vacuum", "start") if can(8192) => simple("start", tr("Démarrer")),
        ("vacuum", "pause") if can(4) => simple("pause", tr("Mettre en pause")),
        ("vacuum", "stop") if can(8) => simple("stop", tr("Arrêter")),
        ("vacuum", "return_to_base") if can(16) => {
            simple("return_to_base", tr("Renvoyer à sa base"))
        }
        ("vacuum", "locate") if can(512) => simple("locate", tr("Faire sonner")),
        ("vacuum", "clean_spot") if can(1024) => simple("clean_spot", tr("Nettoyer ici")),
        ("number" | "input_number", "set_value") => {
            let Some((low, high, _)) = bounds(entity) else {
                return Ok(None);
            };
            let body = json!({ "value": within(value, low, high)? });
            Some(("set_value", tr("Régler"), body))
        }
        ("update", "install") if can(1) => simple("install", tr("Installer la mise à jour")),
        ("update", "skip") => simple("skip", tr("Ignorer la mise à jour")),
        ("alarm_control_panel", "disarm") => {
            needs_no_code(entity, true)?;
            simple("alarm_disarm", tr("Désarmer"))
        }
        ("alarm_control_panel", _) => {
            let mode = ARMING.iter().find(|mode| mode.0 == action && can(mode.2));
            let Some((_, name, ..)) = mode else {
                return Ok(None);
            };
            needs_no_code(entity, false)?;
            simple(name, arming(action))
        }
        _ => None,
    })
}

/// Choisit une option d'une liste, parmi celles qu'elle annonce.
pub fn choose(entity: &Entity, option: &str) -> Result<Service, String> {
    let mut known = options(entity);
    if !known.any(|known| known == option) {
        let list: Vec<&str> = options(entity).take(MAX_CHOICES).collect();
        return Err(format!("{}{}", tr("options possibles : "), list.join(", ")));
    }
    Ok(Service {
        path: format!("{}/select_option", entity.domain()),
        body: json!({ "entity_id": entity.id, "option": option }),
        label: format!("{} « {option} »{}{}", tr("Choisir"), tr(" : "), entity.name),
    })
}

/// Options d'une liste ; aucune pour un autre appareil.
fn options(entity: &Entity) -> impl Iterator<Item = &str> {
    let list = entity.settings["options"].as_array();
    list.filter(|_| matches!(entity.domain(), "select" | "input_select"))
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// Carte où choisir une option, à toucher ou à annuler.
pub fn choices(entity: &Entity) -> Value {
    let mut actions: Vec<Value> = options(entity)
        .take(MAX_CHOICES)
        .map(|option| {
            json!({ "id": format!("pick:{}={option}", entity.id), "label": option,
                "tone": if option == entity.state { "good" } else { "neutral" } })
        })
        .collect();
    actions.push(json!({ "id": "cancel:choice", "label": tr("Annuler") }));
    json!({ "type": "actions", "id": "choice", "title": entity.name, "actions": actions })
}

/// Un code tapé ici passerait par le journal de l'appareil : il reste dans Home Assistant.
fn needs_no_code(entity: &Entity, disarm: bool) -> Result<(), String> {
    let coded = entity.settings["code_format"].is_string()
        && (disarm || entity.settings["code_arm_required"] != false);
    if coded {
        return Err(tr("cette alarme demande un code : utilise Home Assistant").to_owned());
    }
    Ok(())
}

fn humidity_range(entity: &Entity) -> (f64, f64) {
    let number = |name: &str| entity.settings[name].as_f64();
    let low = number("min_humidity").unwrap_or(0.0);
    let high = number("max_humidity").unwrap_or(100.0);
    if low < high {
        (low, high)
    } else {
        (0.0, 100.0)
    }
}

/// Consignes basse et haute d'un thermostat qui chauffe et refroidit.
fn targets(entity: &Entity) -> Option<(f64, f64)> {
    let number = |name: &str| entity.settings[name].as_f64();
    number("target_temp_low")
        .zip(number("target_temp_high"))
        .filter(|_| entity.features & 2 != 0 && entity.level.is_none())
}

/// Minimum, maximum et pas d'un nombre.
fn bounds(entity: &Entity) -> Option<(f64, f64, f64)> {
    let number = |name: &str| entity.settings[name].as_f64();
    let (low, high) = number("min").zip(number("max"))?;
    let step = number("step").unwrap_or(1.0);
    (low < high && step > 0.0 && step <= high - low).then_some((low, high, step))
}

fn button(entity: &Entity, action: &str, icon: &str, label: &str, on: bool) -> Value {
    json!({ "id": format!("do:{action}:{}", entity.id), "icon": icon, "label": label, "on": on })
}

/// Curseurs des deux consignes d'un thermostat, dans ses limites.
pub fn target_sliders(entity: &Entity) -> Vec<Value> {
    let Some(((low, high), (min, max, step))) = targets(entity).zip(entity.range) else {
        return Vec::new();
    };
    let slider = |action: &str, label: &str, value: f64, tint: &str| {
        json!({ "id": format!("do:{action}:{}", entity.id), "label": label,
            "value": value.clamp(min, max), "min": min, "max": max, "step": step,
            "unit": "°", "icon": "thermometer", "tint": tint })
    };
    vec![
        slider("set_low", tr("Chauffer sous"), low, "heat"),
        slider("set_high", tr("Refroidir au-dessus de"), high, "cool"),
    ]
}

/// Commandes à montrer sous un appareil dont le bouton de marche reste près du nom.
pub fn below(entity: &Entity) -> Option<Value> {
    let buttons = match entity.domain() {
        "fan" => fan_buttons(entity),
        "lock" if entity.features & 1 != 0 && entity.state == "unlocked" => {
            let label = format!("{} {}", tr("Ouvrir"), entity.name);
            vec![button(entity, "open", "door-open", &label, false)]
        }
        _ => Vec::new(),
    };
    (!buttons.is_empty()).then(|| json!({ "buttons": buttons }))
}

/// Oscillation et sens d'un ventilateur en marche : à l'arrêt, ils ne feraient rien de
/// visible, et un seul grand bouton passerait pour celui de marche.
fn fan_buttons(entity: &Entity) -> Vec<Value> {
    let mut buttons = Vec::new();
    if entity.state != "on" {
        return buttons;
    }
    if entity.features & 2 != 0 {
        let on = entity.settings["oscillating"] == true;
        let action = if on { "oscillate_off" } else { "oscillate_on" };
        buttons.push(button(
            entity,
            action,
            "move-horizontal",
            tr("Oscillation"),
            on,
        ));
    }
    if entity.features & 4 != 0 {
        let reverse = entity.settings["direction"] == "reverse";
        let (action, icon) = if reverse {
            ("forward", "rotate-ccw")
        } else {
            ("reverse", "rotate-cw")
        };
        buttons.push(button(entity, action, icon, tr("Changer le sens"), false));
    }
    buttons
}

/// Commandes d'un lecteur, selon ce qu'il sait faire et ce qu'il fait.
pub fn player(entity: &Entity) -> Option<Value> {
    if entity.domain() != "media_player" {
        return None;
    }
    let can = |bit: u64| entity.features & bit != 0;
    let asleep = matches!(entity.state.as_str(), "off" | "standby");
    let playing = matches!(entity.state.as_str(), "playing" | "buffering");
    let started = playing || entity.state == "paused";
    // Sans curseur, le son se règle par pas.
    let steps = !can(4) && can(1024);
    let mut buttons = Vec::new();
    let mut add = |action: &str, icon: &str, label: &str, on: bool| {
        buttons.push(button(entity, action, icon, label, on));
    };
    if asleep {
        if can(128) {
            add("turn_on", "power", tr("Allumer"), false);
        }
    } else {
        if can(256) {
            add("turn_off", "power", tr("Éteindre"), false);
        }
        // Huit boutons au plus sur une ligne : ceux du son passent avant.
        if can(32_768) && started && !steps {
            let on = entity.settings["shuffle"] == true;
            let action = if on { "shuffle_off" } else { "shuffle_on" };
            add(action, "shuffle", tr("Lecture aléatoire"), on);
        }
        if can(16) {
            add("previous", "skip-back", tr("Précédent"), false);
        }
        if playing && can(1) {
            add("pause", "pause", tr("Mettre en pause"), true);
        } else if playing && can(4096) {
            add("stop", "square", tr("Arrêter"), true);
        } else if !playing && can(16_384) {
            add("play", "play", tr("Lire"), false);
        }
        if can(32) {
            add("next", "skip-forward", tr("Suivant"), false);
        }
        if can(262_144) && started {
            let (action, icon, on) = match entity.settings["repeat"].as_str() {
                Some("all") => ("repeat_one", "repeat", true),
                Some("one") => ("repeat_off", "repeat-1", true),
                _ => ("repeat_all", "repeat", false),
            };
            add(action, icon, tr("Répétition"), on);
        }
        if can(8) {
            let (action, label) = if entity.muted {
                ("unmute", tr("Remettre le son"))
            } else {
                ("mute", tr("Couper le son"))
            };
            add(action, "volume-x", label, entity.muted);
        }
        if steps {
            add("volume_down", "volume-1", tr("Baisser le son"), false);
            add("volume_up", "volume-2", tr("Monter le son"), false);
        }
    }
    let volume = entity.level.filter(|_| can(4) && !asleep).map(|level| {
        json!({ "id": format!("do:set_volume:{}", entity.id), "label": "Volume",
                "value": level.clamp(0.0, 100.0), "unit": "%", "icon": "volume-2" })
    });
    if buttons.is_empty() && volume.is_none() {
        return None;
    }
    Some(json!({ "title": entity.name, "detail": state_or(entity),
        "icon": if entity.class == "tv" { "tv" } else { "speaker" }, "on": playing,
        "buttons": buttons, "sliders": volume.into_iter().collect::<Vec<_>>() }))
}

/// Volet : ouvrir, arrêter, fermer, et l'ouverture ou l'inclinaison exactes.
pub fn cover(entity: &Entity) -> Value {
    let can = |bit: u64| entity.features & bit != 0;
    let mut group = reading(entity);
    let buttons = [
        (1, "open", "arrow-up", tr("Ouvrir")),
        (8, "stop", "square", tr("Arrêter")),
        (2, "close", "arrow-down", tr("Fermer")),
    ];
    let buttons = buttons.into_iter().filter(|(bit, ..)| can(*bit));
    let buttons =
        buttons.map(|(_, action, icon, label)| button(entity, action, icon, label, false));
    group["buttons"] = buttons.collect();
    let slider = |action: &str, icon: &str, label: &str, value: f64| {
        json!({ "id": format!("do:{action}:{}", entity.id), "label": label,
            "value": value.clamp(0.0, 100.0), "unit": "%", "icon": icon,
            "tab": { "icon": icon, "label": label } })
    };
    let mut sliders = Vec::new();
    if let Some(position) = entity.measure.filter(|_| can(4)) {
        // Le curseur montre déjà l'ouverture.
        group["level"] = Value::Null;
        sliders.push(slider("set_position", "blinds", tr("Ouverture"), position));
    }
    let tilt = entity.settings["current_tilt_position"].as_f64();
    if let Some(tilt) = tilt.filter(|_| can(128)) {
        sliders.push(slider("set_tilt", "rotate-3d", tr("Inclinaison"), tilt));
    }
    group["sliders"] = json!(sliders);
    group
}

fn vacuum_buttons(entity: &Entity) -> Vec<Value> {
    let can = |bit: u64| entity.features & bit != 0;
    let cleaning = entity.state == "cleaning";
    let mut buttons = Vec::new();
    if cleaning && can(4) {
        buttons.push(button(
            entity,
            "pause",
            "pause",
            tr("Mettre en pause"),
            true,
        ));
    } else if can(8192) {
        buttons.push(button(entity, "start", "play", tr("Démarrer"), cleaning));
    }
    let others = [
        (8, "stop", "square", tr("Arrêter")),
        (16, "return_to_base", "house", tr("Renvoyer à sa base")),
        (1024, "clean_spot", "target", tr("Nettoyer ici")),
        (512, "locate", "map-pin", tr("Faire sonner")),
    ];
    let others = others.into_iter().filter(|(bit, ..)| can(*bit));
    buttons
        .extend(others.map(|(_, action, icon, label)| button(entity, action, icon, label, false)));
    buttons
}

/// Vrai pendant une installation ; certains appareils donnent un pourcentage.
fn is_installing(entity: &Entity) -> bool {
    let progress = &entity.settings["in_progress"];
    progress.is_number() || *progress == true
}

fn update_detail(entity: &Entity) -> Option<String> {
    if is_installing(entity) {
        return Some(tr("installation en cours").to_owned());
    }
    let version = |name: &str| entity.settings[name].as_str();
    let (old, new) = version("installed_version").zip(version("latest_version"))?;
    (entity.state == "on").then(|| format!("{old} → {new}"))
}

fn update_buttons(entity: &Entity) -> Vec<Value> {
    let mut buttons = Vec::new();
    if entity.state != "on" || is_installing(entity) {
        return buttons;
    }
    if entity.features & 1 != 0 {
        let label = tr("Installer la mise à jour");
        buttons.push(button(entity, "install", "download", label, false));
    }
    let label = tr("Ignorer la mise à jour");
    buttons.push(button(entity, "skip", "skip-forward", label, false));
    buttons
}

fn alarm_buttons(entity: &Entity) -> Vec<Value> {
    let mut buttons = Vec::new();
    if needs_no_code(entity, false).is_ok() {
        let modes = ARMING.iter().filter(|mode| entity.features & mode.2 != 0);
        buttons.extend(modes.map(|(action, _, _, state, icon)| {
            button(entity, action, icon, arming(action), entity.state == *state)
        }));
    }
    if entity.state != "disarmed" && needs_no_code(entity, true).is_ok() {
        buttons.push(button(
            entity,
            "disarm",
            "shield-off",
            tr("Désarmer"),
            false,
        ));
    }
    buttons
}

/// Carte des autres appareils ; rien si celui-ci n'a pas de commande particulière.
pub fn group(entity: &Entity) -> Option<Value> {
    let mut group = match entity.domain() {
        "humidifier" => {
            let mut group = toggle(entity, "toggle");
            if let Some(now) = entity.settings["current_humidity"].as_f64() {
                group["value"] = json!(now.round().to_string());
                group["unit"] = json!("%");
            }
            let (low, high) = humidity_range(entity);
            let step = entity.settings["target_humidity_step"].as_f64();
            let step = step.filter(|step| *step > 0.0 && *step <= high - low);
            if let Some(target) = entity.settings["humidity"].as_f64() {
                group["sliders"] = json!([{ "id": format!("do:set_humidity:{}", entity.id),
                    "label": tr("Consigne"), "value": target.clamp(low, high), "min": low,
                    "max": high, "step": step.unwrap_or(1.0), "unit": "%", "icon": "droplets",
                    "tint": "cool" }]);
            }
            return Some(group);
        }
        "number" | "input_number" => {
            let (low, high, step) = bounds(entity)?;
            let value: f64 = entity.state.parse().ok()?;
            let value = Some(value).filter(|value| (low..=high).contains(value))?;
            return Some(
                json!({ "sliders": [{ "id": format!("do:set_value:{}", entity.id),
                "label": entity.name, "value": value, "min": low, "max": high, "step": step,
                "unit": entity.unit, "icon": "sliders-horizontal" }] }),
            );
        }
        "vacuum" | "update" | "alarm_control_panel" | "select" | "input_select" => reading(entity),
        _ => return None,
    };
    let mut buttons: Vec<Value> = group["buttons"].as_array().cloned().unwrap_or_default();
    match entity.domain() {
        "vacuum" => buttons.extend(vacuum_buttons(entity)),
        "update" => {
            if let Some(detail) = update_detail(entity) {
                group["detail"] = json!(detail);
            }
            buttons.extend(update_buttons(entity));
        }
        "alarm_control_panel" => buttons.extend(alarm_buttons(entity)),
        _ => {
            options(entity).next()?;
            let label = format!("{}{}{}", tr("Choisir"), tr(" : "), entity.name);
            buttons.push(
                json!({ "id": format!("choose:{}", entity.id), "icon": "list",
                "label": label }),
            );
        }
    }
    group["buttons"] = json!(buttons);
    Some(group)
}

/// Ce que fait un mode d'armement, pour le bouton et sa confirmation.
fn arming(action: &str) -> &'static str {
    match action {
        "arm_home" => tr("Armer en restant"),
        "arm_away" => tr("Armer en partant"),
        "arm_night" => tr("Armer pour la nuit"),
        "arm_vacation" => tr("Armer pour les vacances"),
        _ => tr("Armer, réglage personnel"),
    }
}

/// État d'une alarme, en toutes lettres.
pub fn alarm(state: &str) -> &str {
    match state {
        "disarmed" => tr("désarmée"),
        "armed_home" => tr("armée, présent"),
        "armed_away" => tr("armée, absent"),
        "armed_night" => tr("armée pour la nuit"),
        "armed_vacation" => tr("armée pour les vacances"),
        "armed_custom_bypass" => tr("armée, réglage personnel"),
        "pending" | "arming" => tr("délai en cours"),
        "disarming" => tr("désarmement en cours"),
        "triggered" => tr("alerte"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home;

    fn entity(id: &str, state: &str, attributes: Value) -> Entity {
        Entity::parse(&json!({ "entity_id": id, "state": state, "attributes": attributes }))
            .unwrap()
    }

    /// Actions des boutons d'une carte, dans l'ordre.
    fn actions(card: &Value) -> Vec<&str> {
        let buttons = card["buttons"].as_array().into_iter().flatten();
        buttons
            .filter_map(|button| button["id"].as_str()?.split(':').nth(1))
            .collect()
    }

    fn body(entity: &Entity, action: &str, value: Option<f64>) -> (String, Value) {
        let service = home::service(entity, action, value).unwrap();
        (service.path, service.body)
    }

    /// Les bits de `supported_features` n'ont pas le même sens d'un domaine à l'autre : une
    /// lampe à effets recevait le bouton « sens » d'un ventilateur.
    #[test]
    fn chaque_commande_montree_est_acceptee() {
        let attributes = |features: u64| {
            json!({ "supported_features": features, "supported_color_modes": ["color_temp", "hs"],
                "brightness": 120, "percentage": 50, "percentage_step": 25, "volume_level": 0.5,
                "current_position": 40, "current_tilt_position": 40, "humidity": 45,
                "target_temp_low": 19, "target_temp_high": 24, "min_temp": 7, "max_temp": 30,
                "hvac_modes": ["off", "heat"], "min": 0, "max": 10, "options": ["a"] })
        };
        let domains = [
            "light",
            "switch",
            "fan",
            "input_boolean",
            "humidifier",
            "climate",
            "media_player",
            "cover",
            "lock",
            "vacuum",
            "number",
            "input_number",
            "select",
            "input_select",
            "update",
            "alarm_control_panel",
            "scene",
            "script",
            "button",
            "sensor",
            "binary_sensor",
            "weather",
        ];
        let states = [
            "on",
            "off",
            "5",
            "a",
            "open",
            "closed",
            "locked",
            "unlocked",
            "playing",
            "paused",
            "cleaning",
            "docked",
            "armed_home",
            "disarmed",
            "heat",
        ];
        let mut seen = 0;
        for (domain, state) in domains.iter().flat_map(|d| states.map(|state| (d, state))) {
            // Chaque bit seul, puis tous ensemble.
            for features in (0..21).map(|bit| 1 << bit).chain([0, (1 << 21) - 1]) {
                let entity = entity(&format!("{domain}.x"), state, attributes(features));
                let cards = [Some(home::group(&entity, true)), below(&entity)];
                for card in cards.iter().flatten() {
                    let list = |key: &str| card[key].as_array().cloned().unwrap_or_default();
                    for control in list("buttons").iter().chain(&list("sliders")) {
                        let id = control["id"].as_str().unwrap();
                        let toggle = control["toggle"].as_str();
                        for id in [Some(id), toggle].into_iter().flatten() {
                            let action = match id.split(':').collect::<Vec<_>>()[..] {
                                ["tap", _] => home::tap(&entity).unwrap(),
                                ["do", action, _] => action,
                                ["choose", _] => continue,
                                _ => panic!("{id}"),
                            };
                            let value = control["value"].as_f64();
                            let sent = home::service(&entity, action, value);
                            assert!(sent.is_ok(), "{id}, {state}, {features} : {sent:?}");
                            seen += 1;
                        }
                    }
                }
            }
        }
        assert!(seen > 1000, "{seen}");
    }

    #[test]
    fn volets_et_ventilateurs() {
        let blind = entity(
            "cover.a",
            "open",
            json!({ "supported_features": 1 | 2 | 4 | 8 | 128,
                "current_position": 40, "current_tilt_position": 70 }),
        );
        let card = home::group(&blind, true);
        assert_eq!(actions(&card), ["open", "stop", "close"]);
        assert_eq!(card["sliders"][0]["value"], 40.0);
        assert_eq!(card["sliders"][1]["value"], 70.0);
        assert_eq!(card["level"], Value::Null);
        let (path, sent) = body(&blind, "set_tilt", Some(30.0));
        assert_eq!(path, "cover/set_cover_tilt_position");
        assert_eq!(sent["tilt_position"], 30.0);
        // Sans position annoncée, ni curseur ni commande.
        let simple = entity("cover.b", "open", json!({ "supported_features": 3 }));
        let card = home::group(&simple, true);
        assert_eq!(actions(&card), ["open", "close"]);
        assert_eq!(card["sliders"], json!([]));
        home::service(&simple, "set_position", Some(30.0)).unwrap_err();

        let settings = json!({ "supported_features": 1 | 2 | 4, "percentage": 50,
            "percentage_step": 25, "oscillating": true, "direction": "forward" });
        let fan = entity("fan.a", "on", settings);
        let card = home::group(&fan, true);
        assert_eq!(card["sliders"][0]["value"], 2.0);
        assert_eq!(card["sliders"][0]["toggle"], "tap:fan.a");
        let more = below(&fan).unwrap();
        assert_eq!(actions(&more), ["oscillate_off", "reverse"]);
        assert_eq!(body(&fan, "oscillate_off", None).1["oscillating"], false);
        // Une seule vitesse : le bouton de marche reste seul près du nom.
        let single = |state| entity("fan.b", state, json!({ "supported_features": 4 }));
        for state in ["on", "off"] {
            let card = home::group(&single(state), true);
            assert_eq!(card["buttons"].as_array().unwrap().len(), 1);
            assert_eq!(card["buttons"][0]["id"], "tap:fan.b");
        }
        assert_eq!(actions(&below(&single("on")).unwrap()), ["reverse"]);
        assert_eq!(below(&single("off")), None);
    }

    #[test]
    fn humidite_et_consignes_doubles() {
        let settings = json!({ "humidity": 45, "min_humidity": 30, "max_humidity": 80,
            "current_humidity": 38.6 });
        let damp = entity("humidifier.a", "on", settings);
        let card = home::group(&damp, true);
        assert_eq!(
            (&card["value"], &card["sliders"][0]["min"]),
            (&json!("39"), &json!(30.0))
        );
        assert_eq!(body(&damp, "set_humidity", Some(50.0)).1["humidity"], 50.0);
        home::service(&damp, "set_humidity", Some(10.0)).unwrap_err();
        assert_eq!(home::tap(&damp), Some("toggle"));

        let settings = json!({ "supported_features": 2, "min_temp": 7, "max_temp": 30,
            "target_temp_low": 19, "target_temp_high": 24, "temperature": null });
        let both = entity("climate.a", "heat_cool", settings);
        let card = home::group(&both, true);
        assert_eq!(card["sliders"].as_array().unwrap().len(), 2);
        let sent = body(&both, "set_low", Some(26.0)).1;
        assert_eq!(sent["target_temp_low"], 24.0);
        assert_eq!(sent["target_temp_high"], 24.0);
    }

    #[test]
    fn aspirateurs_nombres_et_mises_a_jour() {
        let features = 4 | 8 | 16 | 512 | 8192;
        let vacuum = |state| entity("vacuum.a", state, json!({ "supported_features": features }));
        let card = home::group(&vacuum("docked"), true);
        assert_eq!(
            actions(&card),
            ["start", "stop", "return_to_base", "locate"]
        );
        assert_eq!(actions(&home::group(&vacuum("cleaning"), true))[0], "pause");
        home::service(&vacuum("docked"), "clean_spot", None).unwrap_err();

        let settings = json!({ "min": 0, "max": 10, "step": 0.5, "unit_of_measurement": "min" });
        let number = entity("input_number.a", "2.5", settings);
        assert_eq!(home::group(&number, true)["sliders"][0]["value"], 2.5);
        assert_eq!(
            body(&number, "set_value", Some(3.0)).0,
            "input_number/set_value"
        );
        home::service(&number, "set_value", Some(11.0)).unwrap_err();
        // Hors de ses limites, il se lit sans se régler : l'écran refuserait la carte.
        let odd = entity("number.b", "50", json!({ "min": 0, "max": 10 }));
        assert_eq!(home::group(&odd, true)["value"], "50");

        let update = |busy: Value| {
            let settings = json!({ "supported_features": 1, "installed_version": "1.2",
                "latest_version": "1.3", "in_progress": busy });
            entity("update.a", "on", settings)
        };
        let card = home::group(&update(json!(false)), true);
        assert_eq!(card["detail"], "1.2 → 1.3");
        assert_eq!(actions(&card), ["install", "skip"]);
        assert!(actions(&home::group(&update(json!(true)), true)).is_empty());
        assert!(home::Rules::default().is_sensitive(&update(json!(false))));
    }

    #[test]
    fn une_liste_se_choisit_sur_une_carte() {
        let settings = json!({ "options": ["Éco", "Confort"] });
        let list = entity("select.mode", "Éco", settings);
        let card = home::group(&list, true);
        assert_eq!(card["buttons"][0]["id"], "choose:select.mode");
        let picks = choices(&list);
        assert_eq!(picks["actions"][1]["id"], "pick:select.mode=Confort");
        assert_eq!(picks["actions"][2]["id"], "cancel:choice");
        let service = choose(&list, "Confort").unwrap();
        assert_eq!(service.path, "select/select_option");
        assert_eq!(service.body["option"], "Confort");
        assert!(choose(&list, "Turbo").unwrap_err().contains("Éco, Confort"));
        choose(&entity("light.a", "on", json!({ "options": ["x"] })), "x").unwrap_err();
    }

    #[test]
    fn une_alarme_a_code_ne_se_commande_pas_ici() {
        let alarm = |state, code: Value, arming: bool| {
            let settings = json!({ "supported_features": 1 | 2, "code_format": code,
                "code_arm_required": arming });
            entity("alarm_control_panel.a", state, settings)
        };
        let free = alarm("armed_home", Value::Null, false);
        let card = home::group(&free, true);
        assert_eq!(actions(&card), ["arm_home", "arm_away", "disarm"]);
        assert_eq!(card["buttons"][0]["on"], true);
        let (path, _) = body(&free, "arm_away", None);
        assert_eq!(path, "alarm_control_panel/alarm_arm_away");
        assert!(home::Rules::default().is_sensitive(&free));
        // Un code pour désarmer seulement.
        let half = alarm("armed_home", json!("number"), false);
        assert_eq!(actions(&home::group(&half, true)), ["arm_home", "arm_away"]);
        home::service(&half, "disarm", None).unwrap_err();
        let coded = alarm("disarmed", json!("number"), true);
        assert!(actions(&home::group(&coded, true)).is_empty());
        home::service(&coded, "arm_home", None).unwrap_err();
    }

    #[test]
    fn lecteurs_et_serrures() {
        let features = 1 | 8 | 16 | 32 | 256 | 1024 | 4096 | 16_384 | 32_768 | 262_144;
        let settings = |features: u64| json!({ "supported_features": features, "repeat": "all" });
        let stepped = entity("media_player.a", "playing", settings(features));
        let card = home::group(&stepped, true);
        assert_eq!(
            actions(&card),
            [
                "turn_off",
                "previous",
                "pause",
                "next",
                "repeat_one",
                "mute",
                "volume_down",
                "volume_up"
            ]
        );
        let sliding = entity("media_player.a", "playing", settings(features | 4));
        assert!(actions(&home::group(&sliding, true)).contains(&"shuffle_on"));
        assert_eq!(body(&sliding, "repeat_one", None).1["repeat"], "one");

        let lock = |state| entity("lock.a", state, json!({ "supported_features": 1 }));
        let card = home::group(&lock("unlocked"), true);
        assert_eq!(card["buttons"][0]["id"], "tap:lock.a");
        let more = below(&lock("unlocked")).unwrap();
        assert_eq!(more["buttons"][0]["id"], "do:open:lock.a");
        assert_eq!(body(&lock("unlocked"), "open", None).0, "lock/open");
        assert_eq!(
            home::group(&lock("locked"), true)["buttons"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
}
