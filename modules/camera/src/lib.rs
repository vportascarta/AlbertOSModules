//! Caméras ONVIF : une image dans une tuile, le direct dans la page Média, et les alertes.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

mod lists;
mod onvif;
mod soap;
mod store;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use bindings::albertos::module::context;
use bindings::albertos::module::http::{self, Response};
use bindings::albertos::module::log;
use bindings::albertos::module::media::{self, About, Origin};
use bindings::albertos::module::notifications::{self, Button, Notification};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Picture, Reply};
use onvif::{Event, Found, Kind};
use serde_json::{Value, json};
use soap::{Account, now};
use traductions::{all, speak, tr};

/// Caméras au plus : chacune qui alerte tient une demande ouverte, et AlbertOS en permet
/// quatre à la fois.
const MAX_CAMERAS: usize = 4;
/// Largeur d'une image de tuile et de notification.
const WIDTH: u32 = 960;
/// Âge où prolonger un abonnement de dix minutes.
const RENEW: i64 = 300;
/// Première attente après un échec ; elle double, jusqu'à dix minutes.
const RETRY: i64 = 30;
const LONGEST_RETRY: i64 = 600;
/// La même chose pour les alertes : manquées, elles ne reviennent pas.
const LONGEST_SILENCE: i64 = 60;
/// Demandes coupées de suite avant de vérifier que l'abonnement vit encore.
const CUTS: u32 = 3;

/// Une caméra enregistrée.
#[derive(Debug, Clone, Default)]
struct Camera {
    id: i64,
    name: String,
    found: Found,
    account: Account,
    /// Secondes entre deux images ; zéro, sans tuile.
    every: i64,
    /// Adresse de l'image, et du direct.
    image: String,
    live: String,
    alerts: Vec<Kind>,
    /// Secondes entre deux alertes.
    pause: i64,
}

/// Secondes pendant lesquelles une caméra donne son état de départ.
const FRESH: i64 = 5;
/// Annonces différentes écrites au journal, au plus.
const SEEN: usize = 30;

/// Ce qui change pendant que le module tourne.
#[derive(Debug, Default)]
struct Life {
    /// Dernière image, et son heure.
    picture: Option<(String, i64)>,
    /// Prochaine image à prendre.
    due: i64,
    failures: u32,
    /// Raison du dernier échec, à montrer sur la tuile.
    trouble: String,
    /// Abonnement en cours, et l'heure où le prolonger.
    place: String,
    renew: i64,
    /// Demande en attente.
    pending: Option<u32>,
    /// Prochain essai d'abonnement.
    retry: i64,
    refusals: u32,
    /// Demandes coupées de suite, sans réponse.
    cuts: u32,
    /// Dernier échec écrit au journal : une caméra éteinte ne le remplit pas.
    complaint: String,
    /// Première demande de l'abonnement : ce qui arrive aussitôt est l'état de la caméra, pas
    /// une alerte.
    since: i64,
    /// Plus aucune alerte voulue : l'abonnement est refermé.
    closed: bool,
    /// L'abonnement a déjà répondu.
    heard: bool,
    /// Ce que la caméra a déjà envoyé, écrit une fois chacun au journal.
    seen: BTreeSet<String>,
    /// Dernière alerte montrée, par sorte.
    told: BTreeMap<Kind, i64>,
}

thread_local! {
    static CAMERAS: RefCell<Vec<Camera>> = const { RefCell::new(Vec::new()) };
    static LIVES: RefCell<BTreeMap<i64, Life>> = const { RefCell::new(BTreeMap::new()) };
}

struct Cameras;

