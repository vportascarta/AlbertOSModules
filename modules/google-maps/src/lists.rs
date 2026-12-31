//! Trajets réglés dans la page d'administration : elle dessine le formulaire d'après
//! [`describe`], et chaque geste arrive ici. La voix écrit dans la même table.

use serde_json::{Value, json};

use crate::bindings::exports::albertos::module::guest::Reply;
use crate::plan::{self, Days, NAMES, Route, Stop};
use crate::show::{self, fill};
use crate::traductions::{all, tr};
use crate::{MAX_ROUTES, argument, around, find, forget, home, is_home, needed, settings, store};

pub fn describe() -> Value {
    let days = [
        all("lundi"),
        all("mardi"),
        all("mercredi"),
        all("jeudi"),
        all("vendredi"),
        all("samedi"),
        all("dimanche"),
    ];
    let days: Vec<Value> = NAMES
        .iter()
        .zip(days)
        .map(|(value, label)| json!({ "value": value, "label": label }))
        .collect();
    json!({
        "name": "routes",
        "title": all("Trajets réguliers"),
        "hint": all("AlbertOS suit le trafic avant chaque départ et te dit quand partir. Dix trajets au plus."),
        "fields": [
            { "key": "name", "label": all("Nom"), "required": true, "hint": all("Court, comme « Travail ».") },
            { "key": "destination", "label": all("Destination"), "required": true,
              "hint": all("Adresse avec la ville, ou nom précis d'un commerce.") },
            { "key": "origin", "label": all("Départ"), "hint": all("Vide : la maison.") },
            { "key": "days", "label": all("Jours"), "kind": "many", "required": true, "options": days,
              "default": NAMES[..5] },
            { "key": "arrive", "label": all("Heure d'arrivée"), "kind": "time", "required": true },
        ],
    })
}

fn answer(value: &Value) -> Reply {
    Reply {
        summary: value.to_string(),
        widgets: String::new(),
        images: Vec::new(),
    }
}

/// Trajets, avec ce que le formulaire remet dans ses champs.
pub fn list() -> Result<Reply, String> {
    let items: Vec<Value> = store::routes()?.iter().map(item).collect();
    Ok(answer(&items.into()))
}

fn item(route: &Route) -> Value {
    let stop = |stop: Option<&Stop>| {
        let stop = stop.map(|stop| (stop.text.clone(), stop.id.clone()));
        stop.unwrap_or_default()
    };
    let (origin, origin_id) = stop(route.origin.as_ref());
    let days: Vec<&str> = (0..7)
        .filter(|rank| route.days.has(*rank))
        .map(|rank| NAMES[rank])
        .collect();
    // Le nom est déjà le titre.
    let detail = show::describe(route);
    let name = format!("{}{}", route.name, tr(" : "));
    let detail = detail.strip_prefix(&name).unwrap_or(&detail);
    json!({
        "id": route.id.to_string(),
        "title": route.name,
        "detail": detail,
        "values": {
            "name": route.name,
            "destination": route.destination.text,
            "destination_id": route.destination.id,
            "origin": origin,
            "origin_id": origin_id,
            "days": days,
            "arrive": format!("{:02}:{:02}", route.arrive / 60, route.arrive % 60),
        },
    })
}

