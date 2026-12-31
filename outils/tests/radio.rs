//! Le module Radios devant le vrai Radio Browser : une station se cherche, s'ouvre et s'entend.
//!
//! Compile d'abord `scripts/build-modules.sh radio`, puis le décodeur :
//! `cargo build -p albertos-decoder`, dans `AlbertOSCore`. Demande `ffmpeg` et Internet.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use albertos_core::Error;
use albertos_core::config::{Config, Consent, Module, Position};
use albertos_core::database::Database;
use albertos_core::journal::Journal;
use albertos_core::media::{Order, State as Progress};
use albertos_core::reminder::Reminders;
use albertos_core::voice::{Lane, Speaker};
use albertos_host::{Limits, Modules, State, digest};
use albertos_media::catalog::{Catalog, Provider};
use albertos_media::decoder::Decoder;
use albertos_media::player::Player;
use albertos_media::shelf::Shelf;
use albertos_media::studio::Studio;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};
use wyoming::AudioFormat;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Écoute à la vitesse du son, et retient le plus fort de ce qui est passé.
#[derive(Default)]
struct Ear {
    loudest: AtomicU64,
}

#[async_trait::async_trait]
impl Speaker for Ear {
    async fn play(
        &self,
        _: Lane,
        mut audio: mpsc::Receiver<(AudioFormat, Vec<u8>)>,
    ) -> Result<(), Error> {
        while let Some((format, sound)) = audio.recv().await {
            let peak = sound
                .as_chunks::<2>()
                .0
                .iter()
                .map(|sample| u64::from(i16::from_le_bytes(*sample).unsigned_abs()));
            self.loudest
                .fetch_max(peak.max().unwrap_or(0), Ordering::Relaxed);
            let frames = sound.len() / 2 / usize::from(format.channels);
            let seconds = u32::try_from(frames).map_or(0.0, f64::from) / f64::from(format.rate);
            sleep(Duration::from_secs_f64(seconds)).await;
        }
        Ok(())
    }
}

/// Une maison dont on ne sait que le pays.
fn canada() -> Position {
    Position {
        country: "CA".to_owned(),
        ..Position::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande Internet, ffmpeg et le décodeur d'AlbertOSCore"]
async fn une_station_se_cherche_et_s_entend() {
    let folder = tempfile::tempdir().unwrap();
    let id = "albertos.radio";
    let file = folder.path().join(format!("{id}.wasm"));
    std::fs::copy(Path::new(ROOT).join("modules/dist/radio.wasm"), &file).unwrap();
    let module = Module {
        enabled: true,
        approved: digest(&std::fs::read(&file).unwrap()),
        hosts: [
            "de1.api.radio-browser.info http",
            "fi1.api.radio-browser.info http",
            "all.api.radio-browser.info http",
            "https://* media",
            "http://* media",
        ]
        .map(str::to_owned)
        .to_vec(),
        permissions: BTreeMap::from([("location".to_owned(), Consent::Approximate)]),
        ..Module::default()
    };
    let config = Config {
        modules: BTreeMap::from([(id.to_owned(), module)]),
        position: Some(canada()),
        ..Config::default()
    };
    let (sender, _events) = mpsc::unbounded_channel();
    let database = Database::open(&folder.path().join("history.db")).unwrap();
    let journal = Journal::default();
    let modules = Modules::new(
        folder.path(),
        &config,
        Limits::default(),
        sender.clone(),
        &journal,
        Reminders::open(database.clone(), sender).unwrap(),
    )
    .unwrap();
    let program = PathBuf::from(ROOT).join("../AlbertOSCore/target/debug/albertos-decoder");
    let decoder = Decoder::new(folder.path().join("cameras.json")).with_program(program);
    let (ear, shelf) = (Arc::new(Ear::default()), Shelf::new(database));
    let speaker = Arc::clone(&ear) as Arc<dyn Speaker>;
    let player = Player::new(decoder.clone(), speaker, shelf.clone());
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
    assert_eq!(modules.shops()[0].title, "Radios");

    // Le pays vient de la position de la maison.
    let folders = catalog.browse(id, "", 0).await.unwrap();
    let mut titles = folders.items.iter().map(|entry| entry.title.as_str());
    assert!(titles.any(|title| title == "Les plus écoutées du pays"));

    // Une station en HLS, puis une derrière une redirection.
    for name in ["Radio Canada Ici Musique", "ICI Musique - Montreal"] {
        let found = catalog.search(id, name).await;
        let found = found.unwrap_or_else(|error| panic!("{error} {:?}", journal.since(0)));
        let (shop, entry) = found.into_iter().next().expect("une station");
        ear.loudest.store(0, Ordering::Relaxed);
        catalog
            .open(&albertos_core::media::Origin {
                source: shop.id,
                item: entry.id,
            })
            .await
            .unwrap();
        let mut watch = player.watch();
        let heard = watch.wait_for(|playing| {
            playing
                .sound
                .as_ref()
                .is_some_and(|now| now.state == Progress::Playing && now.position > 5.0)
        });
        let now = timeout(Duration::from_secs(40), heard)
            .await
            .unwrap_or_else(|_| panic!("{name} : {:?}", player.now()))
            .unwrap()
            .sound
            .clone()
            .unwrap();
        println!("{} | {} | {}", entry.title, now.title, now.subtitle);
        assert!(now.live && now.length.is_none());
        let peak = ear.loudest.load(Ordering::Relaxed);
        assert!(peak > 300, "{name} : du silence ({peak})");
        player.order(Order::Stop);
    }
}
