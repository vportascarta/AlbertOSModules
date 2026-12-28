//! Demandes ONVIF : du XML signé, envoyé en HTTP.

use std::fmt::Write as _;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use roxmltree::{Document, Node};
use sha1::{Digest as _, Sha1};

use crate::bindings::albertos::module::http::{self, Response};
use crate::bindings::albertos::module::{credentials, log};
use crate::fill;
use crate::traductions::tr;

/// Compte d'une caméra, et l'écart de son horloge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    /// Identifiant du mot de passe, que ce module ne voit pas ; vide sans mot de passe.
    pub key: String,
    /// Secondes que l'horloge de la caméra a d'avance. Une demande mal datée est refusée.
    pub ahead: i64,
}

/// Secondes depuis 1970, à l'horloge de l'appareil.
pub fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// Jours depuis 1970 d'une date du calendrier.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let rest = year.rem_euclid(400);
    let since_march = (month + 9) % 12;
    let in_year = (153 * since_march + 2) / 5 + day - 1;
    era * 146_097 + rest * 365 + rest / 4 - rest / 100 + in_year - 719_468
}

/// Moment donné par une caméra, en secondes depuis 1970.
pub fn moment([year, month, day, hour, minute, second]: [i64; 6]) -> i64 {
    days(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
}

/// Date et heure universelles, comme `2026-12-27T22:50:55Z`.
pub fn date(time: i64) -> String {
    let (day, rest) = (time.div_euclid(86_400), time.rem_euclid(86_400));
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let in_era = shifted.rem_euclid(146_097);
    let year = (in_era - in_era / 1_460 + in_era / 36_524 - in_era / 146_096) / 365;
    let in_year = in_era - (365 * year + year / 4 - year / 100);
    let march = (5 * in_year + 2) / 153;
    let (day, month) = (in_year - (153 * march + 2) / 5 + 1, (march + 2) % 12 + 1);
    let year = year + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (rest / 3_600, rest / 60 % 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Remplace ce qui a un sens en XML.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            letter => escaped.push(letter),
        }
    }
    escaped
}

/// Preuve que l'on connaît le mot de passe, sans l'envoyer. Ne sert qu'à un compte sans mot
/// de passe : AlbertOS fait les autres.
fn proof(nonce: &[u8], created: &str, password: &str) -> String {
    let mut hash = Sha1::new();
    hash.update(nonce);
    hash.update(created);
    hash.update(password);
    BASE64_STANDARD.encode(hash.finalize())
}

/// Un identifiant retiré ou refusé se dit comme un mauvais mot de passe : la personne a la
/// même chose à faire.
fn lost(error: &credentials::Error) -> String {
    log::write(&format!("{error:?}"));
    tr("la caméra refuse ce compte ou ce mot de passe").to_owned()
}

/// Marque qu'AlbertOS remplace par le mot de passe `key`, dans une adresse.
pub fn mark(key: &str) -> Result<String, String> {
    credentials::marker(key, credentials::Part::Secret, credentials::Form::Url)
        .map_err(|error| lost(&error))
}

/// La preuve faite avec le mot de passe `key` : AlbertOS la calcule à l'envoi.
fn sign(nonce: &[u8], created: &str, key: &str) -> Result<String, String> {
    if key.is_empty() {
        return Ok(proof(nonce, created, ""));
    }
    let before = [nonce, created.as_bytes()].concat();
    let (hash, encoding) = (credentials::Algorithm::Sha1, credentials::Encoding::Base64);
    credentials::digest(key, hash, &before, &[], encoding).map_err(|error| lost(&error))
}

/// Enveloppe d'une demande. `address` est donné pour un abonnement, que certaines caméras
/// reconnaissent à son adresse.
pub fn envelope(
    body: &str,
    account: Option<&Account>,
    address: Option<(&str, &str)>,
) -> Result<String, String> {
    let mut header = String::new();
    if let Some((action, to)) = address {
        let to = escape(to);
        header = format!(
            r#"<a:Action s:mustUnderstand="1">{action}</a:Action><a:To s:mustUnderstand="1">{to}</a:To>"#
        );
    }
    if let Some(account) = account.filter(|account| !account.name.is_empty()) {
        let mut nonce = [0; 16];
        // Sans hasard, la preuve reste liée à l'heure.
        let _ = getrandom::fill(&mut nonce);
        let created = date(now() + account.ahead);
        let proof = sign(&nonce, &created, &account.key)?;
        let (name, nonce) = (escape(&account.name), BASE64_STANDARD.encode(nonce));
        // Écrire dans une chaîne n'échoue pas.
        let _ = write!(
            header,
            r#"<Security s:mustUnderstand="1" xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"><UsernameToken><Username>{name}</Username><Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{proof}</Password><Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{nonce}</Nonce><Created xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">{created}</Created></UsernameToken></Security>"#
        );
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:a="http://www.w3.org/2005/08/addressing"><s:Header>{header}</s:Header><s:Body>{body}</s:Body></s:Envelope>"#
    ))
}

