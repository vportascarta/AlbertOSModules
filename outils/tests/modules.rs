//! Modules d'AlbertOS dans le vrai hôte, avec de faux serveurs locaux.
//!
//! Compile d'abord les modules : `scripts/build-modules.sh`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use albertos_core::Event;
use albertos_core::config::{Config, Consent, Module, Position, Secret};
use albertos_core::database::Database;
use albertos_core::journal::{Journal, Kind};
use albertos_core::people::Who;
use albertos_core::reminder::Reminders;
use albertos_core::tool::ToolProvider;
use albertos_core::widget::Widget;
use albertos_host::{Gesture, Limits, Modules, State, digest};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

fn wasm(name: &str) -> PathBuf {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../modules/dist");
    let path = Path::new(folder).join(name).with_extension("wasm");
    assert!(path.exists(), "lance scripts/build-modules.sh");
    path
}

fn config(id: &str, hosts: &[String], settings: &[(&str, &str)]) -> Config {
    let module = Module {
        enabled: true,
        hosts: hosts.to_vec(),
        settings: settings
            .iter()
            .map(|(key, value)| ((*key).to_owned(), Secret::new(*value)))
            .collect(),
        approved: digest(&std::fs::read(wasm(id)).unwrap()),
        ..Module::default()
    };
    Config {
        modules: BTreeMap::from([(id.to_owned(), module)]),
        ..Config::default()
    }
}

struct Bench {
    /// Le dossier disparaît avec lui.
    _folder: tempfile::TempDir,
    modules: Modules,
    journal: Journal,
    events: mpsc::UnboundedReceiver<Event>,
}

impl Bench {
    fn with(module: &str, config: &Config) -> Self {
        Self::within(Duration::from_millis(1_500), module, config)
    }

