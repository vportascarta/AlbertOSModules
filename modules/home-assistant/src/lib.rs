//! Domotique par Home Assistant.
//!
//! Les états arrivent par WebSocket ; les actions partent par l'API REST, dont la
//! réponse confirme le résultat. Le modèle ne voit que les entités permises, et
//! une action sensible attend toujours un toucher à l'écran.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "../../wit", world: "module" });
}
mod home;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use bindings::{Guest, Reply};
use home::{
    ACTIONS, Entity, Patterns, Rooms, Rules, Service, group, search, service, short, speak, tap, tr,
};
use serde_json::{Value, json};

/// Validité d'une confirmation : un bouton oublié à l'écran ne doit plus rien ouvrir.
const CONFIRM_DELAY: Duration = Duration::from_mins(2);

/// Identifiants des messages WebSocket envoyés à la connexion.
const GET_STATES: u64 = 1;
const SUBSCRIBE: u64 = 2;
/// Ce qui dit dans quelle pièce est chaque appareil.
const REGISTRIES: [&str; 3] = ["area", "device", "entity"];

/// Entités de la tuile tant que la personne n'en a pas choisi.
const DEFAULT_TILES: usize = 40;

struct Pending {
    id: u64,
    service: Service,
    since: Instant,
}

#[derive(Default)]
struct Home {
    url: String,
    token: String,
    rules: Rules,
    tiles: Patterns,
    entities: BTreeMap<String, Entity>,
    rooms: Rooms,
    /// Registre demandé par chaque message sans réponse.
    asked: BTreeMap<u64, &'static str>,
    /// Dernier numéro de message : Home Assistant exige qu'il augmente.
    sent: u64,
    socket: Option<u32>,
    /// Vrai quand les états arrivent en direct.
    live: bool,
    rejected: bool,
    pending: Option<Pending>,
    next: u64,
}

thread_local! {
    static HOME: RefCell<Home> = RefCell::default();
}

struct HomeAssistant;

