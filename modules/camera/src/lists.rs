//! Caméras réglées dans la page d'administration. Vérifier interroge la caméra ; le
//! formulaire montre ensuite seulement ce qu'elle sait faire.

use serde_json::{Value, json};

use crate::bindings::albertos::module::media;
use crate::bindings::exports::albertos::module::guest::Reply;
use crate::onvif::{self, Found, Kind, Stream};
use crate::soap::Account;
use crate::traductions::{all, tr};
use crate::{MAX_CAMERAS, fill, origin, store};

/// Choix d'une image fixe donnée par la caméra, au lieu d'un flux.
pub const FIXED: &str = "still";

pub fn describe() -> Value {
    json!({
        "name": "cameras",
        "title": all("Tes caméras"),
        "hint": all("Quatre au plus, par ONVIF. Vérifie une caméra pour voir ce qu'elle permet de régler."),
        "fields": [
            { "key": "name", "label": all("Nom"), "required": true, "hint": all("Court, comme « Cour » : c'est lui que tu diras.") },
            { "key": "url", "label": all("Adresse"), "kind": "url", "required": true, "for": ["http", "media"], "ports": "all",
              "hint": all("Avec le port ONVIF, comme http://192.168.1.49:2020. Beaucoup de caméras prennent 80, les Tapo 2020.") },
            { "key": "user", "label": all("Compte de la caméra"), "hint": all("Celui de la caméra ou d'ONVIF, souvent à créer dans son application. Ce n'est pas ton compte chez la marque.") },
            { "key": "password", "label": all("Mot de passe"), "kind": "secret" },
        ],
    })
}

/// Nom d'une sorte d'événement.
pub fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::Motion => tr("Mouvement"),
        Kind::Person => tr("Personne"),
        Kind::Vehicle => tr("Véhicule"),
        Kind::Intrusion => tr("Intrusion"),
        Kind::Line => tr("Ligne franchie"),
        Kind::Tamper => tr("Caméra déplacée ou masquée"),
        Kind::Bell => tr("Sonnette"),
    }
}

fn answer(value: &Value) -> Reply {
    Reply {
        summary: value.to_string(),
        widgets: String::new(),
        images: Vec::new(),
    }
}

fn text<'a>(values: &'a Value, key: &str) -> &'a str {
    values[key].as_str().unwrap_or_default().trim()
}

fn option(value: &str, label: &str) -> Value {
    json!({ "value": value, "label": label })
}

/// Réglages que cette caméra permet, et leur valeur de départ.
fn choices(found: &Found) -> (Vec<Value>, Value) {
    let mut fields = Vec::new();
    let mut start = json!({});
    let mut add = |field: Value, value: Value| {
        start[field["key"].as_str().unwrap_or_default()] = value;
        fields.push(field);
    };
    let every = |minutes: &str| fill(tr("Toutes les {n} minutes"), &[("n", minutes)]);
    add(
        json!({ "key": "tile", "label": tr("Image sur la page de repos"), "kind": "choice", "options": [
            option("60", tr("Chaque minute")), option("120", &every("2")), option("300", &every("5")),
            option("900", &every("15")), option("0", tr("Aucune image")),
        ] }),
        json!("60"),
    );
    let mut images: Vec<Value> = found
        .streams
        .iter()
        .map(|stream| option(&stream.token, &onvif::label(stream)))
        .collect();
    if !found.still.is_empty() {
        images.insert(0, option(FIXED, tr("Image fixe de la caméra")));
    }
    let image = if found.still.is_empty() {
        lightest(found)
    } else {
        FIXED
    };
    if images.len() > 1 {
        add(
            json!({ "key": "image", "label": tr("D'où vient l'image"), "kind": "choice", "options": images }),
            json!(image),
        );
    }
    if found.streams.len() > 1 {
        let live: Vec<Value> = found
            .streams
            .iter()
            .map(|stream| option(&stream.token, &onvif::label(stream)))
            .collect();
        add(
            json!({ "key": "live", "label": tr("Flux du direct"), "kind": "choice", "options": live }),
            json!(best(found)),
        );
    }
    if !found.kinds.is_empty() {
        let kinds: Vec<Value> = found
            .kinds
            .iter()
            .map(|kind| option(kind.name(), title(*kind)))
            .collect();
        add(
            json!({ "key": "alerts", "label": tr("Me prévenir"), "kind": "many", "options": kinds,
                "hint": tr("La caméra annonce ces sortes. Certaines demandent aussi d'être activées dans son application.") }),
            json!([]),
        );
        let each = |minutes: &str| fill(tr("{n} minutes"), &[("n", minutes)]);
        add(
            json!({ "key": "pause", "label": tr("Entre deux alertes, au moins"), "kind": "choice", "options": [
                option("30", tr("30 secondes")), option("120", &each("2")), option("300", &each("5")), option("900", &each("15")),
            ] }),
            json!("120"),
        );
    }
    (fields, start)
}

