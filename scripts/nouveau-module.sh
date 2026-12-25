#!/bin/sh
# Crée le squelette d'un module : scripts/nouveau-module.sh NOM ["Nom affiché"]
# La suite est dans docs/modules.md.
set -eu
nom=${1:?usage : scripts/nouveau-module.sh nom-du-module [« Nom affiché »]}
affiche=${2:-$nom}
racine=$(cd "$(dirname "$0")/.." && pwd)
echo "$nom" | grep -qE '^[a-z][a-z0-9-]{0,20}$' ||
    { echo "Nom invalide : des minuscules, chiffres et tirets, 21 au plus." >&2; exit 1; }
case $affiche in *[\"\\\&/]*) echo "Nom affiché : sans guillemet, barre ni « & »." >&2; exit 1 ;; esac
dossier=$racine/modules/$nom
[ ! -e "$dossier" ] || { echo "$dossier existe déjà." >&2; exit 1; }
mkdir -p "$dossier/src"
type=$(echo "$nom" | awk -F- '{ for (i = 1; i <= NF; i++) printf "%s%s", toupper(substr($i, 1, 1)), substr($i, 2) }')

cat > "$dossier/Cargo.toml" <<FIN
[package]
name = "$nom"
description = "$affiche"
version = "0.1.0"
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
serde_json = { workspace = true }
wit-bindgen = { workspace = true }

[lints]
workspace = true
FIN

sed -e "s/@TYPE@/$type/g" -e "s/@ID@/albertos.$nom/g" -e "s/@NOM@/$affiche/g" > "$dossier/src/lib.rs" <<'FIN'
//! @NOM@, module d'AlbertOS.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "../../wit", world: "module" });
}

use std::cell::RefCell;

use bindings::{Guest, Reply};
use serde_json::{Value, json};

thread_local! {
    /// Réglages reçus par `configure` ; le module garde sa mémoire entre les appels.
    static GREETING: RefCell<String> = const { RefCell::new(String::new()) };
}

struct @TYPE@;

impl Guest for @TYPE@ {
    fn describe() -> String {
        json!({
            // Le même d'une version à l'autre : il relie une mise à jour à ses réglages.
            "id": "@ID@",
            // Un texte montré à la personne peut être donné dans plusieurs langues :
            // { "fr": "Ville", "en": "City" }
            "name": "@NOM@",
            "version": env!("CARGO_PKG_VERSION"),
            // Première version d'AlbertOS où le module marche.
            "albertos": "0.8.0",
            "description": "À compléter : une phrase pour la page d'administration.",
            // Hôtes à approuver, chacun avec sa raison :
            // { "host": "api.exemple.ca", "why": "Lire les horaires" }
            "hosts": [],
            "settings": [
                { "key": "greeting", "label": "Mot d'accueil", "default": "Bonjour" },
            ],
            "refresh_seconds": 300,
            "tools": [{
                "name": "greet",
                "title": "Saluer",
                "description": "Salue une personne. À utiliser quand on demande de dire bonjour à quelqu'un.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Prénom de la personne" }
                    },
                    "required": ["name"]
                }
            }]
        })
        .to_string()
    }

    fn configure(config: String) -> Result<(), String> {
        let config = parse(&config)?;
        let greeting = config["greeting"].as_str().unwrap_or_default().trim();
        if greeting.is_empty() {
            return Err("indique un mot d'accueil".to_owned());
        }
        GREETING.set(greeting.to_owned());
        Ok(())
    }

    fn call(tool: String, args: String) -> Result<Reply, String> {
        let args = parse(&args)?;
        match tool.as_str() {
            "greet" => {
                let name = args["name"].as_str().unwrap_or_default().trim();
                if name.is_empty() {
                    return Err("il manque le prénom".to_owned());
                }
                let text = greet(name);
                Ok(Reply {
                    widgets: json!([{ "type": "text", "title": "@NOM@", "body": text }]).to_string(),
                    summary: text,
                })
            }
            _ => Err(format!("outil inconnu : {tool}")),
        }
    }

    fn refresh() -> Result<String, String> {
        let tile = json!([{ "type": "kpi", "title": "@NOM@", "value": GREETING.with_borrow(Clone::clone) }]);
        Ok(tile.to_string())
    }

    fn on_action(_id: String) -> Result<(), String> {
        Ok(())
    }

    fn on_message(_socket: u32, _message: String) -> bool {
        false
    }

    fn on_close(_socket: u32) {}
}

bindings::export!(@TYPE@ with_types_in bindings);

fn parse(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(|error| format!("réponse illisible : {error}"))
}

fn greet(name: &str) -> String {
    format!("{}, {name} !", GREETING.with_borrow(Clone::clone))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salue() {
        GREETING.set("Bonsoir".to_owned());
        assert_eq!(greet("Léa"), "Bonsoir, Léa !");
    }
}
FIN
# Ajoute le module à l'espace de travail, dans l'ordre alphabétique.
membres=$(sed -n 's/^members = \[\(.*\)\]$/\1/p' "$racine/modules/Cargo.toml" | tr -d '" ' | tr ',' '\n')
liste=$(printf '%s\n%s\n' "$membres" "$nom" | sort -u | sed 's/.*/"&"/' | paste -sd, | sed 's/,/, /g')
sed -i "s/^members = .*/members = [$liste]/" "$racine/modules/Cargo.toml"
cat > "$dossier/nouveautes.json" <<'FIN'
{
  "0.1.0": {
    "fr": ["À écrire."],
    "en": [],
    "es": [],
    "it": [],
    "pt": []
  }
}
FIN
# La longueur du nom change les retours à la ligne.
cargo fmt --manifest-path "$racine/modules/Cargo.toml" -p "$nom"
echo "Écris ce qu'il fait dans modules/$nom/nouveautes.json, puis : scripts/version.py $nom 0.1.0"
echo "Module créé dans modules/$nom. Compile-le puis essaie-le :"
echo "  scripts/essayer-module.sh $nom greet '{\"name\":\"Léa\"}'"