impl Guest for HomeAssistant {
    fn describe() -> String {
        json!({
            "name": { "fr": "Maison", "en": "Home" },
            "version": env!("CARGO_PKG_VERSION"),
            "description": { "fr": "Lumières, capteurs, chauffage et serrures de Home Assistant.", "en": "Lights, sensors, heating and locks from Home Assistant." },
            "refresh_seconds": 60,
            "settings": [
                { "key": "url", "label": { "fr": "Adresse de Home Assistant", "en": "Home Assistant address" }, "kind": "url",
                  "default": "http://homeassistant.local:8123" },
                { "key": "token", "label": { "fr": "Jeton d'accès longue durée", "en": "Long-lived access token" }, "kind": "secret" },
                { "key": "visible", "label": { "fr": "Entités visibles", "en": "Visible entities" },
                  "hint": { "fr": "Ce que l'assistant peut lire, par exemple « sensor.*, light.salon ».", "en": "What the assistant can read, for example “sensor.*, light.living_room”." },
                  "default": "climate.*, weather.*" },
                { "key": "controllable", "label": { "fr": "Entités commandables", "en": "Controllable entities" }, "default": "light.*, scene.*", "tool": "control" },
                { "key": "scenes", "label": { "fr": "Scènes, scripts et boutons", "en": "Scenes, scripts and buttons" }, "kind": "choice", "default": "ask", "tool": "control",
                  "options": [
                      { "value": "ask", "label": { "fr": "Demander à l'écran : ils peuvent déverrouiller une porte", "en": "Ask on the screen: they could unlock a door" } },
                      { "value": "free", "label": { "fr": "Lancer sans demander", "en": "Run without asking" } }
                  ] },
                { "key": "confirm", "label": { "fr": "Autres entités à confirmer à l'écran", "en": "Other entities to confirm on the screen" }, "tool": "control" },
                { "key": "tiles", "label": { "fr": "Entités affichées en permanence", "en": "Entities always shown" },
                  "hint": { "fr": "Sur la page de repos, parmi les entités visibles ou commandables. Vide : les 40 premières.", "en": "On the home page, among the visible or controllable entities. Empty: the first 40." } }
            ],
            "tools": [
                {
                    "name": "find",
                    "title": { "fr": "Chercher un appareil", "en": "Find a device" },
                    "description": {
"fr": "Cherche des appareils et capteurs de la maison et donne leur état. À appeler avant « control » pour connaître l'identifiant exact.",
"en": "Finds devices and sensors in the home and gives their state. Call it before “control” to get the exact identifier."
},
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string", "description": {
"fr": "Mots du nom, par exemple « lampe salon ». Vide pour tout lister.",
"en": "Words of the name, for example “living room lamp”. Empty to list everything."
} }
                        }
                    }
                },
                {
                    "name": "control",
                    "acts": true,
                    "title": { "fr": "Commander un appareil", "en": "Control a device" },
                    "description": {
"fr": "Commande un appareil de la maison. Une serrure, une alarme ou un garage attend ensuite une confirmation à l'écran.",
"en": "Controls a device in the home. A lock, an alarm or a garage then waits for a confirmation on the screen."
},
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "entity_id": { "type": "string", "description": {
"fr": "Identifiant donné par « find »",
"en": "Identifier given by “find”"
} },
                            "action": { "type": "string", "enum": ACTIONS },
                            "value": { "type": "number", "description": {
"fr": "Pourcentage pour set_brightness, set_volume et set_speed, degrés pour set_temperature",
"en": "Percentage for set_brightness, set_volume and set_speed, degrees for set_temperature"
} }
                        },
                        "required": ["entity_id", "action"]
                    }
                }
            ]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        speak(config["language"].as_str().unwrap_or_default());
        let text = |key: &str| config[key].as_str().unwrap_or_default().trim().to_owned();
        let (url, token) = (text("url"), text("token"));
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(tr(
                "l'adresse doit commencer par http:// ou https://",
                "the address must start with http:// or https://",
            )
            .to_owned());
        }
        if token.is_empty() {
            return Err(tr("indique un jeton d'accès", "enter an access token").to_owned());
        }
        HOME.set(Home {
            url: url.trim_end_matches('/').to_owned(),
            token,
            rules: Rules {
                visible: Patterns::parse(&text("visible")),
                controllable: Patterns::parse(&text("controllable")),
                confirm: Patterns::parse(&text("confirm")),
                // Tout autre réglage que « free » demande : le doute protège.
                free_scenes: text("scenes") == "free",
            },
            tiles: Patterns::parse(&text("tiles")),
            ..Home::default()
        });
        Ok(())
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        load()?;
        match tool.as_str() {
            "find" => Ok(find(args["query"].as_str().unwrap_or_default())),
            "control" => control(&args),
            _ => Err(format!(
                "{}{tool}",
                tr("outil inconnu : ", "unknown tool: ")
            )),
        }
    }

    fn refresh() -> Result<String, String> {
        connect()?;
        HOME.with_borrow(|home| Ok(tile(home).to_string()))
    }

    fn on_action(id: String) -> Result<(), String> {
        let (kind, target) = id
            .split_once(':')
            .ok_or(tr("bouton inconnu", "unknown button"))?;
        match kind {
            "confirm" => {
                let pending = HOME.with_borrow_mut(|home| {
                    // Un ancien bouton ne touche pas à la demande en cours.
                    home.pending
                        .take_if(|pending| pending.id.to_string() == target)
                });
                let pending = pending
                    .filter(|pending| pending.since.elapsed() < CONFIRM_DELAY)
                    .ok_or(tr(
                        "cette confirmation a expiré",
                        "this confirmation has expired",
                    ))?;
                send(&pending.service)
            }
            "cancel" => {
                HOME.with_borrow_mut(|home| {
                    home.pending
                        .take_if(|pending| pending.id.to_string() == target)
                });
                Ok(())
            }
            "tap" => {
                let entity = allowed(target)?;
                let action = tap(&entity).ok_or(tr(
                    "cet appareil ne se commande pas ainsi",
                    "this device can't be controlled that way",
                ))?;
                run(&entity, action, None)
            }
            // « do:action:appareil », et « =valeur » quand un curseur a été réglé.
            "do" => {
                let (action, target) = target
                    .split_once(':')
                    .ok_or(tr("bouton inconnu", "unknown button"))?;
                let (id, value) = match target.split_once('=') {
                    Some((id, value)) => (
                        id,
                        Some(
                            value
                                .parse()
                                .map_err(|_| tr("valeur illisible", "unreadable value"))?,
                        ),
                    ),
                    None => (target, None),
                };
                run(&allowed(id)?, action, value)
            }
            _ => Err(tr("bouton inconnu", "unknown button").to_owned()),
        }
    }

    fn on_message(socket: u32, message: String) -> bool {
        let Ok(message) = parse(&message) else {
            return false;
        };
        HOME.with_borrow_mut(|home| home.receive(socket, &message))
    }

    fn on_close(socket: u32) {
        HOME.with_borrow_mut(|home| {
            if home.socket == Some(socket) {
                home.socket = None;
                home.live = false;
            }
        });
    }
}

