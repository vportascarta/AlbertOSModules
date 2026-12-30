//! Domotique par Home Assistant.
//!
//! Les états arrivent par WebSocket ; les actions partent par l'API REST, dont la
//! réponse confirme le résultat. Le modèle ne voit que les entités permises, et
//! une action sensible attend toujours un toucher à l'écran.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}
mod commands;
mod home;

mod traductions {
    include!(concat!(env!("OUT_DIR"), "/traductions.rs"));
}

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use bindings::albertos::module::{credentials, http, log, websocket};
use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
use home::{
    ACTIONS, Display, Entity, Patterns, Rooms, Rules, Service, group, search, service, short, tap,
};
use serde_json::{Value, json};
use traductions::{all, speak, tr};

/// Validité d'une confirmation : un bouton oublié à l'écran ne doit plus rien ouvrir.
const CONFIRM_DELAY: Duration = Duration::from_mins(2);

/// Identifiants des messages WebSocket envoyés à la connexion.
const GET_STATES: u64 = 1;
const SUBSCRIBE: u64 = 2;
/// Ce qui dit dans quelle pièce est chaque appareil.
const REGISTRIES: [&str; 3] = ["area", "device", "entity"];

/// Alias des entités, que leur registre ne donne pas : ils se demandent à part, par lots.
const ALIASES: &str = "aliases";
const ALIASES_AT_ONCE: usize = 200;

/// Entités de la tuile tant que la personne n'en a pas choisi.
const DEFAULT_TILES: usize = 40;
/// Scènes et scripts montrés en plus, dans leur carte.
const DEFAULT_LAUNCHES: usize = 40;
/// Blocs d'une tuile ; l'hôte en refuse davantage.
const MOST_BLOCKS: usize = 24;
/// Entités commandables au départ, et ce qu'elles étaient avant les scripts.
const CONTROLLABLE: &str = "light.*, scene.*, script.*, fan.*";
const OLD_CONTROLLABLE: &str = "light.*, scene.*, fan.*";

/// Liste dont les options attendent un toucher.
struct Choice {
    entity: String,
    since: Instant,
}

struct Pending {
    id: u64,
    service: Service,
    since: Instant,
}

#[derive(Default)]
struct Home {
    url: String,
    /// Identifiant du jeton, que ce module ne voit pas.
    token: String,
    rules: Rules,
    tiles: Patterns,
    entities: BTreeMap<String, Entity>,
    rooms: Rooms,
    display: Display,
    /// Registre demandé par chaque message sans réponse.
    asked: BTreeMap<u64, &'static str>,
    /// Vrai si les alias sont à redemander.
    unnamed: bool,
    /// Dernier numéro de message : Home Assistant exige qu'il augmente.
    sent: u64,
    socket: Option<u32>,
    /// Vrai quand les états arrivent en direct.
    live: bool,
    rejected: bool,
    pending: Option<Pending>,
    choice: Option<Choice>,
    next: u64,
}

thread_local! {
    static HOME: RefCell<Home> = RefCell::default();
}

struct HomeAssistant;

