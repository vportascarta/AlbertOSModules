//! Le module Agenda, le premier que chacun a pour soi : deux personnes, chacune son agenda.
//!
//! Compile d'abord `scripts/build-modules.sh agenda`.

use std::collections::BTreeMap;
use std::time::Duration;

use albertos_core::Event;
use albertos_core::config::{Config, Module};
use albertos_core::database::Database;
use albertos_core::journal::Journal;
use albertos_core::people::{Who, copy_for};
use albertos_core::reminder::Reminders;
use albertos_core::tool::ToolProvider;
use albertos_host::{Gesture, Limits, Modules, State, digest};
use jiff::{Timestamp, ToSpan};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

const ID: &str = "albertos.agenda";
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../modules/dist/agenda.wasm");

/// Sert à chaque chemin un agenda d'un seul rendez-vous, dans vingt minutes, qui porte ce nom.
async fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = vec![0; 4096];
            let size = stream.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..size]).into_owned();
            let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
            let start = Timestamp::now().checked_add(20.minutes()).unwrap();
            let name = path.trim_matches('/');
            let body = if name == "page" {
                "<html></html>".to_owned()
            } else {
                format!(
                    "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Agenda de {name}\r\nBEGIN:VEVENT\r\nUID:{name}\r\nDTSTART:{}\r\nDURATION:PT30M\r\nSUMMARY:Secret de {name}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
                    start.strftime("%Y%m%dT%H%M%SZ")
                )
            };
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
            let answer = head + &body;
            drop(stream.write_all(answer.as_bytes()).await);
        }
    });
    address
}

fn person(id: &str) -> Who {
    Who::Person {
        id: id.to_owned(),
        admin: id == "lea",
    }
}

/// Attend que les deux exemplaires marchent.
async fn running(modules: &Modules) {
    let ready = async {
        while modules
            .status()
            .iter()
            .filter(|one| one.state == State::Running)
            .count()
            < 2
        {
            sleep(Duration::from_millis(20)).await;
        }
    };
    let ready = timeout(Duration::from_secs(20), ready).await;
    ready.unwrap_or_else(|_| panic!("{:?}", modules.status()));
}

/// Donne à `name` son agenda, après un refus pour une adresse qui n'en est pas un.
async fn follow(modules: &Modules, address: &str, name: &str) {
    let copy = copy_for(ID, name);
    let form =
        |path: &str| json!({ "values": { "url": format!("http://{address}/{path}"), "name": "" } });
    let edit = async |gesture, form: &Value| {
        let edited = modules.edit(&copy, "agendas", gesture, form).await;
        edited.map(|edited| edited.answer)
    };
    let refused = edit(Gesture::Check, &form("page")).await.unwrap_err();
    assert!(refused.message().contains("iCal"), "{refused}");
    let checked = edit(Gesture::Check, &form(name)).await.unwrap();
    assert_eq!(checked["values"]["name"], format!("Agenda de {name}"));
    println!("{}", checked["note"]);
    edit(Gesture::Save, &json!({ "values": checked["values"] }))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn chacun_a_son_agenda() {
    let folder = tempfile::tempdir().unwrap();
    // Les données de chacun vont à côté du dossier des modules.
    let place = folder.path().join("modules");
    std::fs::create_dir(&place).unwrap();
    std::fs::copy(FILE, place.join(format!("{ID}.wasm"))).unwrap();
    let on = Module {
        enabled: true,
        approved: digest(&std::fs::read(FILE).unwrap()),
        permissions: BTreeMap::from([(
            "notifications".to_owned(),
            albertos_core::config::Consent::Granted,
        )]),
        ..Module::default()
    };
    let ids = [ID.to_owned(), copy_for(ID, "lea"), copy_for(ID, "tom")];
    let config = Config {
        modules: ids.into_iter().map(|id| (id, on.clone())).collect(),
        ..Config::default()
    };
    let (sender, mut events) = mpsc::unbounded_channel();
    let journal = Journal::default();
    let database = Database::open(&folder.path().join("history.db")).unwrap();
    let reminders = Reminders::open(database, sender.clone()).unwrap();
    let modules = Modules::new(
        &place,
        &config,
        Limits::default(),
        sender,
        &journal,
        reminders.clone(),
    )
    .unwrap();
    let watched = modules.clone();
    tokio::spawn(async move { watched.watch().await });
    running(&modules).await;

    let address = server().await;
    for name in ["lea", "tom"] {
        follow(&modules, &address, name).await;
        running(&modules).await;
    }

    let ask = async |who: &Who| {
        let nothing = json!({});
        let answer = modules.call(who, "albertos_agenda__events", &nothing);
        answer.await.map(|answer| answer.summary)
    };
    for (name, other) in [("lea", "tom"), ("tom", "lea")] {
        // L'enregistrement relance le module : il répond une fois revenu.
        let answered = async {
            loop {
                match ask(&person(name)).await {
                    Ok(answer) => return answer,
                    Err(_) => sleep(Duration::from_millis(50)).await,
                }
            }
        };
        let answer = timeout(Duration::from_secs(20), answered).await.unwrap();
        println!("{answer}");
        assert!(answer.contains(&format!("Secret de {name}")), "{answer}");
        assert!(!answer.contains(&format!("Secret de {other}")), "{answer}");
    }
    // Ni un invité, ni qui n'a pas pris le module.
    for who in [Who::Guest, person("eve")] {
        assert_eq!(modules.specs(&who).len(), 0);
        ask(&who).await.unwrap_err();
    }

    // Chacun a son rappel, et sa tuile.
    let mut tiles = BTreeMap::new();
    let both = async {
        while tiles.len() < 2 || reminders.list().len() < 2 {
            if let Some(Event::Tile {
                module, widgets, ..
            }) = events.recv().await
            {
                let text = serde_json::to_string(&widgets).unwrap();
                if text.contains("Secret") {
                    tiles.insert(module, text);
                }
            }
        }
    };
    timeout(Duration::from_secs(30), both).await.unwrap();
    for name in ["lea", "tom"] {
        assert!(tiles[&copy_for(ID, name)].contains(&format!("Secret de {name}")));
        let all = reminders.list().into_iter();
        let mine: Vec<_> = all.filter(|item| item.owner == name).collect();
        assert_eq!(mine.len(), 1);
        assert!(
            mine[0].title.starts_with(&format!("Secret de {name}, à ")),
            "{}",
            mine[0].title
        );
    }
}