bindings::export!(HomeAssistant with_types_in bindings);

impl Home {
    /// Traite un message WebSocket ; vrai si la tuile peut avoir changé.
    fn receive(&mut self, socket: u32, message: &Value) -> bool {
        match message["type"].as_str().unwrap_or_default() {
            "auth_required" => {
                let auth = json!({ "type": "auth", "access_token": self.token });
                transmit(socket, &auth);
                false
            }
            "auth_ok" => {
                transmit(socket, &json!({ "id": GET_STATES, "type": "get_states" }));
                transmit(
                    socket,
                    &json!({ "id": SUBSCRIBE, "type": "subscribe_events", "event_type": "state_changed" }),
                );
                self.sent = SUBSCRIBE;
                self.asked.clear();
                for registry in REGISTRIES {
                    self.ask(socket, registry);
                    self.sent += 1;
                    let kind = format!("{registry}_registry_updated");
                    transmit(
                        socket,
                        &json!({ "id": self.sent, "type": "subscribe_events", "event_type": kind }),
                    );
                }
                false
            }
            "auth_invalid" => {
                bindings::log(token_refused());
                self.rejected = true;
                true
            }
            "result" if message["id"] == GET_STATES => {
                self.live = message["success"] == true;
                self.replace(&message["result"]);
                true
            }
            "result" => {
                let id = message["id"].as_u64().unwrap_or_default();
                let Some(registry) = self.asked.remove(&id) else {
                    return false;
                };
                // Un refus laisse les appareils dans une seule carte.
                if message["success"] == true {
                    self.rooms.read(registry, &message["result"]);
                }
                true
            }
            "event" => {
                let kind = message["event"]["event_type"].as_str().unwrap_or_default();
                let mut registries = REGISTRIES.into_iter();
                if let Some(registry) = registries
                    .find(|registry| kind.strip_suffix("_registry_updated") == Some(registry))
                {
                    self.ask(socket, registry);
                    return false;
                }
                let data = &message["event"]["data"];
                let id = data["entity_id"].as_str().unwrap_or_default();
                if !self.rules.is_visible(id) {
                    return false;
                }
                match Entity::parse(&data["new_state"]) {
                    Some(entity) => {
                        let before = self.is_shown(id);
                        let old = self.entities.insert(id.to_owned(), entity);
                        old.as_ref() != self.entities.get(id) && (before || self.is_shown(id))
                    }
                    None => self.entities.remove(id).is_some(),
                }
            }
            _ => false,
        }
    }

