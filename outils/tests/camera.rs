//! Le module Caméras devant une fausse caméra ONVIF, avec le vrai hôte et le vrai décodeur.
//!
//! Compile d'abord `scripts/build-modules.sh camera`, puis le décodeur :
//! `cargo build -p albertos-decoder`, dans `AlbertOSCore`. Demande `ffmpeg`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use albertos_core::config::{Config, Module};
use albertos_core::database::Database;
use albertos_core::journal::{Entry, Journal};
use albertos_core::media::{Order, Origin};
use albertos_core::people::Who;
use albertos_core::reminder::Reminders;
use albertos_core::tool::ToolProvider;
use albertos_core::voice::{Lane, Speaker};
use albertos_core::widget::Widget;
use albertos_core::{Error, Event};
use albertos_host::{Gesture, Limits, Modules, State, digest};
use albertos_media::catalog::Catalog;
use albertos_media::decoder::Decoder;
use albertos_media::player::Player;
use albertos_media::shelf::Shelf;
use albertos_media::studio::Studio;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{Notify, mpsc};
use tokio::time::{sleep, timeout};
use wyoming::AudioFormat;

/// Un autre abonnement vit : comme une vraie C100, la fausse caméra coupe chaque demande.
static QUIET: AtomicBool = AtomicBool::new(true);
/// Demandes coupées ainsi, et abonnements prolongés.
static CUT: AtomicUsize = AtomicUsize::new(0);
static RENEWED: AtomicUsize = AtomicUsize::new(0);
static LEFT: AtomicUsize = AtomicUsize::new(0);
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

struct Mute;

#[async_trait::async_trait]
impl Speaker for Mute {
    async fn play(
        &self,
        _: Lane,
        mut audio: mpsc::Receiver<(AudioFormat, Vec<u8>)>,
    ) -> Result<(), Error> {
        while audio.recv().await.is_some() {}
        Ok(())
    }
}

/// Fausse caméra. `moves` déclenche un mouvement ; `asked` compte les abonnements.
struct Camera {
    port: u16,
    moves: Arc<Notify>,
    subscribed: Arc<AtomicUsize>,
}

fn envelope(body: &str) -> String {
    format!(
        r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body>{body}</s:Body></s:Envelope>"#
    )
}

fn sample(name: &str) -> String {
    let file = Path::new(ROOT).join("modules/camera/essais").join(name);
    std::fs::read_to_string(file).unwrap()
}

async fn camera(image: Vec<u8>) -> Camera {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let camera = Camera {
        port,
        moves: Arc::new(Notify::new()),
        subscribed: Arc::new(AtomicUsize::new(0)),
    };
    let (bell, count) = (Arc::clone(&camera.moves), Arc::clone(&camera.subscribed));
    serve(listener, image, port, bell, count);
    camera
}

fn serve(
    listener: TcpListener,
    image: Vec<u8>,
    port: u16,
    bell: Arc<Notify>,
    count: Arc<AtomicUsize>,
) {
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (image, bell, count) = (image.clone(), Arc::clone(&bell), Arc::clone(&count));
            tokio::spawn(async move {
                let mut stream = BufReader::new(stream);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    if stream.read_line(&mut head).await.unwrap_or(0) == 0 {
                        return;
                    }
                }
                let size = head.lines().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().ok())?
                });
                let mut body = vec![0; size.unwrap_or(0)];
                stream.read_exact(&mut body).await.unwrap();
                let body = String::from_utf8(body).unwrap();
                if body.contains("PullMessages") && QUIET.load(Ordering::Relaxed) {
                    CUT.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let (status, answer) = if head.starts_with("GET /image.jpg") {
                    ("200 OK", image)
                } else {
                    let (status, text) = reply(&body, port, &bell, &count).await;
                    (status, text.into_bytes())
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    answer.len()
                );
                drop(
                    stream
                        .get_mut()
                        .write_all(&[head.as_bytes(), &answer].concat())
                        .await,
                );
            });
        }
    });
}

