#!/bin/sh
# Crée le squelette d'un module, projet à part dans son dossier :
#   scripts/nouveau-module.sh NOM ["Nom affiché" [rust|javascript|python]]
# La suite est dans docs/modules.md.
set -eu
nom=${1:?usage : scripts/nouveau-module.sh nom-du-module [« Nom affiché » [langage]]}
affiche=${2:-$nom}
langage=${3:-rust}
case $langage in rust|javascript|python) ;; *) echo "Langage : rust, javascript ou python." >&2; exit 1 ;; esac
racine=$(cd "$(dirname "$0")/.." && pwd)
echo "$nom" | grep -qE '^[a-z][a-z0-9-]{0,20}$' ||
    { echo "Nom invalide : des minuscules, chiffres et tirets, 21 au plus." >&2; exit 1; }
case $affiche in *[\"\\\&/]*) echo "Nom affiché : sans guillemet, barre ni « & »." >&2; exit 1 ;; esac
dossier=$racine/modules/$nom
[ ! -e "$dossier" ] || { echo "$dossier existe déjà." >&2; exit 1; }
mkdir -p "$dossier/wit"
# Vers la version en cours, et non vers wit/module.wit : le module garde la sienne quand elle change.
ln -s "../../../wit/$(readlink "$racine/wit/module.wit")" "$dossier/wit/module.wit"
modes() { # Mode d'emploi, une page par langue : le magasin y mène.
    for langue in "" .en .es .it .pt; do printf '# %s\n' "$affiche" > "$dossier/README$langue.md"; done
}
nouveautes() {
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
}
fini() { # OUTIL, ARGUMENTS
    echo "Module créé dans modules/$nom. Écris son mode d'emploi dans README.md et ses traductions, ce qu'il fait dans son nouveautes.json, puis : scripts/version.py $nom 0.1.0"
    echo "Compile-le puis essaie-le :"
    echo "  scripts/essayer-module.sh $nom $1 '$2'"
}

# JavaScript ou Python : l'exemple du langage, à transformer.
if [ "$langage" != rust ]; then
    cp "$racine/exemples/$langage"/* "$dossier/"
    sed -i "s/exemple\.jours-feries/albertos.$nom/; s/\"jours-feries\"/\"$nom\"/; s/jours-feries\.wasm/module.wasm/; s/\([\" ]version\"\{0,1\}: \)\"1\.0\.0\"/\1\"0.1.0\"/" "$dossier"/*.*
    if [ "$langage" = javascript ]; then
        commandes='[ -d node_modules ] || npm ci --silent 2>/dev/null || npm install --silent
npm run --silent build
cp module.wasm "$1"'
        controle='node --check module.js'
    else
        commandes='if [ -z "${COMPONENTIZE_PY:-}" ] && [ ! -d .venv ]; then
    python3 -m venv .venv
    .venv/bin/pip install --quiet -r requirements.txt
fi
"${COMPONENTIZE_PY:-.venv/bin/componentize-py}" -d wit/module.wit -w module \
    componentize --stub-wasi module -o "$1"'
        controle='python3 -m py_compile module.py'
    fi
    printf '#!/bin/sh\n# Compile ce module : ./compiler.sh FICHIER.wasm (chemin complet)\nset -eu\ncd "$(dirname "$0")"\n%s\n' "$commandes" > "$dossier/compiler.sh"
    printf '#!/bin/sh\n# Contrôle ce module. Ajoute ici ses essais.\nset -eu\ncd "$(dirname "$0")"\n%s\n' "$controle" > "$dossier/verifier.sh"
    chmod +x "$dossier/compiler.sh" "$dossier/verifier.sh"
    nouveautes
    modes
    fini next_holidays '{}'
    exit
fi
mkdir "$dossier/src"
type=$(echo "$nom" | awk -F- '{ for (i = 1; i <= NF; i++) printf "%s%s", toupper(substr($i, 1, 1)), substr($i, 2) }')

cat > "$dossier/Cargo.toml" <<FIN
[package]
name = "$nom"
description = "$affiche"
version = "0.1.0"
edition = "2024"
rust-version = "1.98"
license = "GPL-3.0-only"
publish = false

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
serde_json = { version = "1", default-features = false, features = ["std"] }
wit-bindgen = { version = "0.64", default-features = false, features = ["macros", "realloc"] }

[lints.clippy]
pedantic = { level = "warn", priority = -1 }

[profile.release]
# Un module se télécharge et se compile sur l'appareil : la taille compte.
opt-level = "s"
lto = true
codegen-units = 1
strip = true
panic = "abort"

# Projet à part : son verrou, ses dépendances et sa compilation ne regardent que lui.
[workspace]
FIN
cat > "$dossier/compiler.sh" <<FIN
#!/bin/sh
# Compile ce module : ./compiler.sh FICHIER.wasm (chemin complet)
set -eu
cd "\$(dirname "\$0")"
cargo build --quiet --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/$(echo "$nom" | tr - _).wasm "\$1"
FIN
cat > "$dossier/verifier.sh" <<'FIN'
#!/bin/sh
# Contrôle ce module : mise en forme, règles et essais.
set -eu
cd "$(dirname "$0")"
cargo fmt --check
cargo clippy --quiet --target wasm32-wasip2 -- -D warnings
cargo test --quiet
FIN
chmod +x "$dossier/compiler.sh" "$dossier/verifier.sh"

sed -e "s/@TYPE@/$type/g" -e "s/@ID@/albertos.$nom/g" -e "s/@NOM@/$affiche/g" > "$dossier/src/lib.rs" <<'FIN'
//! @NOM@, module d'AlbertOS.

#[allow(clippy::pedantic, reason = "code généré")]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "module" });
}

use std::cell::RefCell;

use bindings::exports::albertos::module::guest::{Guest, Outcome, Reply};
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
            "description": "À compléter : une phrase pour la page d'administration.",
            // Ce que la personne lui permet, chaque demande avec sa raison :
            // { "name": "http", "why": "Lire les horaires", "hosts": ["api.exemple.ca"] }
            "permissions": [],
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
                    images: Vec::new(),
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
nouveautes
modes
# La longueur du nom change les retours à la ligne.
cargo fmt --manifest-path "$dossier/Cargo.toml"
fini greet '{"name":"Léa"}'