impl Guest for Cameras {
    fn describe() -> String {
        let named = |more: Value| {
            let mut properties = json!({ "camera": { "type": "string", "description": all("Nom de la caméra ; vide s'il n'y en a qu'une") } });
            if let (Some(all), Value::Object(more)) = (properties.as_object_mut(), more) {
                all.extend(more);
            }
            json!({ "type": "object", "properties": properties })
        };
        let channel = |kind: Kind, title: Value| json!({ "name": kind.name(), "title": title });
        json!({
            "id": "albertos.camera",
            "name": all("Caméras"),
            "author": "AlbertOS",
            "category": "security",
            "icon": "cctv",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Tes caméras ONVIF : une image sur la page de repos, le direct, et une alerte quand quelque chose bouge."),
            "permissions": [
                { "name": "http", "why": all("Demander à tes caméras ce qu'elles savent faire") },
                { "name": "media", "why": all("Montrer leur image") },
                { "name": "notifications", "why": all("Te prévenir quand quelque chose bouge") },
                { "name": "database", "why": all("Garder leurs réglages") },
            ],
            "refresh_seconds": 15,
            "media": { "open": true, "source": { "title": all("Caméras"), "icon": "cctv", "browse": true } },
            "lists": [lists::describe()],
            "channels": [
                channel(Kind::Motion, all("Mouvement")),
                channel(Kind::Person, all("Personne")),
                channel(Kind::Vehicle, all("Véhicule")),
                channel(Kind::Intrusion, all("Intrusion")),
                channel(Kind::Line, all("Ligne franchie")),
                channel(Kind::Tamper, all("Caméra déplacée ou masquée")),
                channel(Kind::Bell, all("Sonnette")),
            ],
            "tools": [
                {
                    "name": "show_camera",
                    "title": all("Montrer une caméra"),
                    "description": all("Ouvre le direct d'une caméra à l'écran, pour que la personne la regarde. Ne dit pas ce qu'on y voit."),
                    "acts": true,
                    "parameters": named(json!({})),
                },
                {
                    "name": "look_at_camera",
                    "title": all("Regarder une caméra"),
                    "description": all("Prend l'image d'une caméra et te la donne, pour répondre à une question sur ce qu'on y voit : qui est à la porte, s'il y a une auto."),
                    "parameters": named(json!({})),
                },
                {
                    "name": "list_cameras",
                    "title": all("Lister les caméras"),
                    "description": all("Donne le nom des caméras, si elles répondent, et leurs positions enregistrées."),
                    "parameters": { "type": "object", "properties": {} },
                },
                {
                    "name": "move_camera",
                    "title": all("Orienter une caméra"),
                    "description": all("Tourne une caméra vers une de ses positions enregistrées."),
                    "acts": true,
                    "parameters": named(json!({ "position": { "type": "string", "description": all("Nom de la position, tel que donné par list_cameras") } })),
                },
            ],
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config: Value = serde_json::from_str(&config).unwrap_or_default();
        speak(config["language"].as_str().unwrap_or_default());
        store::open()?;
        let stored = store::cameras()?;
        let cameras = stored.iter().map(|(id, content)| {
            let key = config["lists"]["cameras"][id.to_string()]["password"].as_str();
            camera(*id, content, key.unwrap_or_default())
        });
        CAMERAS.set(cameras.collect());
        Ok(())
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args: Value = serde_json::from_str(&args).unwrap_or_default();
        match tool.as_str() {
            "show_camera" => show(&args),
            "look_at_camera" => glance(&args),
            "list_cameras" => Ok(list()),
            "move_camera" => turn(&args),
            // La page Média : la liste des caméras, puis le direct de celle que l'on touche.
            "@media/browse" => Ok(reply(browse().to_string())),
            "@media/resolve" => Ok(reply(
                resolve(args["item"].as_str().unwrap_or_default())?.to_string(),
            )),
            // Appelés par la page d'administration ; AlbertOS les refuse à l'assistant.
            "@cameras/list" => lists::list(),
            "@cameras/check" => lists::check(&args),
            "@cameras/save" => lists::save(&args),
            "@cameras/delete" => {
                let camera = CAMERAS.with_borrow(|cameras| {
                    let wanted = args["id"].as_str().unwrap_or_default();
                    let mut cameras = cameras.iter();
                    cameras
                        .find(|camera| camera.id.to_string() == wanted)
                        .cloned()
                });
                if let Some(camera) = camera {
                    leave(&camera);
                }
                lists::delete(&args)
            }
            _ => Err(fill(tr("outil inconnu : {name}"), &[("name", &tool)])),
        }
    }

    fn refresh() -> Result<String, String> {
        let cameras = CAMERAS.with_borrow(Clone::clone);
        if cameras.is_empty() {
            let hint = tr(
                "Ajoute une caméra dans la page d'administration : Modules > Caméras > Tes caméras.",
            );
            return Ok(
                json!([{ "type": "text", "id": "empty", "title": tr("Caméras"), "body": hint }])
                    .to_string(),
            );
        }
        for camera in &cameras {
            listen(camera);
        }
        // Une seule image par passage : une caméra muette ne doit pas retarder les outils.
        let late = LIVES.with_borrow_mut(|lives| {
            let late = cameras.iter().filter(|camera| camera.every > 0);
            let late = late.map(|camera| (lives.entry(camera.id).or_default().due, camera));
            late.min_by_key(|(due, _)| *due)
                .filter(|(due, _)| *due <= now())
                .map(|(_, camera)| camera)
        });
        if let Some(camera) = late {
            look(camera);
        }
        Ok(tile(&cameras).to_string())
    }

    fn on_action(id: String) -> Result<(), String> {
        let camera = id
            .strip_prefix("live:")
            .and_then(|id| id.parse().ok())
            .and_then(|id: i64| {
                CAMERAS
                    .with_borrow(|cameras| cameras.iter().find(|camera| camera.id == id).cloned())
            });
        let camera = camera.ok_or_else(|| tr("cette caméra n'existe plus").to_owned())?;
        open(&camera).map(drop)
    }

    fn on_message(_socket: u32, _message: String) -> bool {
        false
    }

    fn on_close(_socket: u32) {}

    fn on_response(request: u32, answer: Result<Response, String>) -> bool {
        let camera = CAMERAS.with_borrow(|cameras| {
            let waiting = |camera: &&Camera| {
                LIVES.with_borrow(|lives| {
                    lives
                        .get(&camera.id)
                        .is_some_and(|life| life.pending == Some(request))
                })
            };
            cameras.iter().find(waiting).cloned()
        });
        let Some(camera) = camera else {
            return false;
        };
        with(&camera, |life| life.pending = None);
        let Ok(answer) = answer else {
            // Une Tapo coupe les demandes tant qu'un autre abonnement vit chez elle. Le nôtre
            // reste bon, et sert au prochain passage.
            with(&camera, |life| life.cuts += 1);
            return false;
        };
        let events = soap::read(&answer).and_then(|text| onvif::events(&text));
        match events {
            Ok(events) => {
                let back = with(&camera, |life| {
                    life.refusals = 0;
                    life.cuts = 0;
                    life.heard = true;
                    !std::mem::take(&mut life.complaint).is_empty()
                });
                if back {
                    log::write(&format!("alertes de « {} » reprises", camera.name));
                }
                // La demande suivante part d'abord : rien ne se perd pendant l'image.
                listen(&camera);
                tell(&camera, &events)
            }
            Err(error) => {
                give_up(&camera, &error);
                false
            }
        }
    }

    fn on_permission(_name: String, _granted: bool) -> bool {
        false
    }

    fn on_credential(_need: String, _credential: Option<String>) -> bool {
        false
    }

    fn on_task(_task: u32, _outcome: Outcome, _answer: String) -> bool {
        false
    }

    fn run(_name: String, _args: String) -> Result<String, String> {
        Ok(String::new())
    }
}

/// Met chaque valeur à la place de son nom entre accolades.
fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::new();
    let mut rest = text;
    // Une valeur reçue d'une caméra peut contenir des accolades : ne les relis pas.
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        let (name, after) = after.split_once('}').unwrap_or((after, ""));
        let value = values.iter().find(|(known, _)| *known == name);
        filled.push_str(value.map_or(name, |(_, value)| value));
        rest = after;
    }
    filled + rest
}