    /// Demande un registre ; la réponse arrive par `receive`.
    fn ask(&mut self, socket: u32, registry: &'static str) {
        self.sent += 1;
        self.asked.insert(self.sent, registry);
        let kind = format!("config/{registry}_registry/list");
        transmit(socket, &json!({ "id": self.sent, "type": kind }));
    }

    /// Entités de la tuile : celles que la personne a choisies, sinon les premières
    /// visibles, mesures avant boutons.
    fn shown(&self) -> Vec<&Entity> {
        let entities = self.entities.values();
        if !self.tiles.is_empty() {
            return entities
                .filter(|entity| self.tiles.matches(&entity.id))
                .collect();
        }
        let mut shown: Vec<&Entity> = entities
            .filter(|entity| !matches!(entity.state.as_str(), "unavailable" | "unknown"))
            .collect();
        shown.sort_by_key(|entity| tap(entity).is_some());
        shown.truncate(DEFAULT_TILES);
        shown
    }

    fn is_shown(&self, id: &str) -> bool {
        self.shown().iter().any(|entity| entity.id == id)
    }

    fn replace(&mut self, states: &Value) {
        self.entities = states
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Entity::parse)
            .filter(|entity| self.rules.is_visible(&entity.id))
            .map(|entity| (entity.id.clone(), entity))
            .collect();
    }
}

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| {
        format!(
            "{}{error}",
            tr("réponse illisible : ", "unreadable reply: ")
        )
    })
}

fn transmit(socket: u32, message: &Value) {
    if let Err(error) = bindings::ws_send(socket, &message.to_string()) {
        bindings::log(&format!(
            "{}{error}",
            tr(
                "envoi impossible à Home Assistant : ",
                "can't send to Home Assistant: "
            )
        ));
    }
}

fn token_refused() -> &'static str {
    tr(
        "Home Assistant refuse le jeton d'accès",
        "Home Assistant rejects the access token",
    )
}

/// Ouvre le WebSocket s'il est fermé.
fn connect() -> Result<(), String> {
    let address = HOME.with_borrow(|home| {
        let needed = home.socket.is_none() && !home.rejected;
        // `http` devient `ws`, et `https` devient `wss`.
        needed.then(|| format!("ws{}/api/websocket", home.url.trim_start_matches("http")))
    });
    if let Some(address) = address {
        let socket = bindings::ws_connect(&address)?;
        HOME.with_borrow_mut(|home| home.socket = Some(socket));
    }
    Ok(())
}

/// Lit les états par l'API REST tant que le direct n'est pas établi.
fn load() -> Result<(), String> {
    if HOME.with_borrow(|home| home.live) {
        return Ok(());
    }
    let states = parse(&request("GET", "states", None)?)?;
    HOME.with_borrow_mut(|home| home.replace(&states));
    Ok(())
}

fn request(method: &str, path: &str, body: Option<&Value>) -> Result<String, String> {
    let (url, token) = HOME.with_borrow(|home| (home.url.clone(), home.token.clone()));
    let headers = [
        ("Authorization".to_owned(), format!("Bearer {token}")),
        ("Content-Type".to_owned(), "application/json".to_owned()),
    ];
    let body = body.map(Value::to_string);
    bindings::http_request(
        method,
        &format!("{url}/api/{path}"),
        &headers,
        body.as_deref(),
    )
    .map_err(|error| {
        if error.starts_with("HTTP 401") {
            token_refused().to_owned()
        } else {
            format!("Home Assistant{}{error}", tr(" : ", ": "))
        }
    })
}

fn send(service: &Service) -> Result<(), String> {
    let path = format!("services/{}", service.path);
    let changed = parse(&request("POST", &path, Some(&service.body))?)?;
    HOME.with_borrow_mut(|home| {
        for entity in changed
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Entity::parse)
        {
            if home.rules.is_visible(&entity.id) {
                home.entities.insert(entity.id.clone(), entity);
            }
        }
    });
    Ok(())
}

