//! Le module Balados devant un vrai flux : il s'ajoute, se parcourt et s'écoute, chapitres
//! compris.
//!
//! Compile d'abord `scripts/build-modules.sh balados`, puis le décodeur :
//! `cargo build -p albertos-decoder`, dans `AlbertOSCore`. Demande `ffmpeg` et Internet.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use albertos_core::Error;
use albertos_core::config::{Config, Module};
use albertos_core::database::Database;
use albertos_core::journal::Journal;
use albertos_core::media::{Genre, Order, Origin, State as Progress};
use albertos_core::reminder::Reminders;
use albertos_core::voice::{Lane, Speaker};
use albertos_host::{Gesture, Limits, Modules, State, digest};
use albertos_media::catalog::{Catalog, Provider};
use albertos_media::decoder::Decoder;
use albertos_media::player::Player;
use albertos_media::shelf::Shelf;
use albertos_media::studio::Studio;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};
use wyoming::AudioFormat;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const ID: &str = "albertos.balados";
/// Flux du projet Podcasting 2.0, dont chaque épisode a des chapitres.
const FEED: &str = "https://feeds.podcastindex.org/pc20.xml";

/// Prend le son à sa vitesse, sans le faire entendre.
struct Mute;

#[async_trait::async_trait]
impl Speaker for Mute {
    async fn play(
        &self,
        _: Lane,
        mut audio: mpsc::Receiver<(AudioFormat, Vec<u8>)>,
    ) -> Result<(), Error> {
        while let Some((format, sound)) = audio.recv().await {
            let frames = sound.len() / 2 / usize::from(format.channels);
            let seconds = u32::try_from(frames).map_or(0.0, f64::from) / f64::from(format.rate);
            sleep(Duration::from_secs_f64(seconds)).await;
        }
        Ok(())
    }
}

async fn running(modules: &Modules) {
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
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande Internet, ffmpeg et le décodeur d'AlbertOSCore"]
async fn un_balado_s_ajoute_et_s_ecoute_par_chapitres() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(format!("{ID}.wasm"));
    std::fs::copy(Path::new(ROOT).join("modules/dist/balados.wasm"), &file).unwrap();
    let module = Module {
        enabled: true,
        approved: digest(&std::fs::read(&file).unwrap()),
        hosts: vec![
            "https://* http media".to_owned(),
            "http://* media".to_owned(),
        ],
        ..Module::default()
    };
    let config = Config {
        modules: BTreeMap::from([(ID.to_owned(), module)]),
        ..Config::default()
    };
    let (sender, _events) = mpsc::unbounded_channel();
    let database = Database::open(&folder.path().join("history.db")).unwrap();
    let modules = Modules::new(
        folder.path(),
        &config,
        Limits::default(),
        sender.clone(),
        &Journal::default(),
        Reminders::open(database.clone(), sender).unwrap(),
    )
    .unwrap();
    let program = PathBuf::from(ROOT).join("../AlbertOSCore/target/debug/albertos-decoder");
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
    running(&modules).await;

    // Vérifier dit ce qu'est le flux ; une page ordinaire est refusée.
    let form = |url: &str| json!({ "values": { "url": url, "title": "" } });
    let page = form("https://www.example.com/");
    let refused = modules.edit(ID, "shows", Gesture::Check, &page).await;
    assert!(refused.unwrap_err().message().contains("flux RSS"));
    let checked = modules.edit(ID, "shows", Gesture::Check, &form(FEED)).await;
    let checked = checked.unwrap().answer;
    println!("{}", checked["note"]);
    assert_eq!(checked["values"]["title"], "Podcasting 2.0");
    let save = json!({ "values": checked["values"] });
    modules
        .edit(ID, "shows", Gesture::Save, &save)
        .await
        .unwrap();
    let again = modules.edit(ID, "shows", Gesture::Save, &save).await;
    assert!(again.unwrap_err().message().contains("déjà"));
    running(&modules).await;

    // Un dossier par balado, puis ses épisodes.
    let home = modules.browse(ID, "", 0).await.unwrap();
    assert_eq!((home.items.len(), home.items[0].folder), (1, true));
    let episodes = modules.browse(ID, &home.items[0].id, 0).await.unwrap();
    assert_eq!((episodes.items.len(), episodes.more), (50, true));
    let last = &episodes.items[0];
    println!("{} | {}", last.title, last.subtitle);
    let found = modules.search(ID, "podcasting 2.0", 0).await.unwrap();
    assert_eq!(found.items[0].id, last.id);

    catalog
        .open(&Origin {
            source: ID.to_owned(),
            item: last.id.clone(),
        })
        .await
        .unwrap();
    let mut watch = player.watch();
    let playing = watch.wait_for(|playing| {
        let sound = playing.sound.as_ref();
        sound.is_some_and(|now| now.state == Progress::Playing && now.position > 2.0)
    });
    let now = timeout(Duration::from_secs(40), playing)
        .await
        .unwrap_or_else(|_| panic!("{:?}", player.now()))
        .unwrap()
        .sound
        .clone()
        .unwrap();
    println!("{} chapitres, {:?} s", now.chapters.len(), now.length);
    assert_eq!(now.genre, Genre::Podcast);
    assert!(now.chapters.len() > 3);
    player.order(Order::Next);
    let second = watch.wait_for(|playing| {
        let sound = playing.sound.as_ref();
        sound.is_some_and(|now| now.chapter() == Some(1) && now.state == Progress::Playing)
    });
    timeout(Duration::from_secs(40), second)
        .await
        .expect("le chapitre suivant")
        .unwrap();
}