impl Guest for HomeAssistant {
    fn describe() -> String {
        json!({
            "id": "albertos.home-assistant",
            // Le nom du service, le même dans toutes les langues.
            "name": all("Home Assistant"),
            "author": "AlbertOS",
            "category": "home",
            "icon": "house-plug",
            "version": env!("CARGO_PKG_VERSION"),
            "description": all("Lumières, capteurs, chauffage et serrures de Home Assistant."),
            "refresh_seconds": 60,
            "permissions": [
                { "name": "http", "why": all("Commander tes appareils") },
                { "name": "websocket", "why": all("Suivre leur état sans attendre") },
            ],
            "settings": [
                { "key": "url", "label": all("Adresse de Home Assistant"), "kind": "url", "find": "_home-assistant._tcp",
                  "default": "http://homeassistant.local:8123" },
                { "key": "token", "label": all("Jeton d'accès longue durée"), "kind": "secret" },
                { "key": "visible", "label": all("Entités visibles"),
                  "hint": all("Affichées et lues par l'assistant, sans bouton, par exemple « sensor.*, weather.* »."),
                  "default": "climate.*, weather.*" },
                { "key": "controllable", "label": all("Entités commandables"),
                  "hint": all("Affichées avec leurs boutons, et commandées par l'assistant. Un appareil absent d'ici est en lecture seule."),
                  "default": CONTROLLABLE },
                { "key": "scenes", "label": all("Scènes, scripts et boutons"), "kind": "choice", "default": "ask", "tool": "control",
                  "options": [
                      { "value": "ask", "label": all("Demander à l'écran : ils peuvent déverrouiller une porte") },
                      { "value": "free", "label": all("Lancer sans demander") }
                  ] },
                { "key": "confirm", "label": all("Autres entités à confirmer à l'écran"), "tool": "control" },
                { "key": "tiles", "label": all("Entités affichées en permanence"),
                  "hint": all("Sur la page de repos, parmi les entités visibles ou commandables. Vide : les scènes, les scripts et les 40 premiers appareils.") }
            ],
            "tools": [
                {
                    "name": "find",
                    "title": all("Chercher un appareil"),
                    "description": all("Cherche des appareils et capteurs de la maison et donne leur état. À appeler avant « control » pour connaître l'identifiant exact."),
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string", "description": all("Mots du nom, d'un alias ou de la pièce, par exemple « lampe salon ». Vide pour tout lister.") }
                        }
                    }
                },
                {
                    "name": "control",
                    "acts": true,
                    "title": all("Commander un appareil"),
                    "description": all("Commande un appareil de la maison. Une serrure, une alarme ou un garage attend ensuite une confirmation à l'écran."),
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "entity_id": { "type": "string", "description": all("Identifiant donné par « find »") },
                            "action": { "type": "string", "enum": ACTIONS },
                            "value": { "type": "number", "description": all("Pourcentage pour set_brightness, set_volume, set_speed, set_humidity, set_position et set_tilt, degrés pour set_temperature, teinte de 0 à 360 pour set_hue (0 rouge, 120 vert, 240 bleu), kelvins pour set_color_temperature (2700 chaud, 6500 froid)") },
                            "option": { "type": "string", "description": all("Option choisie, pour select_option") }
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
            return Err(tr("l'adresse doit commencer par http:// ou https://").to_owned());
        }
        // Qui n'a jamais touché à ce réglage gagne aussi les scripts.
        let controllable = match text("controllable") {
            old if old == OLD_CONTROLLABLE => CONTROLLABLE.to_owned(),
            chosen => chosen,
        };
        if token.is_empty() {
            return Err(tr("indique un jeton d'accès").to_owned());
        }
        HOME.set(Home {
            url: url.trim_end_matches('/').to_owned(),
            token,
            rules: Rules {
                visible: Patterns::parse(&text("visible")),
                controllable: Patterns::parse(&controllable),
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
            _ => Err(format!("{}{tool}", tr("outil inconnu : "))),
        }
    }

    fn refresh() -> Result<String, String> {
        connect()?;
        HOME.with_borrow(|home| Ok(tile(home).to_string()))
    }

    fn on_action(id: String) -> Result<(), String> {
        let (kind, target) = id.split_once(':').ok_or(tr("bouton inconnu"))?;
        match kind {
            "confirm" => {
                let pending = HOME.with_borrow_mut(|home| {
                    // Un ancien bouton ne touche pas à la demande en cours.
                    home.pending
                        .take_if(|pending| pending.id.to_string() == target)
                });
                let pending = pending
                    .filter(|pending| pending.since.elapsed() < CONFIRM_DELAY)
                    .ok_or(tr("cette confirmation a expiré"))?;
                send(&pending.service)
            }
            "cancel" if target == "choice" => {
                HOME.with_borrow_mut(|home| home.choice = None);
                Ok(())
            }
            "choose" => {
                let entity = allowed(target)?.id;
                let since = Instant::now();
                HOME.with_borrow_mut(|home| home.choice = Some(Choice { entity, since }));
                Ok(())
            }
            "pick" => {
                let (id, option) = target.split_once('=').ok_or(tr("bouton inconnu"))?;
                let entity = allowed(id)?;
                HOME.with_borrow_mut(|home| home.choice = None);
                launch(&entity, commands::choose(&entity, option)?)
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
                let action = tap(&entity).ok_or(tr("cet appareil ne se commande pas ainsi"))?;
                run(&entity, action, None)
            }
            // « do:action:appareil », et « =valeur » quand un curseur a été réglé.
            "do" => {
                let (action, target) = target.split_once(':').ok_or(tr("bouton inconnu"))?;
                let (id, value) = match target.split_once('=') {
                    Some((id, value)) => {
                        (id, Some(value.parse().map_err(|_| tr("valeur illisible"))?))
                    }
                    None => (target, None),
                };
                run(&allowed(id)?, action, value)
            }
            _ => Err(tr("bouton inconnu").to_owned()),
        }
    }

    fn on_message(socket: u32, message: String) -> bool {
        let Ok(message) = parse(&message) else {
            return false;
        };
        HOME.with_borrow_mut(|home| {
            let changed = home.receive(socket, &message);
            if std::mem::take(&mut home.unnamed) {
                for request in home.ask_aliases() {
                    transmit(socket, &request);
                }
            }
            changed
        })
    }

    fn on_close(socket: u32) {
        HOME.with_borrow_mut(|home| {
            if home.socket == Some(socket) {
                home.socket = None;
                home.live = false;
            }
        });
    }

    fn on_response(
        _request: u32,
        _answer: Result<bindings::albertos::module::http::Response, String>,
    ) -> bool {
        false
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

bindings::export!(HomeAssistant with_types_in bindings);

impl Home {
    /// Traite un message WebSocket ; vrai si la tuile peut avoir changé.
    fn receive(&mut self, socket: u32, message: &Value) -> bool {
        match message["type"].as_str().unwrap_or_default() {
            "auth_required" => {
                match mark(&self.token, credentials::Form::Json) {
                    Ok(token) => {
                        transmit(socket, &json!({ "type": "auth", "access_token": token }));
                    }
                    Err(error) => log::write(&error),
                }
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
                log::write(token_refused());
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
                if registry == ALIASES {
                    self.rooms.read_aliases(&message["result"]);
                    return false;
                }
                if message["success"] == true {
                    self.rooms.read(registry, &message["result"]);
                    if registry == "entity" {
                        self.display.read(&message["result"]);
                        self.unnamed = true;
                    }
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

    /// Demandes d'alias, pour les seules entités permises.
    fn ask_aliases(&mut self) -> Vec<Value> {
        self.rooms.forget_aliases();
        let ids: Vec<String> = self.listed().map(|entity| entity.id.clone()).collect();
        let mut requests = Vec::new();
        for ids in ids.chunks(ALIASES_AT_ONCE) {
            self.sent += 1;
            self.asked.insert(self.sent, ALIASES);
            requests.push(json!({ "id": self.sent, "type": "config/entity_registry/get_entries", "entity_ids": ids }));
        }
        requests
    }

    /// Entités permises, sans celles que la personne a masquées dans Home Assistant.
    fn listed(&self) -> impl Iterator<Item = &Entity> {
        self.entities
            .values()
            .filter(|entity| !self.display.is_hidden(&entity.id))
    }

    /// Entités de la tuile : celles que la personne a choisies, sinon les premières
    /// visibles, mesures avant boutons.
    fn shown(&self) -> Vec<&Entity> {
        let entities = self.listed();
        if !self.tiles.is_empty() {
            return entities
                .filter(|entity| self.tiles.matches(&entity.id))
                .collect();
        }
        // Une scène jamais lancée est « unknown », et se lance pourtant.
        let (mut launches, mut shown): (Vec<&Entity>, Vec<&Entity>) = entities
            .filter(|entity| match entity.state.as_str() {
                "unavailable" => false,
                "unknown" => is_launch(entity),
                _ => true,
            })
            .partition(|entity| is_launch(entity));
        shown.sort_by_key(|entity| tap(entity).is_some());
        shown.truncate(DEFAULT_TILES);
        launches.truncate(DEFAULT_LAUNCHES);
        launches.extend(shown);
        launches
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
    serde_json::from_str(json).map_err(|error| format!("{}{error}", tr("réponse illisible : ")))
}

fn transmit(socket: u32, message: &Value) {
    if let Err(error) = websocket::send(socket, &message.to_string()) {
        log::write(&format!(
            "{}{error}",
            tr("envoi impossible à Home Assistant : ")
        ));
    }
}

fn token_refused() -> &'static str {
    tr("Home Assistant refuse le jeton d'accès")
}

/// Ouvre le WebSocket s'il est fermé.
fn connect() -> Result<(), String> {
    let address = HOME.with_borrow(|home| {
        let needed = home.socket.is_none() && !home.rejected;
        // `http` devient `ws`, et `https` devient `wss`.
        needed.then(|| format!("ws{}/api/websocket", home.url.trim_start_matches("http")))
    });
    if let Some(address) = address {
        let socket = websocket::connect(&address)?;
        HOME.with_borrow_mut(|home| home.socket = Some(socket));
    }
    Ok(())
}

/// Marque qu'AlbertOS remplace par le jeton à l'envoi.
fn mark(token: &str, form: credentials::Form) -> Result<String, String> {
    credentials::marker(token, credentials::Part::Secret, form)
        .map_err(|error| format!("Home Assistant{}{error:?}", tr(" : ")))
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
    let token = mark(&token, credentials::Form::Plain)?;
    let headers = [
        ("Authorization".to_owned(), format!("Bearer {token}")),
        ("Content-Type".to_owned(), "application/json".to_owned()),
    ];
    let body = body.map(Value::to_string);
    http::request(
        method,
        &format!("{url}/api/{path}"),
        &headers,
        body.as_deref(),
    )
    .map_err(|error| {
        if error.starts_with("HTTP 401") {
            token_refused().to_owned()
        } else {
            format!("Home Assistant{}{error}", tr(" : "))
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
    launch(entity, service(entity, action, value)?)
}

/// Envoie un service, ou attend le toucher qui le confirme.
fn launch(entity: &Entity, service: Service) -> Result<(), String> {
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
            .ok_or_else(|| format!("{}{id}", tr("appareil inconnu ou non commandable : ")))
    })
}

fn find(query: &str) -> Reply {
    HOME.with_borrow(|home| {
        let found: Vec<Entity> = search(home.listed(), &home.rooms, query)
            .into_iter()
            .map(|entity| home.display.rounded(entity))
            .collect();
        if found.is_empty() {
            return Reply {
                summary: tr("Aucun appareil permis ne correspond.").to_owned(),
                widgets: String::new(),
                images: Vec::new(),
            };
        }
        let lines: Vec<String> = found
            .iter()
            .map(|entity| {
                let colon = tr(" : ");
                let mut about = vec![entity.id.as_str()];
                about.extend(home.rooms.of(&entity.id).map(|(room, _)| room));
                about.extend(home.rooms.known_as(entity));
                format!(
                    "{} ({}){colon}{}",
                    entity.name,
                    about.join(", "),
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
            widgets: json!([{ "type": "table", "title": tr("Appareils"),
                "columns": [tr("Nom"), tr("État")], "rows": rows }])
            .to_string(),
            images: Vec::new(),
        }
    })
}

fn control(args: &Value) -> Result<Reply, String> {
    let entity = allowed(args["entity_id"].as_str().unwrap_or_default())?;
    let action = args["action"].as_str().unwrap_or_default();
    let service = if action == "select_option" {
        commands::choose(&entity, args["option"].as_str().unwrap_or_default())?
    } else {
        service(&entity, action, args["value"].as_f64())?
    };
    if HOME.with_borrow(|home| home.rules.is_sensitive(&entity)) {
        let label = service.label.clone();
        let id = hold(service);
        return Ok(Reply {
            summary: tr("Rien n'est encore fait. « {label} » attend que la personne touche le bouton à l'écran.")
            .replace("{label}", &label),
            widgets: Value::Array(vec![confirmation(id, &label)]).to_string(), images: Vec::new() });
    }
    send(&service)?;
    let state = HOME.with_borrow(|home| {
        let entity = home.entities.get(&entity.id).unwrap_or(&entity);
        home.display.rounded(entity).readable()
    });
    Ok(Reply {
        summary: format!("{} {}{}{}", tr("Fait."), service.label, tr(" : "), state),
        widgets: String::new(),
        images: Vec::new(),
    })
}

fn confirmation(id: u64, label: &str) -> Value {
    json!({ "type": "actions", "id": "confirm", "title": "Confirmation", "actions": [
        { "id": format!("confirm:{id}"), "label": label, "tone": "danger" },
        { "id": format!("cancel:{id}"), "label": tr("Annuler") },
    ]})
}

/// Vrai pour ce qui se lance au lieu de s'allumer : une scène ou un script.
fn is_launch(entity: &Entity) -> bool {
    matches!(entity.domain(), "scene" | "script")
}

fn tile(home: &Home) -> Value {
    if home.rejected {
        return json!([{ "type": "text", "title": "Home Assistant",
            "body": tr("Le jeton d'accès est refusé. Corrige-le dans l'administration.") }]);
    }
    let mut widgets = Vec::new();
    let pending = home.pending.as_ref();
    if let Some(pending) = pending.filter(|pending| pending.since.elapsed() < CONFIRM_DELAY) {
        widgets.push(confirmation(pending.id, &pending.service.label));
    }
    let choice = home.choice.as_ref();
    let choice = choice.filter(|choice| choice.since.elapsed() < CONFIRM_DELAY);
    if let Some(entity) = choice.and_then(|choice| home.entities.get(&choice.entity)) {
        widgets.push(commands::choices(entity));
    }
    let shown = home.shown();
    if shown.is_empty() && home.live {
        widgets.push(json!({ "type": "text", "title": "Home Assistant",
            "body": tr("Aucun appareil à afficher. Vérifie les entités visibles et affichées dans les réglages du module.") }));
    }
    // Par nom puis identifiant : deux pièces peuvent porter le même nom.
    let mut rooms: BTreeMap<(&str, &str), Vec<Value>> = BTreeMap::new();
    let (mut others, mut launches) = (Vec::new(), Vec::new());
    for entity in shown {
        let controllable = home.rules.controllable.matches(&entity.id);
        let mut entity = home.display.rounded(entity);
        let groups = match home.rooms.of(&entity.id) {
            // Rarement rangés dans une pièce : tous ensemble, on les trouve.
            _ if is_launch(&entity) => &mut launches,
            Some(room) => {
                entity.name = short(&entity.name, room.0);
                rooms.entry(room).or_default()
            }
            None => &mut others,
        };
        groups.push(group(&entity, controllable));
        if controllable && entity.state != "unavailable" {
            groups.extend(commands::below(&entity));
        }
    }
    // Ce qui n'est dans aucune pièce vient à la fin.
    let rest = if home.rooms.is_empty() {
        tr("Appareils")
    } else {
        tr("Autres")
    };
    let rooms = rooms
        .into_iter()
        .map(|((title, id), groups)| (format!("room:{id}"), title, groups));
    let card = |id: &str, title: &str, groups: &[Value]| {
        (!groups.is_empty())
            .then(|| json!({ "type": "controls", "id": id, "title": title, "groups": groups }))
    };
    widgets.extend(card("launches", tr("Scènes et scripts"), &launches));
    let last = card("others", rest, &others);
    widgets.extend(rooms.filter_map(|(id, title, groups)| card(&id, title, &groups)));
    // Trop de pièces : la dernière carte reste, elle dit ce qui n'est rangé nulle part.
    widgets.truncate(MOST_BLOCKS - usize::from(last.is_some()));
    widgets.extend(last);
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
    fn scenes_et_scripts_en_tete_meme_sans_piece() {
        let mut home = home("");
        home.rules.controllable = Patterns::parse(CONTROLLABLE);
        let mut states: Vec<Value> = (0..60)
            .map(|n| json!({ "entity_id": format!("light.l{n:02}"), "state": "on" }))
            .collect();
        states.push(json!({ "entity_id": "scene.film", "state": "unknown" }));
        states.push(json!({ "entity_id": "script.nuit", "state": "off" }));
        states.push(json!({ "entity_id": "script.panne", "state": "unavailable" }));
        home.replace(&Value::Array(states));
        // Trente pièces : la carte de tête et celle de la fin restent.
        let areas: Vec<Value> = (0..30)
            .map(|n| json!({ "area_id": format!("a{n:02}"), "name": format!("Pièce {n:02}") }))
            .collect();
        home.rooms.read("area", &Value::Array(areas));
        let places: Vec<Value> = (0..30)
            .map(
                |n| json!({ "entity_id": format!("light.l{n:02}"), "area_id": format!("a{n:02}") }),
            )
            .collect();
        home.rooms.read("entity", &Value::Array(places));
        let tile = tile(&home);
        let cards = tile.as_array().unwrap();
        assert_eq!(cards.len(), MOST_BLOCKS);
        assert_eq!(cards[0]["title"], "Scènes et scripts");
        assert_eq!(cards[0]["groups"].as_array().unwrap().len(), 2);
        assert_eq!(cards[MOST_BLOCKS - 1]["title"], "Autres");
    }

    #[test]
    fn trouve_par_alias_appareil_et_piece() {
        let mut home = home("");
        home.rooms.read(
            "area",
            &json!([{ "area_id": "s", "name": "Salon", "aliases": ["Vivoir"] }]),
        );
        home.rooms.read(
            "device",
            &json!([{ "id": "d", "name": "TRADFRI bulb", "name_by_user": "Lampadaire", "area_id": "s" }]),
        );
        let registry = json!([
            { "entity_id": "light.l00", "device_id": "d" },
            { "entity_id": "light.l01", "hidden_by": "user" },
        ]);
        home.sent = 9;
        home.asked.insert(9, "entity");
        let answer = json!({ "id": 9, "type": "result", "success": true, "result": registry });
        home.receive(1, &answer);
        // Une seule demande, sans ce qui est masqué ou pas permis.
        assert!(home.unnamed);
        let requests = home.ask_aliases();
        assert_eq!(requests.len(), 1);
        let asked = requests[0]["entity_ids"].to_string();
        assert!(asked.contains("light.l00"));
        assert!(!asked.contains("light.l01") && !asked.contains("sensor.secret"));
        let id = home.sent;
        let entries =
            json!({ "light.l00": { "aliases": [null, " Grosse lampe "] }, "light.l02": null });
        let answer = json!({ "id": id, "type": "result", "success": true, "result": entries });
        home.receive(1, &answer);
        let found = |query: &str| -> Vec<String> {
            let found = search(home.listed(), &home.rooms, query);
            found.into_iter().map(|entity| entity.id.clone()).collect()
        };
        for query in ["la grosse lampe", "lampadaire", "vivoir"] {
            assert_eq!(found(query), ["light.l00"], "{query}");
        }
        let names = home.rooms.known_as(&home.entities["light.l00"]);
        assert_eq!(names, ["Grosse lampe", "Lampadaire"]);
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
        // Masquée dans Home Assistant, elle disparaît, même choisie pour la tuile.
        let registry = json!([{ "entity_id": "light.l00", "hidden_by": "user" }]);
        home.asked.insert(9, "entity");
        let answer = json!({ "id": 9, "type": "result", "success": true, "result": registry });
        assert!(home.receive(1, &answer));
        assert_eq!(ids(&home), ["climate.panne", "climate.salon"]);
        assert!(search(home.listed(), &home.rooms, "l00").is_empty());
        // Une entité choisie mais pas permise ne laisse pas un écran vide sans raison.
        let nothing = tile(&self::home("sensor.secret")).to_string();
        assert!(nothing.contains("Aucun appareil"), "{nothing}");
    }
}