/// Fait ce que demande un bouton de la tuile, ou affiche sa confirmation.
fn run(entity: &Entity, action: &str, value: Option<f64>) -> Result<(), String> {
    let service = service(entity, action, value)?;
    if HOME.with_borrow(|home| home.rules.is_sensitive(entity)) {
        hold(service);
        return Ok(());
    }
    send(&service)
}

fn hold(service: Service) -> u64 {
    HOME.with_borrow_mut(|home| {
        home.next += 1;
        home.pending = Some(Pending {
            id: home.next,
            service,
            since: Instant::now(),
        });
        home.next
    })
}

/// Rend l'entité si elle est commandable, sans dire si une autre existe.
fn allowed(id: &str) -> Result<Entity, String> {
    HOME.with_borrow(|home| {
        home.entities
            .get(id)
            .filter(|_| home.rules.controllable.matches(id))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "{}{id}",
                    tr(
                        "appareil inconnu ou non commandable : ",
                        "unknown or non-controllable device: "
                    )
                )
            })
    })
}

fn find(query: &str) -> Reply {
    HOME.with_borrow(|home| {
        let found = search(&home.entities, query);
        if found.is_empty() {
            return Reply {
                summary: tr(
                    "Aucun appareil permis ne correspond.",
                    "No allowed device matches.",
                )
                .to_owned(),
                widgets: String::new(),
            };
        }
        let lines: Vec<String> = found
            .iter()
            .map(|entity| {
                let colon = tr(" : ", ": ");
                format!(
                    "{} ({}){colon}{}",
                    entity.name,
                    entity.id,
                    entity.readable()
                )
            })
            .collect();
        let rows: Vec<Value> = found
            .iter()
            .map(|entity| json!([entity.name, entity.readable()]))
            .collect();
        Reply {
            summary: lines.join("\n"),
            widgets: json!([{ "type": "table", "title": tr("Appareils", "Devices"),
                "columns": [tr("Nom", "Name"), tr("État", "State")], "rows": rows }])
            .to_string(),
        }
    })
}

fn control(args: &Value) -> Result<Reply, String> {
    let entity = allowed(args["entity_id"].as_str().unwrap_or_default())?;
    let action = args["action"].as_str().unwrap_or_default();
    let service = service(&entity, action, args["value"].as_f64())?;
    if HOME.with_borrow(|home| home.rules.is_sensitive(&entity)) {
        let label = service.label.clone();
        let id = hold(service);
        return Ok(Reply {
            summary: tr(
                "Rien n'est encore fait. « {label} » attend que la personne touche le bouton à l'écran.",
                "Nothing has been done yet. “{label}” is waiting for the person to touch the button on the screen.",
            )
            .replace("{label}", &label),
            widgets: Value::Array(vec![confirmation(id, &label)]).to_string(),
        });
    }
    send(&service)?;
    let state = HOME.with_borrow(|home| home.entities.get(&entity.id).map(Entity::readable));
    Ok(Reply {
        summary: format!(
            "{} {}{}{}",
            tr("Fait.", "Done."),
            service.label,
            tr(" : ", ": "),
            state.unwrap_or_else(|| entity.readable())
        ),
        widgets: String::new(),
    })
}

fn confirmation(id: u64, label: &str) -> Value {
    json!({ "type": "actions", "id": "confirm", "title": "Confirmation", "actions": [
        { "id": format!("confirm:{id}"), "label": label, "tone": "danger" },
        { "id": format!("cancel:{id}"), "label": tr("Annuler", "Cancel") },
    ]})
}