/// Lit le formulaire, sans aller sur Internet. Un lieu garde l'identifiant vu à l'écran.
fn read(args: &Value) -> Result<Route, String> {
    let values = &args["values"];
    let name = needed(values, "name")?;
    if is_home(name) {
        return Err(tr("ce nom désigne déjà la maison : choisis-en un autre").to_owned());
    }
    let id = match argument(args, "id")? {
        Some(id) => id
            .parse()
            .map_err(|_| tr("ce trajet n'existe plus").to_owned())?,
        None => 0,
    };
    let routes = store::routes()?;
    if id != 0 && !routes.iter().any(|route| route.id == id) {
        return Err(tr("ce trajet n'existe plus").to_owned());
    }
    if id == 0 && routes.len() >= MAX_ROUTES {
        let most = MAX_ROUTES.to_string();
        return Err(fill(
            tr("{max} trajets au plus : retires-en un"),
            &[("max", &most)],
        ));
    }
    let taken = |route: &Route| route.id != id && route.name.to_lowercase() == name.to_lowercase();
    if routes.iter().any(taken) {
        return Err(fill(
            tr("un autre trajet s'appelle déjà « {name} »"),
            &[("name", name)],
        ));
    }
    let time = needed(values, "arrive")?;
    let arrive = plan::read_time(time)
        .ok_or_else(|| fill(tr("heure illisible : {time}"), &[("time", time)]))?;
    let days = values["days"].as_array().map_or(&[][..], Vec::as_slice);
    let days = Days::read(days.iter().map(|day| day.as_str().unwrap_or_default()))
        .ok_or_else(|| tr("choisis au moins un jour").to_owned())?;
    let stop = |text: &str, key: &str| -> Result<Stop, String> {
        Ok(Stop {
            text: text.to_owned(),
            id: argument(values, key)?.unwrap_or_default().to_owned(),
        })
    };
    let origin = argument(values, "origin")?.filter(|text| !is_home(text));
    Ok(Route {
        id,
        name: name.to_owned(),
        origin: origin.map(|text| stop(text, "origin_id")).transpose()?,
        destination: stop(needed(values, "destination")?, "destination_id")?,
        days,
        arrive,
    })
}

/// Situe les lieux, et rend ce que la personne doit reconnaître avant d'enregistrer.
pub fn check(args: &Value) -> Result<Reply, String> {
    let route = read(args)?;
    let google = settings().google;
    let near = around();
    let mut values = args["values"].clone();
    let mut notes = Vec::new();
    let mut ids = Vec::new();
    let stops = [
        (
            "destination_id",
            tr("Destination"),
            Some(&route.destination),
        ),
        ("origin_id", tr("Départ"), route.origin.as_ref()),
    ];
    for (key, label, stop) in stops {
        let Some(stop) = stop else {
            values[key] = "".into();
            ids.push(home(true)?.id);
            continue;
        };
        if is_home(&stop.text) {
            let home = home(true)?.id;
            values[key] = home.as_str().into();
            ids.push(home);
            continue;
        }
        let place = find(&google, &stop.text, near.as_ref())?;
        // Google donne souvent la rue comme nom : ne la répète pas.
        let found = if place.address.starts_with(&place.name) {
            place.address
        } else {
            format!("{}, {}", place.name, place.address)
        };
        notes.push(format!("{label}{}{found}", tr(" : ")));
        values[key] = place.id.as_str().into();
        ids.push(place.id);
    }
    if ids[0] == ids[1] {
        return Err(tr("le départ et l'arrivée sont au même endroit").to_owned());
    }
    Ok(answer(
        &json!({ "note": notes.join("\n"), "values": values }),
    ))
}

pub fn save(args: &Value) -> Result<Reply, String> {
    let route = read(args)?;
    let origin = route.origin.as_ref();
    if route.destination.id.is_empty() || origin.is_some_and(|origin| origin.id.is_empty()) {
        return Err(tr("vérifie d'abord les lieux").to_owned());
    }
    store::save(&route)?;
    forget(|(id, _)| *id == route.id);
    Ok(answer(&json!({})))
}

pub fn delete(args: &Value) -> Result<Reply, String> {
    let id = needed(args, "id")?;
    let id = id
        .parse()
        .map_err(|_| tr("ce trajet n'existe plus").to_owned())?;
    store::remove(id)?;
    forget(|(route, _)| *route == id);
    Ok(answer(&json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rend_au_formulaire_ce_qu_il_a_envoye() {
        let route = Route {
            id: 4,
            name: "Travail".to_owned(),
            origin: None,
            destination: Stop {
                text: "705 avenue du Pont, Alma".to_owned(),
                id: "ChIJ".to_owned(),
            },
            days: Days(0b1_0001),
            arrive: 525,
        };
        let item = item(&route);
        assert_eq!(item["id"], "4");
        assert_eq!(
            item["detail"],
            "de la maison à 705 avenue du Pont, Alma, lundi, vendredi, arrivée à 8 h 45"
        );
        assert_eq!(item["values"]["arrive"], "08:45");
        assert_eq!(item["values"]["days"], json!(["monday", "friday"]));
        assert_eq!(item["values"]["origin"], "");
        assert_eq!(item["values"]["destination_id"], "ChIJ");
    }
}
