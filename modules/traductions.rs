//! Script de compilation des modules traduits : écrit `tr`, `all` et `speak` d'après
//! `lang/<langue>/LC_MESSAGES/<module>.po`. Un dossier de plus est une langue de plus.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

const CODE: &str = r"
use std::cell::Cell;

thread_local! {
    /// Rang de la langue de l'appareil ; le français sert de repli.
    static CURRENT: Cell<usize> = const { Cell::new(SOURCE) };
}

/// Règle la langue d'après le code donné par l'hôte.
pub fn speak(code: &str) {
    let base = code.split(['-', '_']).next().unwrap_or_default();
    let place = LANGUAGES.iter().position(|(known, _)| *known == base);
    CURRENT.set(place.unwrap_or(SOURCE));
}

fn find(place: usize, text: &'static str) -> &'static str {
    let texts = LANGUAGES[place].1;
    texts
        .binary_search_by_key(&text, |(source, _)| source)
        .map_or(text, |place| texts[place].1)
}

/// Texte dans la langue de l'appareil.
pub fn tr(text: &'static str) -> &'static str {
    find(CURRENT.get(), text)
}

/// Texte dans toutes les langues, pour la description du module.
pub fn all(text: &'static str) -> serde_json::Value {
    let texts = LANGUAGES.iter().enumerate();
    texts.map(|(place, (code, _))| ((*code).to_owned(), serde_json::Value::from(find(place, text)))).collect()
}
";

fn main() {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../lang");
    println!("cargo::rerun-if-changed={}", folder.display());
    let file = format!("LC_MESSAGES/{}.po", env::var("CARGO_PKG_NAME").unwrap());
    let mut languages: Vec<String> = fs::read_dir(&folder)
        .expect("le dossier lang/ existe")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| folder.join(name).join(&file).exists())
        .collect();
    languages.sort();
    let source = languages.iter().position(|code| code == "fr");
    let mut code = format!(
        "const SOURCE: usize = {};\n",
        source.expect("lang/fr est la langue de repli")
    );
    code.push_str("static LANGUAGES: &[(&str, &[(&str, &str)])] = &[\n");
    for language in languages {
        let path = folder.join(&language).join(&file);
        let catalog = rspolib::pofile(path.to_str().unwrap()).expect("un fichier .po valide");
        let entries = catalog.entries.into_iter();
        let mut texts: Vec<(String, String)> = entries
            .filter_map(|entry| Some((entry.msgid, entry.msgstr.filter(|text| !text.is_empty())?)))
            .collect();
        // La recherche est dichotomique.
        texts.sort();
        writeln!(code, "({language:?}, &{texts:?}),").unwrap();
    }
    code.push_str("];\n");
    code.push_str(CODE);
    let output = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&output).join("traductions.rs"), code).unwrap();
}