pub fn headers() -> Vec<(String, String)> {
    let kind = "application/soap+xml; charset=utf-8";
    vec![("Content-Type".to_owned(), kind.to_owned())]
}

/// Envoie une demande et rend la réponse, en XML.
pub fn ask(
    url: &str,
    body: &str,
    account: Option<&Account>,
    address: Option<(&str, &str)>,
) -> Result<String, String> {
    let body = envelope(body, account, address)?;
    read(&http::fetch(
        "POST",
        url,
        &headers(),
        Some(body.as_bytes()),
    )?)
}

/// Texte d'une réponse, ou la raison d'un refus.
pub fn read(answer: &Response) -> Result<String, String> {
    let text = String::from_utf8_lossy(&answer.body).into_owned();
    if (200..300).contains(&answer.status) {
        return Ok(text);
    }
    let reason = Document::parse(&text).ok().and_then(|document| {
        let fault = find(document.root(), "Fault")?;
        let words = value(fault, "Text").or_else(|| value(fault, "faultstring"))?;
        let codes: String = all(fault, "Value").filter_map(|code| code.text()).collect();
        Some(format!("{words} {codes}"))
    });
    let reason = reason.unwrap_or_default();
    let lower = reason.to_lowercase();
    if answer.status == 401 || lower.contains("notauthorized") || lower.contains("not authorized") {
        return Err(tr("la caméra refuse ce compte ou ce mot de passe").to_owned());
    }
    let status = answer.status.to_string();
    let reason = if reason.is_empty() {
        &status
    } else {
        reason.trim()
    };
    Err(fill(
        tr("la caméra refuse la demande : {reason}"),
        &[("reason", reason)],
    ))
}

/// Lit du XML ; les espaces de noms changent d'une marque à l'autre, seuls les noms comptent.
pub fn parse(text: &str) -> Result<Document<'_>, String> {
    Document::parse(text)
        .map_err(|_| tr("la caméra a répondu autre chose que de l'ONVIF").to_owned())
}

/// Éléments nommés `name` sous `node`.
pub fn all<'a, 'input: 'a>(
    node: Node<'a, 'input>,
    name: &'a str,
) -> impl Iterator<Item = Node<'a, 'input>> + 'a {
    let named = move |node: &Node<'a, 'input>| node.is_element() && node.tag_name().name() == name;
    node.descendants().filter(named)
}

pub fn find<'a, 'input>(node: Node<'a, 'input>, name: &'a str) -> Option<Node<'a, 'input>> {
    all(node, name).next()
}

/// Texte du premier élément `name` sous `node`.
pub fn value(node: Node<'_, '_>, name: &str) -> Option<String> {
    let text = find(node, name)?.text()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_comme_le_calendrier() {
        for (time, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_827_696, "2000-02-29T12:34:56Z"),
            (1_798_411_855, "2026-12-27T22:50:55Z"),
        ] {
            assert_eq!(date(time), text);
        }
        assert_eq!(moment([2_026, 12, 27, 22, 50, 55]), 1_798_411_855);
        assert_eq!(moment([2_000, 2, 29, 12, 34, 56]), 951_827_696);
    }

    #[test]
    fn signe_comme_l_exemple_d_onvif() {
        // Exemple du « ONVIF Application Programmer's Guide », 6.1.1.3.
        let nonce = BASE64_STANDARD.decode("LKqI6G/AikKCQrN0zqZFlg==").unwrap();
        let proof = proof(&nonce, "2010-09-16T07:50:45Z", "userpassword");
        assert_eq!(proof, "tuOSpGlFlIXsozq4HFNeeGeFLEI=");
    }

    #[test]
    fn un_nom_ne_peut_pas_ajouter_de_xml() {
        let account = Account {
            name: "a<b>&".to_owned(),
            ..Account::default()
        };
        let text = envelope("", Some(&account), None).unwrap();
        assert_eq!(
            value(parse(&text).unwrap().root(), "Username").unwrap(),
            "a<b>&"
        );
        assert!(!envelope("", None, None).unwrap().contains("Security"));
    }

    #[test]
    fn explique_un_refus() {
        let fault = |status, code: &str| {
            let body = format!(
                r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body><s:Fault><s:Code><s:Value>s:Sender</s:Value><s:Subcode><s:Value>{code}</s:Value></s:Subcode></s:Code><s:Reason><s:Text>Refus</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>"#
            );
            let answer = Response {
                status,
                headers: Vec::new(),
                body: body.into_bytes(),
            };
            read(&answer).unwrap_err()
        };
        assert!(fault(400, "ter:NotAuthorized").contains("mot de passe"));
        assert!(fault(500, "ter:ActionNotSupported").contains("Refus"));
    }
}