fn tile(home: &Home) -> Value {
    if home.rejected {
        return json!([{ "type": "text", "title": "Home Assistant",
            "body": tr(
                "Le jeton d'accès est refusé. Corrige-le dans l'administration.",
                "The access token was rejected. Fix it on the administration page.",
            ) }]);
    }
    let mut widgets = Vec::new();
    let pending = home.pending.as_ref();
    if let Some(pending) = pending.filter(|pending| pending.since.elapsed() < CONFIRM_DELAY) {
        widgets.push(confirmation(pending.id, &pending.service.label));
    }
    let shown = home.shown();
    if shown.is_empty() && home.live {
        widgets.push(json!({ "type": "text", "title": "Home Assistant",
            "body": tr(
                "Aucun appareil à afficher. Vérifie les entités visibles et affichées dans les réglages du module.",
                "No device to show. Check the visible and shown entities in the module settings.",
            ) }));
    }
    // Par nom puis identifiant : deux pièces peuvent porter le même nom.
    let mut rooms: BTreeMap<(&str, &str), Vec<Value>> = BTreeMap::new();
    let mut others = Vec::new();
    for entity in shown {
        let controllable = home.rules.controllable.matches(&entity.id);
        match home.rooms.of(&entity.id) {
            Some(room) => {
                let mut entity = entity.clone();
                entity.name = short(&entity.name, room.0);
                let groups = rooms.entry(room).or_default();
                groups.push(group(&entity, controllable));
            }
            None => others.push(group(entity, controllable)),
        }
    }
    // Ce qui n'est dans aucune pièce vient à la fin.
    let rest = if home.rooms.is_empty() {
        tr("Appareils", "Devices")
    } else {
        tr("Autres", "Others")
    };
    let rooms = rooms
        .into_iter()
        .map(|((title, id), groups)| (format!("room:{id}"), title, groups));
    for (id, title, groups) in rooms.chain([("others".to_owned(), rest, others)]) {
        if !groups.is_empty() {
            widgets.push(json!({ "type": "controls", "id": id, "title": title, "groups": groups }));
        }
    }
    // L'hôte refuse une tuile de plus de 24 blocs.
    widgets.truncate(24);
    Value::Array(widgets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(tiles: &str) -> Home {
        let mut home = Home {
            rules: Rules {
                visible: Patterns::parse("climate.*, light.*"),
                ..Rules::default()
            },
            tiles: Patterns::parse(tiles),
            live: true,
            ..Home::default()
        };
        let lights =
            (0..60).map(|n| json!({ "entity_id": format!("light.l{n:02}"), "state": "on" }));
        let others = [
            json!({ "entity_id": "climate.salon", "state": "heat" }),
            json!({ "entity_id": "climate.panne", "state": "unavailable" }),
            json!({ "entity_id": "sensor.secret", "state": "42" }),
        ];
        home.replace(&others.into_iter().chain(lights).collect());
        home
    }

    #[test]
    fn montre_quelque_chose_sans_choix() {
        let ids = |home: &Home| -> Vec<String> {
            home.shown()
                .iter()
                .map(|entity| entity.id.clone())
                .collect()
        };
        let all = ids(&home(""));
        assert_eq!(all.len(), DEFAULT_TILES);
        assert_eq!(all[0], "climate.salon");
        assert!(!all.contains(&"climate.panne".to_owned()));
        assert_eq!(ids(&home("light.l19")), ["light.l19"]);
        // Sans pièce connue, une seule carte ; ensuite, une par pièce.
        let mut home = self::home("climate.*, light.l00");
        assert_eq!(tile(&home)[0]["title"], "Appareils");
        home.rooms
            .read("area", &json!([{ "area_id": "s", "name": "Salon" }]));
        home.rooms.read(
            "entity",
            &json!([{ "entity_id": "light.l00", "area_id": "s" }]),
        );
        let titles = |tile: Value| [tile[0]["title"].clone(), tile[1]["title"].clone()];
        assert_eq!(titles(tile(&home)), ["Salon", "Autres"]);
        // Une entité choisie mais pas permise ne laisse pas un écran vide sans raison.
        let nothing = tile(&self::home("sensor.secret")).to_string();
        assert!(nothing.contains("Aucun appareil"), "{nothing}");
    }
}
