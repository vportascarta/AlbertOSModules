//! Vérifie que chaque texte du code est au catalogue, et traduit.
//!
//! `ALBERTOS_TRADUCTIONS=1 cargo test --test traductions`, dans `outils/`, y ajoute les textes nouveaux et en
//! retire les anciens. Il reste à traduire les `msgstr` vides.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// Pluriel de chaque texte du code, absent s'il n'a qu'une forme.
type Texts = BTreeMap<String, Option<String>>;

/// Langues de tout module de ce dépôt.
const LANGUAGES: [&str; 5] = ["fr", "en", "es", "it", "pt"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn files(folder: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, extension, found);
        } else if path.extension().is_some_and(|known| known == extension) {
            found.push(path);
        }
    }
}

/// Lit un texte entre guillemets au début de `code` ; rend aussi ce qui le suit.
fn literal(code: &str) -> Option<(String, &str)> {
    let code = code.trim_start().strip_prefix('"')?;
    let mut text = String::new();
    let mut letters = code.char_indices();
    while let Some((place, letter)) = letters.next() {
        match letter {
            '"' => return Some((text, &code[place + 1..])),
            '\\' => match letters.next()?.1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                // Fin de ligne échappée : la suite commence au premier mot.
                '\n' => {
                    let rest = letters.as_str();
                    let blank = rest.len() - rest.trim_start().len();
                    let end = code.len() - rest.len() + blank;
                    while letters.offset() < end {
                        letters.next();
                    }
                }
                other => text.push(other),
            },
            other => text.push(other),
        }
    }
    None
}

/// Textes donnés aux appels `call` dans `code`.
fn calls(code: &str, call: &str, plural: bool, separator: char, found: &mut Texts) {
    for (place, _) in code.match_indices(call) {
        // `include_str!(` finit aussi par `tr!(`, et `at(` par `t(`.
        if code[..place]
            .ends_with(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '.'))
        {
            continue;
        }
        if code[..place].ends_with("function ") {
            continue;
        }
        let mut rest = &code[place + call.len()..];
        if plural && separator == ',' {
            // Le nombre vient d'abord, et peut contenir des virgules ; pas de guillemets.
            rest = &rest[rest.find('"').expect("trn! demande deux textes")..];
        }
        let Some((one, rest)) = literal(rest) else {
            continue;
        };
        let other = rest.trim_start().strip_prefix(separator).and_then(literal);
        let other = other.filter(|_| plural).map(|(other, _)| other);
        assert!(other.is_some() || !plural || separator == '|', "{one}");
        found.insert(one, other);
    }
}

/// Textes d'un module, donnés à `tr` ou, dans sa description, à `all`.
fn module(name: &str) -> Texts {
    let mut paths = Vec::new();
    files(
        &root().join("modules").join(name).join("src"),
        "rs",
        &mut paths,
    );
    let mut found = Texts::new();
    for path in paths {
        let code = fs::read_to_string(path).unwrap();
        calls(&code, "tr(", false, ',', &mut found);
        calls(&code, "all(", false, ',', &mut found);
    }
    found
}

/// Noms ou rangs entre accolades.
fn values(text: &str) -> BTreeSet<&str> {
    let parts = text.split('{').skip(1);
    parts.filter_map(|part| part.split('}').next()).collect()
}

fn quote(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace('\n', "\\n").replace('\t', "\\t"))
}

/// Compare les textes d'un module à chaque fichier de son dossier `lang/`.
fn check(texts: &Texts, module: &str) {
    for language in LANGUAGES {
        compare(texts, module, language);
    }
}

fn compare(texts: &Texts, module: &str, language: &str) {
    let path = root().join(format!("modules/{module}/lang/{language}.po"));
    let catalog = rspolib::pofile(path.to_str().unwrap()).unwrap();
    let known: BTreeMap<&str, Vec<&str>> = catalog
        .entries
        .iter()
        .map(|entry| {
            let texts = match entry.msgid_plural {
                Some(_) => entry.msgstr_plural.iter().map(String::as_str).collect(),
                None => entry.msgstr.iter().map(String::as_str).collect(),
            };
            (entry.msgid.as_str(), texts)
        })
        .collect();
    if std::env::var_os("ALBERTOS_TRADUCTIONS").is_some() {
        // L'en-tête décrit la langue : le garder tel quel.
        let before = fs::read_to_string(&path).unwrap();
        let header = before.split("\n\n").next().unwrap().trim_end();
        let mut file = format!("{header}\n");
        // Le français d'un texte nouveau est celui du code.
        let source = language == "fr";
        for (one, other) in texts {
            let translated = |rank: usize| {
                let text = known.get(one.as_str()).and_then(|texts| texts.get(rank));
                let text = text.copied().filter(|text| !text.is_empty());
                let own = if rank == 0 { Some(one) } else { other.as_ref() };
                let own = own.filter(|_| source).map_or("", String::as_str);
                quote(text.unwrap_or(own))
            };
            write!(file, "\nmsgid {}\n", quote(one)).unwrap();
            if let Some(other) = other {
                writeln!(file, "msgid_plural {}", quote(other)).unwrap();
                writeln!(file, "msgstr[0] {}", translated(0)).unwrap();
                writeln!(file, "msgstr[1] {}", translated(1)).unwrap();
            } else {
                writeln!(file, "msgstr {}", translated(0)).unwrap();
            }
        }
        fs::write(path, file).unwrap();
        return;
    }
    let mut wrong = Vec::new();
    for (one, other) in texts {
        let forms = if other.is_some() { 2 } else { 1 };
        match known.get(one.as_str()) {
            Some(texts) if texts.len() == forms && texts.iter().all(|text| !text.is_empty()) => {
                // Une forme peut taire le nombre : « 1 demande » devient « a request ».
                let last = texts[forms - 1];
                if values(last) != values(other.as_ref().unwrap_or(one)) {
                    wrong.push(format!("valeurs différentes : {one} → {last}"));
                }
            }
            _ => wrong.push(format!("à traduire : {one}")),
        }
    }
    let old = known.keys().filter(|text| !texts.contains_key(**text));
    wrong.extend(old.map(|text| format!("inutile : {text}")));
    assert!(
        wrong.is_empty(),
        "{module}/lang/{language}.po :\n{}",
        wrong.join("\n")
    );
}

#[test]
fn les_textes_des_modules_sont_traduits() {
    for entry in fs::read_dir(root().join("modules")).unwrap() {
        let path = entry.unwrap().path();
        // Un module neuf peut encore écrire ses textes dans le code.
        if path.join("lang").exists() {
            let name = path.file_name().unwrap().to_str().unwrap();
            check(&module(name), name);
        }
    }
}