    /// Laisse `call` à chaque appel du module.
    fn within(call: Duration, module: &str, config: &Config) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(module).with_extension("wasm");
        std::fs::copy(wasm(module), file).unwrap();
        let (sender, events) = mpsc::unbounded_channel();
        let limits = Limits {
            call,
            restart: Duration::from_millis(50),
            ..Limits::default()
        };
        let journal = Journal::default();
        let database = Database::open(&folder.path().join("history.db")).unwrap();
        let reminders = Reminders::open(database, sender.clone()).unwrap();
        let modules =
            Modules::new(folder.path(), config, limits, sender, &journal, reminders).unwrap();
        let watched = modules.clone();
        tokio::spawn(async move { watched.watch().await });
        Self {
            _folder: folder,
            modules,
            journal,
            events,
        }
    }

    async fn until(&self, state: State) {
        let wait = async {
            while !self
                .modules
                .status()
                .iter()
                .any(|module| module.state == state)
            {
                sleep(Duration::from_millis(20)).await;
            }
        };
        let waited = timeout(Duration::from_secs(20), wait).await;
        waited.unwrap_or_else(|_| panic!("{state:?} jamais atteint : {:?}", self.modules.status()));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande Internet"]
async fn meteo_reelle() {
    // Le délai de l'appareil : le radar demande quatre images et listes à de vrais services.
    let hosts = [
        "api.open-meteo.com",
        "geocoding-api.open-meteo.com",
        "api.rainviewer.com",
        "tilecache.rainviewer.com",
        "ows.terrestris.de",
    ];
    let mut wanted = config("meteo", &hosts.map(str::to_owned), &[]);
    let own = wanted.modules.get_mut("meteo").unwrap();
    own.permissions.insert("location".to_owned(), Consent::City);
    // Sans coordonnées, la ville se cherche dans son pays.
    wanted.position = Some(Position {
        place: "Québec".to_owned(),
        country: "CA".to_owned(),
        ..Position::default()
    });
    let bench = Bench::within(Limits::default().call, "meteo", &wanted);
    bench.until(State::Running).await;
    let modules = &bench.modules;
    let output = modules
        .call(&Who::Anyone, "meteo__forecast", &json!({}))
        .await
        .unwrap();
    assert_eq!(output.widgets.len(), 3);
    assert!(
        output.summary.starts_with("Québec maintenant"),
        "{}",
        output.summary
    );
    println!("{}", output.summary);
    let radar = modules
        .call(&Who::Anyone, "meteo__radar", &json!({}))
        .await
        .unwrap();
    assert_eq!(radar.widgets.len(), 1);
    assert!(radar.summary.contains("Québec"), "{}", radar.summary);
}

#[tokio::test(flavor = "multi_thread")]
async fn un_module_suit_la_langue() {
    let settings = [("url", "http://127.0.0.1:1"), ("token", "jeton")];
    let mut config = config("home-assistant", &[], &settings);
    let bench = Bench::with("home-assistant", &config);
    let speaks = async |about: &str, tool: &str| {
        let wait = async {
            loop {
                let status = bench.modules.status();
                let manifest = status.first().and_then(|module| module.manifest.as_ref());
                // La description et le module relancé changent ensemble.
                let offered = bench.modules.specs(&Who::Anyone);
                if manifest.is_some_and(|manifest| manifest.description.starts_with(about))
                    && offered
                        .first()
                        .is_some_and(|offered| offered.description.contains(tool))
                {
                    return;
                }
                sleep(Duration::from_millis(20)).await;
            }
        };
        timeout(Duration::from_secs(10), wait).await.expect(about);
    };
    speaks("Lumières", "Cherche").await;
    "en".clone_into(&mut config.language);
    bench.modules.set_config(&config);
    speaks("Lights", "Finds").await;
    let unknown = json!({ "entity_id": "light.a", "action": "turn_on" });
    let error = bench
        .modules
        .call(&Who::Anyone, "home-assistant__control", &unknown);
    let error = error.await.unwrap_err();
    assert!(error.message().starts_with("Home Assistant: "), "{error}");
}

/// Côté WebSocket du faux Home Assistant.
async fn live(stream: TcpStream, states: Value, mut pushed: mpsc::Receiver<Value>) {
    let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
    let hello = json!({ "type": "auth_required" });
    socket.send(hello.to_string().into()).await.unwrap();
    let auth = socket.next().await.unwrap().unwrap();
    assert!(auth.to_text().unwrap().contains("\"jeton\""));
    let ok = json!({ "type": "auth_ok" });
    socket.send(ok.to_string().into()).await.unwrap();
    let _get_states = socket.next().await.unwrap().unwrap();
    let result = json!({ "id": 1, "type": "result", "success": true, "result": states });
    socket.send(result.to_string().into()).await.unwrap();
    // Les pièces, demandées parmi des abonnements qui n'attendent pas de réponse.
    let mut left = 3;
    while left > 0 {
        let message = socket.next().await.unwrap().unwrap();
        let message: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
        let list = match message["type"].as_str().unwrap() {
            "config/area_registry/list" => json!([{ "area_id": "s", "name": "Salon" }]),
            "config/device_registry/list" => json!([{ "id": "d", "area_id": "s" }]),
            "config/entity_registry/list" => {
                json!([{ "entity_id": "light.salon", "area_id": null, "device_id": "d" }])
            }
            _ => continue,
        };
        left -= 1;
        let answer =
            json!({ "id": message["id"], "type": "result", "success": true, "result": list });
        socket.send(answer.to_string().into()).await.unwrap();
    }
    while let Some(state) = pushed.recv().await {
        let event = json!({ "id": 2, "type": "event", "event": { "data": {
            "entity_id": state["entity_id"], "new_state": state } } });
        socket.send(event.to_string().into()).await.unwrap();
    }
}

/// Faux Home Assistant : états, services et direct sur un même port.
async fn home_assistant() -> (String, mpsc::UnboundedReceiver<Value>, mpsc::Sender<Value>) {
    home_assistant_at("127.0.0.1:0").await
}

async fn home_assistant_at(
    address: &str,
) -> (String, mpsc::UnboundedReceiver<Value>, mpsc::Sender<Value>) {
    let listener = TcpListener::bind(address).await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let (served, services) = mpsc::unbounded_channel();
    let (push, pushed) = mpsc::channel::<Value>(4);
    let mut pushed = Some(pushed);
    let states = json!([
        { "entity_id": "light.salon", "state": "off", "attributes": { "friendly_name": "Lampe salon" } },
        { "entity_id": "lock.entree", "state": "locked", "attributes": { "friendly_name": "Porte" } },
        { "entity_id": "sensor.secret", "state": "42", "attributes": {} },
        // Un appareil de chaque sorte : l'hôte refuse une carte mal formée.
        { "entity_id": "light.couleur", "state": "on", "attributes": { "brightness": 200,
            "supported_color_modes": ["color_temp", "hs"], "hs_color": [30, 90],
            "rgb_color": [255, 140, 25], "color_temp_kelvin": null } },
        { "entity_id": "cover.store", "state": "open", "attributes": { "device_class": "blind",
            "supported_features": 143, "current_position": 40, "current_tilt_position": 70 } },
        { "entity_id": "fan.salon", "state": "on", "attributes": { "supported_features": 7,
            "percentage": 50, "percentage_step": 25, "oscillating": true } },
        { "entity_id": "humidifier.cave", "state": "on", "attributes": { "humidity": 45,
            "current_humidity": 52, "min_humidity": 30, "max_humidity": 80 } },
        { "entity_id": "climate.salon", "state": "heat_cool", "attributes": {
            "supported_features": 2, "min_temp": 7, "max_temp": 30, "target_temp_low": 19,
            "target_temp_high": 24, "hvac_modes": ["off", "heat_cool"] } },
        { "entity_id": "media_player.tele", "state": "playing", "attributes": {
            "supported_features": 316_857, "repeat": "one", "shuffle": true } },
        { "entity_id": "vacuum.robot", "state": "docked", "attributes": { "supported_features": 9756 } },
        { "entity_id": "input_number.delai", "state": "2.5", "attributes": { "min": 0, "max": 10, "step": 0.5 } },
        { "entity_id": "select.mode", "state": "Éco", "attributes": { "options": ["Éco", "Confort"] } },
        { "entity_id": "update.routeur", "state": "on", "attributes": { "supported_features": 1,
            "installed_version": "1.2", "latest_version": "1.3" } },
        { "entity_id": "alarm_control_panel.maison", "state": "armed_home", "attributes": {
            "supported_features": 55, "code_format": null } },
    ]);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut start = [0; 1024];
            let count = stream.peek(&mut start).await.unwrap();
            if start[..count].starts_with(b"GET /api/websocket") {
                let live = live(stream, states.clone(), pushed.take().unwrap());
                tokio::spawn(live);
                continue;
            }
            let mut buffer = vec![0; 4096];
            let count = stream.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..count]).into_owned();
            assert!(
                request
                    .to_lowercase()
                    .contains("authorization: bearer jeton")
            );
            let line = request.lines().next().unwrap().to_owned();
            let body = if line.starts_with("POST") {
                served.send(json!(line)).unwrap();
                "[]".to_owned()
            } else {
                states.to_string()
            };
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (host, services, push)
}