async fn reply(
    body: &str,
    port: u16,
    moves: &Notify,
    subscribed: &AtomicUsize,
) -> (&'static str, String) {
    // La caméra se croit à une autre adresse, comme derrière un routeur.
    let here = |text: String| text.replace("10.0.0.5:2020", &format!("10.0.0.5:{port}"));
    let uri = |url: &str| envelope(&format!("<Uri>{url}</Uri>"));
    if body.contains("GetSystemDateAndTime") {
        return ("200 OK", envelope("<UTCDateTime/>"));
    }
    // Tout le reste demande le compte, et jamais le mot de passe en clair.
    assert!(!body.contains("s3cret"), "{body}");
    if !body.contains("<Username>moi</Username>") || !body.contains("PasswordDigest") {
        let fault = "<s:Fault><s:Code><s:Value>ter:NotAuthorized</s:Value></s:Code><s:Reason><s:Text>Non</s:Text></s:Reason></s:Fault>";
        return ("400 Bad Request", envelope(fault));
    }
    let answer = if body.contains("GetDeviceInformation") {
        envelope("<Manufacturer>tp-link</Manufacturer><Model>Tapo C100</Model>")
    } else if body.contains("GetCapabilities") {
        here(sample("capacites.xml"))
    } else if body.contains("GetProfiles") {
        sample("profils.xml")
    } else if body.contains("GetStreamUri") {
        uri("rtsp://10.0.0.5:9/stream1")
    } else if body.contains("GetSnapshotUri") {
        uri(&format!("http://10.0.0.5:{port}/image.jpg"))
    } else if body.contains("GetEventProperties") {
        sample("sujets.xml")
    } else if body.contains("CreatePullPointSubscription") {
        subscribed.fetch_add(1, Ordering::Relaxed);
        let address = format!("<Address>http://10.0.0.5:{port}/event-0</Address>");
        envelope(&format!(
            "<SubscriptionReference>{address}</SubscriptionReference>"
        ))
    } else if body.contains("<Renew ") {
        RENEWED.fetch_add(1, Ordering::Relaxed);
        envelope("<RenewResponse/>")
    } else if body.contains("<Unsubscribe ") {
        LEFT.fetch_add(1, Ordering::Relaxed);
        envelope("<UnsubscribeResponse/>")
    } else if body.contains("PullMessages") {
        moves.notified().await;
        // Comme une vraie C100 semble le faire : tout est dit « état de départ ».
        sample("mouvement.xml").replace("Changed", "Initialized")
    } else {
        return ("500 Error", envelope("<s:Fault/>"));
    };
    ("200 OK", answer)
}

fn jpeg(folder: &Path) -> Vec<u8> {
    let file = folder.join("image.jpg");
    let made = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=640x360",
            "-frames:v",
            "1",
        ])
        .arg(&file)
        .status();
    assert!(made.unwrap().success());
    std::fs::read(file).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande ffmpeg et le décodeur d'AlbertOSCore"]
