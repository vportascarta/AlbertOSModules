//! Décrit un module compilé, comme le lirait un appareil, pour le magasin du site.
//!
//! `outils FICHIER.wasm` écrit en JSON sa version, la version d'AlbertOS qu'il demande, et
//! ses textes dans chaque langue du site.

use std::fs;
use std::path::Path;
use std::time::Duration;

use albertos_core::config::Config;
use albertos_core::database::Database;
use albertos_core::icon;
use albertos_core::journal::Journal;
use albertos_core::reminder::Reminders;
use albertos_host::{Contract, FieldKind, Limits, Manifest, Modules, SettingKind};
use anyhow::{Context, bail, ensure};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

/// Langues du site.
const LANGUAGES: [&str; 5] = ["fr", "en", "es", "it", "pt"];
/// Temps laissé à l'hôte pour compiler et décrire le module.
const PATIENCE: Duration = Duration::from_secs(60);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let file = std::env::args().nth(1).context("outils FICHIER.wasm")?;
    let mut read = Vec::new();
    let mut follows = String::new();
    for language in LANGUAGES {
        let (manifest, contract) = describe(Path::new(&file), language).await?;
        read.push((language, manifest));
        follows = contract.version;
    }
    println!("{:#}", catalog(&read, &follows)?);
    Ok(())
}

/// Description du module dans une langue, sans rien lui permettre.
async fn describe(file: &Path, language: &str) -> anyhow::Result<(Manifest, Contract)> {
    let folder = tempfile::tempdir()?;
    fs::copy(file, folder.path().join("module.wasm")).context("module introuvable")?;
    let (sender, _events) = mpsc::unbounded_channel();
    let database = Database::open(&folder.path().join("history.db"))?;
    let reminders = Reminders::open(database, sender.clone())?;
    let config = Config {
        language: language.to_owned(),
        ..Config::default()
    };
    let journal = Journal::default();
    let limits = Limits::default();
    let modules = Modules::new(folder.path(), &config, limits, sender, &journal, reminders)?;
    let watched = modules.clone();
    let watch = tokio::spawn(async move { watched.watch().await });
    let read = async {
        loop {
            if let Some(status) = modules.status().pop() {
                if let Some(error) = status.error {
                    bail!("module refusé : {error}");
                }
                if let (Some(manifest), Some(contract)) = (status.manifest, status.contract) {
                    return Ok((manifest, contract));
                }
            }
            sleep(Duration::from_millis(20)).await;
        }
    };
    let manifest = timeout(PATIENCE, read).await;
    watch.abort();
    manifest.context("le module ne s'est pas décrit")?
}

/// Réunit les descriptions de chaque langue en une seule.
fn catalog(read: &[(&str, Manifest)], contract: &str) -> anyhow::Result<Value> {
    let (_, first) = read.first().context("aucune langue")?;
    ensure!(
        !first.id.is_empty(),
        "le module ne dit pas son identifiant : « id », comme albertos.meteo"
    );
    ensure!(!first.version.is_empty(), "le module ne dit pas sa version");
    ensure!(
        first.icon.is_empty() || icon::find(&first.icon).is_some(),
        "icône inconnue : {}, voir docs/icones.md",
        first.icon
    );
    let every = |text: &dyn Fn(&Manifest) -> &str| -> Value {
        let texts = read
            .iter()
            .map(|(language, manifest)| ((*language).to_owned(), text(manifest).into()));
        texts.collect::<Map<_, _>>().into()
    };
    let hosts: Vec<Value> = first
        .hosts
        .iter()
        .enumerate()
        .map(|(place, access)| {
            let why = every(&|manifest| &manifest.hosts[place].why);
            json!({ "hote": access.host, "pourquoi": why })
        })
        .collect();
    let typed = first.settings.iter().any(|it| it.kind == SettingKind::Url);
    let mut fields = first.lists.iter().flat_map(|list| &list.fields);
    let listed = fields.any(|field| field.kind == FieldKind::Url);
    let mut described = Vec::new();
    for (language, manifest) in read {
        let mut manifest = serde_json::to_value(manifest)?;
        // L'appareil réunit lui-même les adresses, et n'appelle pas les outils d'ici.
        drop(manifest.as_object_mut().and_then(|it| it.remove("hosts")));
        for tool in manifest["tools"].as_array_mut().into_iter().flatten() {
            tool["parameters"] = json!({});
        }
        described.push((*language, manifest));
    }
    Ok(json!({
        "id": first.id,
        "version": first.version,
        // Les appareils d'avant la 0.11.0 ne lisent que ce numéro.
        "albertos": Contract::since(),
        "contrat": contract,
        "nom": every(&|manifest| &manifest.name),
        "description": every(&|manifest| &manifest.description),
        "hotes": hosts,
        // L'adresse saisie par la personne sera permise aussi.
        "adresse": typed || listed,
        // Étiquette « Média » : le module remplit la page Média ou y ouvre un direct.
        "media": first.media.open || first.media.source.is_some(),
        // Ce que le module dit de lui-même : le magasin le montre avant d'installer.
        "manifeste": merge(&described),
        "dessin": icon::find(&first.icon).map(|it| json!({ "trait": it.stroke, "plein": it.fill })),
    }))
}

/// Réunit la même description lue en plusieurs langues : un texte qui change d'une langue à
/// l'autre devient un objet, une langue par clé.
fn merge(read: &[(&str, Value)]) -> Value {
    let Some((_, first)) = read.first() else {
        return Value::Null;
    };
    if read.iter().all(|(_, value)| value == first) {
        return first.clone();
    }
    let inside = |pick: &dyn Fn(&Value) -> Value| -> Value {
        let each = read
            .iter()
            .map(|(language, value)| (*language, pick(value)));
        merge(&each.collect::<Vec<_>>())
    };
    match first {
        Value::Object(fields) => {
            let fields = fields.keys();
            let fields = fields.map(|key| (key.clone(), inside(&|value| value[key].clone())));
            fields.collect::<Map<_, _>>().into()
        }
        Value::Array(items) => {
            let places = 0..items.len();
            let items = places.map(|place| inside(&|value| value[place].clone()));
            items.collect::<Vec<_>>().into()
        }
        _ => {
            let texts = read.iter();
            let texts = texts.map(|(language, text)| ((*language).to_owned(), text.clone()));
            texts.collect::<Map<_, _>>().into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_description_reunie_se_relit_dans_chaque_langue() {
        let source = json!({
            "id": "a.bus", "version": "1.0.0", "name": { "fr": "Bus", "en": "Coach" }, "icon": "bus",
            "description": { "fr": "Horaires", "en": "Timetable" }, "category": "info",
            "permissions": [{ "name": "http", "hosts": [
                { "host": "a.ca", "why": { "fr": "Lire", "en": "Read" } }, "https://* media"] }],
            "tools": [{ "name": "next", "title": { "fr": "Prochain", "en": "Next" },
                        "description": "x", "parameters": {} }],
        });
        let read = ["fr", "en"].map(|language| {
            let manifest = Manifest::parse(&source.to_string(), language).unwrap();
            (language, manifest)
        });
        let sheet = catalog(&read, "1.0.0").unwrap();
        for (language, manifest) in &read {
            let again = Manifest::parse(&sheet["manifeste"].to_string(), language).unwrap();
            assert_eq!(again, *manifest, "{language}");
        }
        assert!(sheet["dessin"]["trait"].is_string());
    }
}