/// Flux ou image d'une caméra, avec son compte. AlbertOS met le mot de passe à l'envoi.
fn origin(url: &str, account: &Account) -> Result<Origin, String> {
    let password = if account.name.is_empty() || account.key.is_empty() {
        String::new()
    } else {
        soap::mark(&account.key)?
    };
    Ok(Origin {
        url: onvif::with_account(url, &account.name, &password),
        headers: Vec::new(),
    })
}

/// Relit une caméra enregistrée.
fn camera(id: i64, content: &Value, key: &str) -> Camera {
    let values = &content["values"];
    let text = |key: &str| values[key].as_str().unwrap_or_default().to_owned();
    let found = Found::from_json(&content["found"]);
    let first = found.streams.first().map_or("", |stream| &stream.url);
    let stream = |token: &str| {
        found
            .stream(token)
            .map_or(first, |stream| &stream.url)
            .to_owned()
    };
    let image = match text("image").as_str() {
        lists::FIXED if !found.still.is_empty() => found.still.clone(),
        token => stream(token),
    };
    Camera {
        id,
        name: text("name"),
        account: Account {
            name: text("user"),
            key: key.to_owned(),
            ahead: found.ahead,
        },
        every: text("tile").parse().unwrap_or(60),
        image,
        live: stream(&text("live")),
        alerts: values["alerts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|kind| Kind::read(kind.as_str()?))
            .collect(),
        pause: text("pause").parse().unwrap_or(120),
        found,
    }
}

fn with<T>(camera: &Camera, change: impl FnOnce(&mut Life) -> T) -> T {
    LIVES.with_borrow_mut(|lives| change(lives.entry(camera.id).or_default()))
}

/// Attente après `failures` échecs de suite.
fn patience(failures: u32) -> i64 {
    (RETRY << failures.min(5)).min(LONGEST_RETRY)
}

/// Prend l'image d'une tuile.
fn look(camera: &Camera) {
    let result =
        origin(&camera.image, &camera.account).and_then(|origin| media::snapshot(&origin, WIDTH));
    with(camera, |life| match result {
        Ok(image) => {
            life.picture = Some((BASE64_STANDARD.encode(image), now()));
            life.due = now() + camera.every;
            life.failures = 0;
            life.trouble.clear();
        }
        Err(error) => {
            life.due = now() + patience(life.failures).max(camera.every);
            life.failures += 1;
            life.trouble = error;
        }
    });
}

/// Tient l'abonnement aux alertes d'une caméra : l'ouvre, le prolonge, et attend la suite.
///
/// Un seul à la fois : une Tapo coupe les demandes dès qu'elle en a deux, et garde dix minutes
/// celui qu'on oublie. Il est donc repris après un redémarrage, et refermé quand il ne sert plus.
fn listen(camera: &Camera) {
    if camera.found.events.is_empty() {
        return;
    }
    if camera.alerts.is_empty() {
        if !with(camera, |life| std::mem::replace(&mut life.closed, true)) {
            leave(camera);
        }
        return;
    }
    let (busy, place, renew) = with(camera, |life| {
        let busy = life.pending.is_some() || life.retry > now();
        (busy, life.place.clone(), life.renew)
    });
    if busy {
        return;
    }
    if place.is_empty() {
        match subscribe(camera) {
            // Au prochain passage : la caméra garde les événements d'ici là.
            Ok(place) => with(camera, |life| {
                life.place = place;
                life.heard = false;
                life.cuts = 0;
                life.renew = now() + RENEW;
                life.retry = now() + 1;
            }),
            Err(error) => give_up(camera, &error),
        }
        return;
    }
    let started = (|| {
        // Éteinte ou redémarrée, la caméra ne prolonge pas l'abonnement : il faut le refaire.
        if renew <= now() || with(camera, |life| life.cuts >= CUTS) {
            onvif::renew(&place, &camera.account)?;
            with(camera, |life| {
                life.renew = now() + RENEW;
                life.cuts = 0;
            });
        }
        let body = onvif::pull(&place, &camera.account)?;
        http::start("POST", &place, &soap::headers(), Some(body.as_bytes()))
    })();
    match started {
        Ok(request) => with(camera, |life| {
            life.pending = Some(request);
            if !life.heard {
                life.since = now();
            }
        }),
        Err(error) => give_up(camera, &error),
    }
}

/// Reprend l'abonnement laissé ouvert, ou en demande un.
fn subscribe(camera: &Camera) -> Result<String, String> {
    if let Some(place) = store::subscription(camera.id)
        && onvif::renew(&place, &camera.account).is_ok()
    {
        return Ok(place);
    }
    // L'horloge de la caméra a pu changer : elle est relue à chaque abonnement.
    let mut account = camera.account.clone();
    account.ahead = onvif::ahead(&camera.found.address)?;
    let place = onvif::subscribe(&camera.found, &account)?;
    // Sans la base, il sera seulement oublié au prochain redémarrage.
    let _ = store::keep_subscription(camera.id, Some(&place));
    Ok(place)
}

/// Referme l'abonnement d'une caméra dont on n'attend plus rien.
fn leave(camera: &Camera) {
    if let Some(place) = store::subscription(camera.id) {
        // Éteinte, elle l'oubliera seule.
        let _ = onvif::unsubscribe(&place, &camera.account);
        let _ = store::keep_subscription(camera.id, None);
    }
}

/// Note un échec. L'abonnement reste retenu : s'il vit encore, il sera repris.
fn give_up(camera: &Camera, error: &str) {
    // Trop d'essais avec un mauvais mot de passe bloquent le compte de la caméra.
    let refused = error == tr("la caméra refuse ce compte ou ce mot de passe");
    let longest = if refused {
        LONGEST_RETRY
    } else {
        LONGEST_SILENCE
    };
    let new = with(camera, |life| {
        life.retry = now() + patience(life.refusals).min(longest);
        life.refusals += 1;
        life.place.clear();
        let new = life.complaint != error;
        error.clone_into(&mut life.complaint);
        new
    });
    if new {
        log::write(&format!(
            "alertes de « {} » interrompues, nouvel essai bientôt : {error}",
            camera.name
        ));
    }
}

/// Prévient de ce qui commence, si la personne l'a demandé et pas trop souvent. Rend vrai
/// si la tuile a une image plus récente.
fn tell(camera: &Camera, events: &[Event]) -> bool {
    let time = now();
    for event in events {
        let new = with(camera, |life| {
            life.seen.len() < SEEN && life.seen.insert(event.about.clone())
        });
        if new {
            log::write(&format!("« {} » annonce : {}", camera.name, event.about));
        }
    }
    let fresh = with(camera, |life| time - life.since < FRESH);
    let mut new: Vec<Kind> = Vec::new();
    for event in events {
        let Some(kind) = &event.kind else { continue };
        // Une Tapo dit « état de départ » de chaque détection : seul le moment les sépare.
        let started = event.on && !(event.first && fresh);
        let wanted = started && camera.alerts.contains(kind) && !new.contains(kind);
        let rested = with(camera, |life| {
            life.told
                .get(kind)
                .is_none_or(|last| time - last >= camera.pause)
        });
        if wanted && rested {
            new.push(*kind);
        }
    }
    if new.is_empty() {
        return false;
    }
    let image = origin(&camera.image, &camera.account)
        .and_then(|origin| media::snapshot(&origin, WIDTH))
        .ok();
    for kind in new {
        let id = format!("{}:{}", camera.id, kind.name());
        // La précédente de la même sorte a servi : une seule à la fois dans le volet.
        drop(notifications::withdraw(kind.name(), &id));
        let title = fill(
            tr("{kind} : {camera}"),
            &[("kind", lists::title(kind)), ("camera", &camera.name)],
        );
        let sent = notifications::post(&Notification {
            channel: kind.name().to_owned(),
            id,
            title,
            body: String::new(),
            image: image.clone().filter(|image| image.len() < 1_000_000),
            buttons: vec![Button {
                id: format!("live:{}", camera.id),
                label: tr("Voir").to_owned(),
            }],
        });
        match sent {
            Ok(()) => {
                with(camera, |life| life.told.insert(kind, time));
            }
            Err(error) => log::write(&format!("alerte perdue : {error}")),
        }
    }
    let fresh = image.is_some();
    if let Some(image) = image {
        with(camera, |life| {
            life.picture = Some((BASE64_STANDARD.encode(image), time));
        });
    }
    fresh && camera.every > 0
}

/// Âge d'une image qui aurait dû être remplacée.
fn age(seconds: i64) -> String {
    let (number, text) = match seconds {
        ..3_600 => (seconds / 60, tr("il y a {n} min")),
        3_600..86_400 => (seconds / 3_600, tr("il y a {n} h")),
        _ => (seconds / 86_400, tr("il y a {n} j")),
    };
    fill(text, &[("n", &number.to_string())])
}

fn tile(cameras: &[Camera]) -> Value {
    let mut widgets = Vec::new();
    for camera in cameras.iter().filter(|camera| camera.every > 0) {
        let id = format!("camera:{}", camera.id);
        let (picture, trouble) = with(camera, |life| (life.picture.clone(), life.trouble.clone()));
        let Some((data, time)) = picture else {
            let body = if trouble.is_empty() {
                tr("L'image arrive.").to_owned()
            } else {
                trouble
            };
            widgets.push(json!({ "type": "text", "id": id, "title": camera.name, "body": body }));
            continue;
        };
        let title = if trouble.is_empty() {
            camera.name.clone()
        } else {
            format!("{} ({})", camera.name, age(now() - time))
        };
        let alt = fill(tr("Image de la caméra {name}"), &[("name", &camera.name)]);
        widgets
            .push(json!({ "type": "image", "id": id, "title": title, "alt": alt, "data": data }));
    }
    let buttons: Vec<Value> = cameras
        .iter()
        .map(|camera| json!({ "id": format!("live:{}", camera.id), "label": camera.name }))
        .collect();
    widgets.push(json!({ "type": "actions", "id": "live", "title": tr("Voir en direct"), "actions": buttons }));
    Value::Array(widgets)
}

/// Caméra que la personne désigne ; la seule, si elle n'en nomme aucune.
fn choose(args: &Value) -> Result<Camera, String> {
    let wanted = args["camera"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    CAMERAS.with_borrow(|cameras| {
        let names = || {
            cameras
                .iter()
                .map(|camera| camera.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let found = match (wanted.as_str(), cameras.as_slice()) {
            (_, []) => {
                return Err(tr(
                    "aucune caméra n'est réglée : ajoute-la dans la page d'administration",
                )
                .to_owned());
            }
            (_, [only]) => Some(only),
            ("", _) => None,
            (wanted, _) => {
                let exact = cameras
                    .iter()
                    .find(|camera| camera.name.to_lowercase() == wanted);
                exact.or_else(|| {
                    let close = |camera: &&Camera| {
                        let name = camera.name.to_lowercase();
                        name.contains(wanted) || wanted.contains(&name)
                    };
                    cameras.iter().find(close)
                })
            }
        };
        found
            .cloned()
            .ok_or_else(|| fill(tr("précise la caméra : {names}"), &[("names", &names())]))
    })
}

fn reply(summary: String) -> Reply {
    Reply {
        summary,
        widgets: String::new(),
        images: Vec::new(),
    }
}

fn open(camera: &Camera) -> Result<u32, String> {
    let about = About {
        title: camera.name.clone(),
        subtitle: camera.found.model.clone(),
        cover: None,
        live: true,
    };
    media::open(&origin(&camera.live, &camera.account)?, &about)
}

/// Caméras de la page Média.
fn browse() -> Value {
    let cameras = CAMERAS.with_borrow(Clone::clone);
    let items: Vec<Value> = cameras
        .iter()
        .map(|camera| {
            // Une caméra en panne reste là : le direct répond parfois quand l'image échoue.
            let trouble = with(camera, |life| life.trouble.clone());
            let about = if trouble.is_empty() {
                camera.found.model.clone()
            } else {
                trouble
            };
            json!({ "id": camera.id.to_string(), "title": camera.name, "subtitle": about })
        })
        .collect();
    json!({ "items": items })
}

/// Direct d'une caméra ; « suivant » mène à la prochaine.
fn resolve(item: &str) -> Result<Value, String> {
    let cameras = CAMERAS.with_borrow(Clone::clone);
    let start = cameras
        .iter()
        .position(|camera| camera.id.to_string() == item)
        .ok_or_else(|| tr("cette caméra n'est plus là").to_owned())?;
    let queue: Vec<Value> = cameras
        .iter()
        .map(|camera| {
            Ok(json!({
                "id": camera.id.to_string(),
                "url": origin(&camera.live, &camera.account)?.url,
                "title": camera.name,
                "subtitle": camera.found.model,
                "live": true,
            }))
        })
        .collect::<Result<_, String>>()?;
    Ok(json!({ "queue": queue, "start": start }))
}

fn show(args: &Value) -> Result<Reply, String> {
    let camera = choose(args)?;
    open(&camera)?;
    Ok(reply(fill(
        tr("La caméra {name} s'ouvre à l'écran."),
        &[("name", &camera.name)],
    )))
}

/// Donne l'image au modèle, s'il sait en lire une.
fn glance(args: &Value) -> Result<Reply, String> {
    if !context::supports("vision") {
        return Err(tr("l'assistant ne sait pas regarder une image ; un modèle qui les lit se choisit dans Assistant > Modèle").to_owned());
    }
    let camera = choose(args)?;
    let data = media::snapshot(&origin(&camera.image, &camera.account)?, WIDTH)?;
    Ok(Reply {
        summary: fill(
            tr("Image de la caméra {name}, prise à l'instant."),
            &[("name", &camera.name)],
        ),
        widgets: String::new(),
        images: vec![Picture {
            alt: camera.name,
            data,
        }],
    })
}

fn list() -> Reply {
    let cameras = CAMERAS.with_borrow(Clone::clone);
    if cameras.is_empty() {
        return reply(tr("Aucune caméra.").to_owned());
    }
    let lines = cameras.iter().map(|camera| {
        let trouble = with(camera, |life| life.trouble.clone());
        let state = if trouble.is_empty() {
            tr("en marche").to_owned()
        } else {
            trouble
        };
        let mut line = format!("{}{}{state}", camera.name, tr(" : "));
        if !camera.found.presets.is_empty() {
            let names: Vec<&str> = camera
                .found
                .presets
                .iter()
                .map(|(_, name)| name.as_str())
                .collect();
            line.push_str(&fill(
                tr(", positions : {names}"),
                &[("names", &names.join(", "))],
            ));
        }
        line
    });
    reply(lines.collect::<Vec<_>>().join("\n"))
}

fn turn(args: &Value) -> Result<Reply, String> {
    let camera = choose(args)?;
    if camera.found.presets.is_empty() {
        return Err(fill(
            tr("la caméra {name} ne s'oriente pas, ou n'a aucune position enregistrée"),
            &[("name", &camera.name)],
        ));
    }
    let wanted = args["position"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let preset = camera
        .found
        .presets
        .iter()
        .find(|(_, name)| name.to_lowercase() == wanted);
    let Some((token, name)) = preset else {
        let names: Vec<&str> = camera
            .found
            .presets
            .iter()
            .map(|(_, name)| name.as_str())
            .collect();
        return Err(fill(
            tr("précise la position : {names}"),
            &[("names", &names.join(", "))],
        ));
    };
    onvif::turn(&camera.found, &camera.account, token)?;
    Ok(reply(fill(
        tr("La caméra {name} se tourne vers {position}."),
        &[("name", &camera.name), ("position", name)],
    )))
}

bindings::export!(Cameras with_types_in bindings);

#[cfg(test)]
mod tests {
    use super::*;

    fn stored() -> Value {
        json!({
            "values": { "name": "Cour", "user": "moi", "tile": "300", "image": "b", "live": "a",
                "alerts": ["motion", "inconnu"], "pause": "30" },
            "found": { "model": "Tapo", "streams": [
                { "token": "a", "url": "rtsp://h/1" }, { "token": "b", "url": "rtsp://h/8" }] },
        })
    }

    #[test]
    fn relit_une_camera() {
        let camera = camera(3, &stored(), "x");
        assert_eq!(
            (camera.image.as_str(), camera.live.as_str()),
            ("rtsp://h/8", "rtsp://h/1")
        );
        assert_eq!((camera.every, camera.pause), (300, 30));
        assert_eq!(camera.alerts, [Kind::Motion]);
        assert_eq!(camera.account.key, "x");
        // Un flux disparu laisse place au premier.
        let mut changed = stored();
        changed["values"]["image"] = json!("disparu");
        assert_eq!(super::camera(3, &changed, "").image, "rtsp://h/1");
    }

    #[test]
    fn montre_l_age_d_une_image_perdue() {
        let camera = camera(9, &stored(), "");
        assert_eq!(
            tile(std::slice::from_ref(&camera))[0]["body"],
            "L'image arrive."
        );
        with(&camera, |life| {
            life.picture = Some(("AAAA".to_owned(), now() - 725))
        });
        assert_eq!(tile(std::slice::from_ref(&camera))[0]["title"], "Cour");
        with(&camera, |life| "muette".clone_into(&mut life.trouble));
        let shown = tile(std::slice::from_ref(&camera));
        assert_eq!(shown[0]["title"], "Cour (il y a 12 min)");
        assert_eq!(shown[1]["actions"][0]["id"], "live:9");
        assert_eq!(age(7_300), "il y a 2 h");
    }

    #[test]
    fn choisit_la_camera_nommee() {
        let named = |id, name: &str| Camera {
            id,
            name: name.to_owned(),
            ..Camera::default()
        };
        let choose = |name: &str| super::choose(&json!({ "camera": name })).map(|camera| camera.id);
        choose("").unwrap_err();
        CAMERAS.set(vec![named(1, "Cour")]);
        assert_eq!(choose(""), Ok(1));
        CAMERAS.set(vec![named(1, "Cour"), named(2, "Cour arrière")]);
        assert_eq!(choose("cour arrière"), Ok(2));
        assert_eq!(choose("COUR"), Ok(1));
        assert!(choose("").unwrap_err().contains("Cour, Cour arrière"));
        choose("garage").unwrap_err();
    }

    #[test]
    fn espace_ses_essais() {
        assert_eq!([0, 1, 2, 9].map(patience), [30, 60, 120, 600]);
    }
}