/// Flux le plus simple à lire pour une image : du JPEG, sinon le plus petit.
fn lightest(found: &Found) -> &str {
    let weight = |stream: &&Stream| (stream.codec != "JPEG", stream.width * stream.height);
    let stream = found.streams.iter().min_by_key(weight);
    stream.map_or("", |stream| &stream.token)
}

/// Flux à regarder : le plus grand, en H.264 si possible, jusqu'en 1080p.
fn best(found: &Found) -> &str {
    let value = |stream: &&Stream| {
        let size = stream.width * stream.height;
        (size <= 1_920 * 1_080, stream.codec == "H264", size)
    };
    let stream = found.streams.iter().max_by_key(value);
    stream.map_or("", |stream| &stream.token)
}

/// Contrôle ce qui ne dépend pas de la caméra ; rend son numéro et son adresse complète.
fn read(args: &Value) -> Result<(Option<i64>, String), String> {
    let gone = |_| tr("cette caméra n'existe plus").to_owned();
    let id = args["id"]
        .as_str()
        .map(str::parse)
        .transpose()
        .map_err(gone)?;
    let name = text(&args["values"], "name");
    if name.is_empty() || name.chars().count() > 40 {
        return Err(tr("donne un nom court à cette caméra").to_owned());
    }
    let cameras = store::cameras()?;
    if id.is_none() && cameras.len() >= MAX_CAMERAS {
        return Err(tr("quatre caméras au plus : retires-en une").to_owned());
    }
    let same = |(other, content): &(i64, Value)| {
        Some(*other) != id && text(&content["values"], "name").to_lowercase() == name.to_lowercase()
    };
    if cameras.iter().any(same) {
        return Err(fill(
            tr("une autre caméra s'appelle déjà « {name} »"),
            &[("name", name)],
        ));
    }
    Ok((id, onvif::complete(text(&args["values"], "url"))?))
}

/// Interroge la caméra, en prend une image, et rend les réglages possibles.
pub fn check(args: &Value) -> Result<Reply, String> {
    let (id, address) = read(args)?;
    let values = &args["values"];
    let (user, password) = (
        text(values, "user"),
        values["password"].as_str().unwrap_or_default(),
    );
    let mut found = onvif::discover(&address, user, password)?;
    let account = Account {
        name: user.to_owned(),
        password: password.to_owned(),
        ahead: found.ahead,
    };
    let seen = |url: &str| media::snapshot(&origin(url, &account), 320);
    // Certaines caméras annoncent une image fixe qu'elles ne donnent jamais.
    if !found.still.is_empty() && seen(&found.still).is_err() {
        found.still.clear();
    }
    let mut notes = vec![found.model.clone()];
    if found.still.is_empty() {
        let token = lightest(&found).to_owned();
        let stream = found.stream(&token).map_or("", |stream| &stream.url);
        seen(stream).map_err(|error| {
            fill(
                tr("la caméra répond, mais son image ne vient pas : {reason}"),
                &[("reason", &error)],
            )
        })?;
    }
    notes.push(tr("L'image de la caméra arrive bien.").to_owned());
    if found.kinds.is_empty() {
        notes.push(tr("Elle n'annonce aucune alerte.").to_owned());
    }
    if !found.presets.is_empty() {
        let names: Vec<&str> = found
            .presets
            .iter()
            .map(|(_, name)| name.as_str())
            .collect();
        notes.push(fill(
            tr("Positions enregistrées : {names}."),
            &[("names", &names.join(", "))],
        ));
    }
    let (fields, start) = choices(&found);
    let mut understood = values.clone();
    // Un réglage déjà fait est gardé, s'il existe encore dans cette caméra.
    let known = store::cameras()?
        .into_iter()
        .find(|(known, _)| Some(*known) == id);
    let known = known.map_or(Value::Null, |(_, content)| content["values"].clone());
    for field in &fields {
        let key = field["key"].as_str().unwrap_or_default();
        understood[key] = keep(field, &known[key]).unwrap_or_else(|| start[key].clone());
    }
    understood["url"] = address.into();
    understood["found"] = found.to_json().to_string().into();
    notes.retain(|note| !note.is_empty());
    Ok(answer(
        &json!({ "note": notes.join("\n"), "values": understood, "fields": fields }),
    ))
}