#[expect(clippy::too_many_lines, reason = "une seule histoire, de bout en bout")]
async fn une_camera_s_ajoute_se_montre_et_previent() {
    let folder = tempfile::tempdir().unwrap();
    let camera = camera(jpeg(folder.path())).await;
    let file = folder.path().join("albertos.camera.wasm");
    std::fs::copy(Path::new(ROOT).join("modules/dist/camera.wasm"), &file).unwrap();
    let module = Module {
        enabled: true,
        approved: digest(&std::fs::read(&file).unwrap()),
        ..Module::default()
    };
    let id = "albertos.camera";
    let mut config = Config {
        modules: BTreeMap::from([(id.to_owned(), module)]),
        ..Config::default()
    };
    let (sender, mut events) = mpsc::unbounded_channel();
    let database = Database::open(&folder.path().join("history.db")).unwrap();
    let reminders = Reminders::open(database.clone(), sender.clone()).unwrap();
    let journal = Journal::default();
    let modules = Modules::new(
        folder.path(),
        &config,
        Limits::default(),
        sender,
        &journal,
        reminders,
    )
    .unwrap();
    let program = PathBuf::from(ROOT).join("../AlbertOSCore/target/debug/albertos-decoder");
    assert!(
        program.exists(),
        "compile albertos-decoder dans AlbertOSCore"
    );
    let decoder = Decoder::new(folder.path().join("cameras.json")).with_program(program);
    let shelf = Shelf::new(database);
    let player = Player::new(decoder.clone(), Arc::new(Mute), shelf.clone());
    let catalog = Catalog::new(player.clone(), shelf);
    catalog.add(Arc::new(modules.clone()));
    modules.set_studio(Studio {
        decoder,
        player: player.clone(),
        catalog: catalog.clone(),
    });
    let watched = modules.clone();
    tokio::spawn(async move { watched.watch().await });
    let ready = async {
        while !modules
            .status()
            .iter()
            .any(|status| status.state == State::Running)
        {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(20), ready)
        .await
        .expect("en marche");

    // Vérifier : un mauvais compte se dit, le bon montre ce que la caméra permet.
    let url = format!("http://127.0.0.1:{}", camera.port);
    let form = |user: &str| json!({ "values": { "name": "Cour", "url": url, "user": user, "password": "s3cret$@1" } });
    let refused = modules
        .edit(id, "cameras", Gesture::Check, &form("autre"))
        .await;
    assert!(refused.unwrap_err().message().contains("mot de passe"));
    let checked = modules
        .edit(id, "cameras", Gesture::Check, &form("moi"))
        .await
        .unwrap()
        .answer;
    assert!(
        checked["note"]
            .as_str()
            .unwrap()
            .starts_with("tp-link Tapo C100\n"),
        "{checked}"
    );
    let keys: Vec<&str> = checked["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["tile", "image", "live", "alerts", "pause"]);
    assert_eq!(checked["values"]["image"], "still");

    // Enregistrer, comme le fait l'administration : l'accès est retenu à part.
    let mut values = checked["values"].clone();
    values["alerts"] = json!(["motion"]);
    let saved = modules
        .edit(id, "cameras", Gesture::Save, &json!({ "values": values }))
        .await
        .unwrap();
    let (key, grant) = saved.grant.unwrap();
    let grant = grant.unwrap();
    assert_eq!(grant.hosts, ["127.0.0.1:* http media"]);
    config
        .modules
        .get_mut(id)
        .unwrap()
        .grants
        .insert(key, grant);
    modules.set_config(&config);

    // La tuile montre l'image, et l'abonnement s'ouvre.
    let tile = async {
        while let Some(event) = events.recv().await {
            if let Event::Tile { widgets, .. } = event
                && widgets
                    .iter()
                    .any(|widget| matches!(widget, Widget::Image { title, .. } if title == "Cour"))
            {
                return;
            }
        }
    };
    timeout(Duration::from_secs(20), tile)
        .await
        .expect("une image");
    assert_eq!(camera.subscribed.load(Ordering::Relaxed), 1);

    // Tant que l'autre vit, elle coupe chaque demande : le nôtre reste le même.
    let cut = async {
        while CUT.load(Ordering::Relaxed) < 4 {
            sleep(Duration::from_millis(100)).await;
        }
    };
    timeout(Duration::from_secs(90), cut)
        .await
        .expect("quatre demandes coupées");
    assert_eq!(camera.subscribed.load(Ordering::Relaxed), 1);
    assert_eq!(RENEWED.load(Ordering::Relaxed), 1, "il vit encore");
    // Ce qu'elle dit d'abord est son état, pas une alerte.
    QUIET.store(false, Ordering::Relaxed);
    camera.moves.notify_one();
    let early = async {
        loop {
            if let Some(Event::Rang(_)) = events.recv().await {
                return;
            }
        }
    };
    timeout(Duration::from_secs(24), early).await.unwrap_err();
    // Ensuite, un mouvement prévient tout de suite, avec l'image et un bouton.
    camera.moves.notify_one();
    let alert = async {
        loop {
            if let Some(Event::Rang(notice)) = events.recv().await {
                return notice;
            }
        }
    };
    let alert = timeout(Duration::from_secs(5), alert)
        .await
        .expect("une alerte");
    assert_eq!(alert.title, "Mouvement : Cour");
    assert!(alert.picture.unwrap().0.starts_with(&[0xFF, 0xD8]));
    // Un second trop proche se tait, mais l'écoute continue avec le même abonnement.
    camera.moves.notify_one();
    let again = async {
        loop {
            if let Some(Event::Rang(_)) = events.recv().await {
                return;
            }
        }
    };
    timeout(Duration::from_secs(2), again).await.unwrap_err();
    assert_eq!(camera.subscribed.load(Ordering::Relaxed), 1);

    // Le bouton et la voix ouvrent le direct.
    modules.action(id, &alert.buttons[0].id);
    let mut watch = player.watch();
    let opened =
        watch.wait_for(|playing| playing.view.as_ref().is_some_and(|now| now.title == "Cour"));
    timeout(Duration::from_secs(5), opened)
        .await
        .expect("le direct")
        .unwrap();
    let shown = modules
        .call(
            &Who::Anyone,
            "albertos_camera__show_camera",
            &json!({ "camera": "" }),
        )
        .await
        .unwrap();
    assert!(shown.summary.contains("Cour"));
    // La page Média aussi : la source, sa liste, puis le direct de celle que l'on touche.
    player.order(Order::Stop);
    let closed = watch.wait_for(|playing| playing.view.is_none());
    drop(timeout(Duration::from_secs(5), closed).await.unwrap());
    let shops = catalog.shops();
    assert_eq!((shops[0].id.as_str(), shops[0].browse), (id, true));
    let cameras = catalog.browse(id, "", 0).await.unwrap().items;
    assert_eq!(cameras[0].title, "Cour");
    let origin = Origin {
        source: id.to_owned(),
        item: cameras[0].id.clone(),
    };
    catalog.open(&origin).await.unwrap();
    let live = watch.wait_for(|playing| {
        playing
            .view
            .as_ref()
            .is_some_and(|now| now.live && now.title == "Cour")
    });
    drop(
        timeout(Duration::from_secs(5), live)
            .await
            .expect("le direct"),
    );
    let listed = modules
        .edit(id, "cameras", Gesture::List, &json!({}))
        .await
        .unwrap()
        .answer;
    assert_eq!(listed[0]["detail"], "tp-link Tapo C100, Mouvement");
    assert_eq!(listed[0]["secrets"], json!(["password"]));

    // Redémarré, comme pour une mise à jour, le module reprend son abonnement : un second
    // ferait couper toutes les demandes.
    let renewed = RENEWED.load(Ordering::Relaxed);
    for enabled in [false, true] {
        config.modules.get_mut(id).unwrap().enabled = enabled;
        modules.set_config(&config);
        let wanted = async {
            while modules
                .status()
                .iter()
                .any(|status| (status.state == State::Running) != enabled)
            {
                sleep(Duration::from_millis(20)).await;
            }
        };
        timeout(Duration::from_secs(20), wanted)
            .await
            .expect("prêt");
    }
    // Son état d'abord, ignoré ; puis un mouvement.
    camera.moves.notify_one();
    sleep(Duration::from_secs(24)).await;
    while events.try_recv().is_ok() {}
    camera.moves.notify_one();
    let alert = async {
        loop {
            if let Some(Event::Rang(notice)) = events.recv().await {
                return notice;
            }
        }
    };
    timeout(Duration::from_secs(5), alert)
        .await
        .expect("une alerte après le redémarrage");
    assert_eq!(camera.subscribed.load(Ordering::Relaxed), 1);
    assert!(RENEWED.load(Ordering::Relaxed) > renewed);
    // Supprimer la caméra referme l'abonnement chez elle.
    assert_eq!(LEFT.load(Ordering::Relaxed), 0);
    modules
        .edit(
            id,
            "cameras",
            Gesture::Delete,
            &json!({ "id": listed[0]["id"] }),
        )
        .await
        .unwrap();
    assert_eq!(LEFT.load(Ordering::Relaxed), 1);

    // Ni tapé, ni dans l'adresse du direct, le mot de passe n'est écrit au journal.
    let written = journal.since(0);
    let text = |entry: &Entry| format!("{} {}", entry.summary, entry.detail);
    let said = |what: &str| {
        written
            .iter()
            .filter(|entry| text(entry).contains(what))
            .count()
    };
    assert!(said("annonce") > 0);
    assert_eq!(said("interrompues"), 0, "un silence n'est pas une panne");
    assert!(
        written
            .iter()
            .any(|entry| text(entry).contains("@media/resolve"))
    );
    for entry in &written {
        assert!(!text(entry).contains("s3cret"), "{}", entry.summary);
    }
}