/// Au démarrage de l'appareil, les modules partent avant le réseau.
#[tokio::test(flavor = "multi_thread")]
async fn la_tuile_revient_vite_quand_le_reseau_arrive() {
    // Un port libre, où rien n'écoute encore.
    let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = free.local_addr().unwrap().to_string();
    drop(free);
    let url = format!("http://{host}");
    let settings = [
        ("url", url.as_str()),
        ("token", "jeton"),
        ("controllable", "light.*"),
    ];
    let mut bench = Bench::with("home-assistant", &config("home-assistant", &[], &settings));
    bench.until(State::Running).await;
    let failed = async {
        let is_failed = |journal: &Journal| {
            let entries = journal.since(0);
            entries
                .iter()
                .any(|entry| entry.kind == Kind::Tile && entry.failed)
        };
        while !is_failed(&bench.journal) {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(5), failed).await.unwrap();
    while let Ok(event) = bench.events.try_recv() {
        assert!(
            !matches!(event, Event::Tile { .. }),
            "tuile sans réseau : {event:?}"
        );
    }

    let _server = home_assistant_at(&host).await;
    let tile = async {
        loop {
            if let Some(Event::Tile { widgets, .. }) = bench.events.recv().await
                && !widgets.is_empty()
            {
                return;
            }
        }
    };
    // Bien avant la minute que ce module demande entre deux tuiles.
    timeout(Duration::from_secs(10), tile).await.unwrap();
}

fn buttons(widgets: &[Widget]) -> Vec<String> {
    let actions = widgets.iter().filter_map(|widget| match widget {
        Widget::Actions { actions, .. } => Some(actions),
        _ => None,
    });
    actions.flatten().map(|action| action.id.clone()).collect()
}

/// Une liste s'ouvre sur une carte de choix, et une mise à jour attend un accord.
async fn liste_et_mise_a_jour(bench: &mut Bench, services: &mut mpsc::UnboundedReceiver<Value>) {
    let modules = bench.modules.clone();
    modules.action("Home Assistant", "choose:select.mode");
    let opened = async {
        while let Some(event) = bench.events.recv().await {
            if let Event::Tile { widgets, .. } = event
                && buttons(&widgets).contains(&"pick:select.mode=Confort".to_owned())
            {
                return;
            }
        }
    };
    timeout(Duration::from_secs(5), opened).await.unwrap();
    modules.action("Home Assistant", "pick:select.mode=Confort");
    let served = timeout(Duration::from_secs(5), services.recv());
    let served = served.await.unwrap().unwrap();
    assert!(served.as_str().unwrap().contains("/select/select_option "));
    let install = json!({ "entity_id": "update.routeur", "action": "install" });
    assert_eq!(
        buttons(
            &modules
                .call(&Who::Anyone, "home-assistant__control", &install)
                .await
                .unwrap()
                .widgets
        )
        .len(),
        2
    );
    services.try_recv().unwrap_err();
}

#[tokio::test(flavor = "multi_thread")]
async fn maison() {
    let (host, mut services, push) = home_assistant().await;
    let settings = [
        ("url", format!("http://{host}")),
        ("token", "jeton".to_owned()),
        (
            "controllable",
            "light.*, lock.*, cover.*, fan.*, humidifier.*, climate.*, media_player.*, vacuum.*, \
             input_number.*, select.*, update.*, alarm_control_panel.*"
                .to_owned(),
        ),
        // Vide : la tuile montre quand même les appareils permis.
        ("tiles", String::new()),
    ];
    let settings: Vec<(&str, &str)> = settings.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut bench = Bench::with(
        "home-assistant",
        // L'hôte vient de l'adresse saisie.
        &config("home-assistant", &[], &settings),
    );
    bench.until(State::Running).await;
    let modules = bench.modules.clone();
    let call = async |tool: &str, args: Value| {
        modules
            .call(&Who::Anyone, &format!("home-assistant__{tool}"), &args)
            .await
    };

    // Une entité non permise est invisible.
    let all = call("find", json!({})).await.unwrap();
    assert!(all.summary.contains("light.salon") && !all.summary.contains("secret"));
    call(
        "control",
        json!({ "entity_id": "sensor.secret", "action": "turn_on" }),
    )
    .await
    .unwrap_err();

    let light = json!({ "entity_id": "light.salon", "action": "turn_on" });
    assert!(
        call("control", light)
            .await
            .unwrap()
            .summary
            .starts_with("Fait.")
    );
    assert!(
        services
            .recv()
            .await
            .unwrap()
            .as_str()
            .unwrap()
            .contains("/light/turn_on ")
    );

    // La serrure attend un toucher ; un bouton périmé n'ouvre rien.
    let unlock = json!({ "entity_id": "lock.entree", "action": "unlock" });
    let first = buttons(&call("control", unlock.clone()).await.unwrap().widgets);
    let second = buttons(&call("control", unlock).await.unwrap().widgets);
    modules.action("Home Assistant", &first[0]);
    sleep(Duration::from_millis(300)).await;
    services.try_recv().unwrap_err();
    modules.action("Home Assistant", &second[0]);
    let served = timeout(Duration::from_secs(5), services.recv())
        .await
        .unwrap();
    assert!(served.unwrap().as_str().unwrap().contains("/lock/unlock "));

    liste_et_mise_a_jour(&mut bench, &mut services).await;

    // Un changement en direct met la tuile à jour.
    push.send(json!({ "entity_id": "light.salon", "state": "on",
        "attributes": { "friendly_name": "Lampe salon" } }))
        .await
        .unwrap();
    let wait = async {
        while let Some(event) = bench.events.recv().await {
            if let Event::Tile { widgets, .. } = event
                // La demande d'accord, le salon, puis les autres appareils.
                && let [
                    Widget::Actions { .. },
                    Widget::Controls { title, groups, .. },
                    Widget::Controls { groups: others, .. },
                ] = widgets.as_slice()
                // Le ventilateur en marche a ses boutons en plus.
                && others.len() == 13
                && title == "Salon"
                && groups[0].detail == "allumé"
                && groups[0].buttons[0].on
            {
                return;
            }
        }
    };
    timeout(Duration::from_secs(10), wait).await.unwrap();

    // Le journal montre chaque échange, sans le jeton d'accès.
    let entries = bench.journal.since(0);
    for kind in [
        Kind::Lifecycle,
        Kind::Tool,
        Kind::Http,
        Kind::Socket,
        Kind::Action,
        Kind::Tile,
    ] {
        assert!(entries.iter().any(|entry| entry.kind == kind), "{kind:?}");
    }
    // Le module n'a envoyé qu'une marque ; AlbertOS a mis le jeton à sa place.
    assert!(entries.iter().any(|entry| {
        entry.detail.contains("\"access_token\":") && !entry.detail.contains("•••")
    }));
    assert!(!format!("{entries:?}").contains("jeton"));
}

#[tokio::test(flavor = "multi_thread")]
async fn les_trajets_se_reglent_dans_l_administration() {
    // Aucun hôte permis : rien ne part chez Google.
    let settings = [("key", "essai")];
    let bench = Bench::with("google-maps", &config("google-maps", &[], &settings));
    bench.until(State::Running).await;
    let edit = async |gesture, arguments: Value| {
        let modules = &bench.modules;
        modules
            .edit("google-maps", "routes", gesture, &arguments)
            .await
            .map(|edited| edited.answer)
    };
    let form = |name: &str, place: &str| {
        json!({ "name": name, "destination": "705 avenue du Pont, Alma", "destination_id": place,
            "origin": "", "days": ["monday", "friday"], "arrive": "08:45" })
    };
    assert_eq!(edit(Gesture::List, json!({})).await.unwrap(), json!([]));
    // Un lieu que personne n'a vérifié ne s'enregistre pas.
    let hasty = edit(Gesture::Save, json!({ "values": form("Travail", "") })).await;
    assert!(hasty.unwrap_err().message().starts_with("vérifie"));
    let new = json!({ "values": form("Travail", "ChIJ") });
    edit(Gesture::Save, new.clone()).await.unwrap();
    let twice = edit(Gesture::Save, new).await.unwrap_err();
    assert!(twice.message().contains("Travail"), "{twice}");

    let items = edit(Gesture::List, json!({})).await.unwrap();
    assert_eq!(
        items[0]["values"],
        json!({ "name": "Travail", "destination": "705 avenue du Pont, Alma",
        "destination_id": "ChIJ", "origin": "", "origin_id": "", "days": ["monday", "friday"], "arrive": "08:45" })
    );
    // Renommer garde le même trajet.
    let id = &items[0]["id"];
    edit(
        Gesture::Save,
        json!({ "id": id, "values": form("Bureau", "ChIJ") }),
    )
    .await
    .unwrap();
    let items = edit(Gesture::List, json!({})).await.unwrap();
    assert_eq!(
        (items.as_array().unwrap().len(), &items[0]["title"]),
        (1, &json!("Bureau"))
    );
    // La voix lit la même liste.
    let heard = bench
        .modules
        .call(&Who::Anyone, "google-maps__list_routes", &json!({}))
        .await
        .unwrap();
    assert!(heard.summary.contains("Bureau"), "{}", heard.summary);
    edit(Gesture::Delete, json!({ "id": id })).await.unwrap();
    assert_eq!(edit(Gesture::List, json!({})).await.unwrap(), json!([]));
}

/// La maison, telle que la page Position la garde ; sans rue, seulement sa ville.
fn house(address: &str) -> Position {
    Position {
        place: "Alma".to_owned(),
        country: "CA".to_owned(),
        latitude: 48.55.into(),
        longitude: (-71.65).into(),
        address: address.to_owned(),
        centre: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn google_maps_part_de_la_maison_de_l_appareil() {
    // Aucun hôte permis : l'adresse trouvée, la demande s'arrête avant Google.
    let mut wanted = config("google-maps", &[], &[("key", "essai")]);
    let bench = Bench::with("google-maps", &wanted);
    bench.until(State::Running).await;
    let ask = async || {
        let place = json!({ "destination": "pharmacie" });
        let asked = bench
            .modules
            .call(&Who::Anyone, "google-maps__travel_time", &place)
            .await;
        asked.unwrap_err().message().to_owned()
    };
    let precise = "permets « Exacte »";
    let mut bare = house("12 rue Exemple, Alma");
    bare.place.clear();
    bare.country.clear();
    (bare.latitude, bare.longitude) = (0.0.into(), 0.0.into());
    let trials = [
        (None, None, precise),
        (
            Some(Consent::City),
            Some(house("12 rue Exemple, Alma")),
            precise,
        ),
        (Some(Consent::Granted), None, "indique l'adresse"),
        (
            Some(Consent::Granted),
            Some(house("")),
            "la maison n'est connue que par sa ville",
        ),
        (
            Some(Consent::Granted),
            Some(house("12 rue Exemple, Alma")),
            "Google Maps ne répond pas",
        ),
        // Écrite à la main, sans ville ni coordonnées.
        (
            Some(Consent::Granted),
            Some(bare),
            "Google Maps ne répond pas",
        ),
    ];
    for (consent, position, expected) in trials {
        let own = wanted.modules.get_mut("google-maps").unwrap();
        if let Some(consent) = consent {
            own.permissions.insert("location".to_owned(), consent);
        }
        wanted.position = position;
        bench.modules.set_config(&wanted);
        let wait = async {
            while !ask().await.starts_with(expected) {
                sleep(Duration::from_millis(50)).await;
            }
        };
        let reached = timeout(Duration::from_secs(5), wait).await;
        assert!(reached.is_ok(), "{consent:?} : {}", ask().await);
    }
}