/// Valeur connue d'un champ, si ses choix la proposent encore.
fn keep(field: &Value, known: &Value) -> Option<Value> {
    let options = field["options"].as_array()?;
    let offered = |value: &Value| options.iter().any(|option| option["value"] == *value);
    match known {
        Value::Array(many) => Some(
            many.iter()
                .filter(|value| offered(value))
                .cloned()
                .collect(),
        ),
        value => offered(value).then(|| value.clone()),
    }
}

pub fn save(args: &Value) -> Result<Reply, String> {
    let (id, address) = read(args)?;
    let mut values = args["values"].clone();
    let found: Value = serde_json::from_str(text(&values, "found")).unwrap_or_default();
    if found["address"] != address.as_str() {
        return Err(tr("vérifie d'abord la caméra").to_owned());
    }
    if let Some(values) = values.as_object_mut() {
        // Le mot de passe est gardé par AlbertOS, pas ici.
        values.remove("password");
        values.remove("found");
    }
    let id = store::save(id, &json!({ "values": values, "found": found }))?;
    Ok(answer(&json!({ "id": id.to_string() })))
}

pub fn list() -> Result<Reply, String> {
    let items = store::cameras()?.into_iter().map(|(id, content)| {
        let found = Found::from_json(&content["found"]);
        let alerts = content["values"]["alerts"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let alerts: Vec<&str> = alerts
            .iter()
            .filter_map(|kind| Some(title(Kind::read(kind.as_str()?)?)))
            .collect();
        let alerts = if alerts.is_empty() {
            tr("aucune alerte").to_owned()
        } else {
            alerts.join(", ")
        };
        json!({
            "id": id.to_string(),
            "title": content["values"]["name"],
            "detail": format!("{}, {alerts}", found.model),
            "values": content["values"],
        })
    });
    Ok(answer(&items.collect()))
}

pub fn delete(args: &Value) -> Result<Reply, String> {
    let gone = || tr("cette caméra n'existe plus").to_owned();
    store::remove(text(args, "id").parse().map_err(|_| gone())?)?;
    Ok(answer(&json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(token: &str, codec: &str, width: u32, height: u32) -> Stream {
        Stream {
            token: token.to_owned(),
            name: token.to_owned(),
            codec: codec.to_owned(),
            width,
            height,
            sound: true,
            url: format!("rtsp://a/{token}"),
        }
    }

    #[test]
    fn ne_montre_que_ce_que_la_camera_permet() {
        let keys = |found: &Found| -> Vec<String> {
            let (fields, start) = choices(found);
            assert!(
                fields
                    .iter()
                    .all(|field| !start[field["key"].as_str().unwrap()].is_null())
            );
            fields
                .iter()
                .map(|field| field["key"].as_str().unwrap().to_owned())
                .collect()
        };
        let mut found = Found {
            streams: vec![stream("a", "H264", 1_280, 720)],
            ..Found::default()
        };
        assert_eq!(keys(&found), ["tile"]);
        found.streams.push(stream("b", "H264", 640, 360));
        found.streams.push(stream("c", "JPEG", 640, 360));
        found.kinds = vec![Kind::Motion];
        assert_eq!(keys(&found), ["tile", "image", "live", "alerts", "pause"]);
        assert_eq!((lightest(&found), best(&found)), ("c", "a"));
        // Une image fixe qui marche passe devant.
        found.still = "http://a/image.jpg".to_owned();
        assert_eq!(choices(&found).1["image"], FIXED);
        // Trop grand pour être regardé sans peine.
        found.streams.push(stream("d", "H264", 3_840, 2_160));
        assert_eq!(best(&found), "a");
    }

    #[test]
    fn garde_un_reglage_encore_possible() {
        let field = json!({ "options": [option("motion", ""), option("person", "")] });
        assert_eq!(keep(&field, &json!("motion")), Some(json!("motion")));
        assert_eq!(keep(&field, &json!("bell")), None);
        assert_eq!(keep(&field, &Value::Null), None);
        assert_eq!(
            keep(&field, &json!(["bell", "person"])),
            Some(json!(["person"]))
        );
    }
}
