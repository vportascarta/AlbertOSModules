//! Ce qu'une caméra dit d'elle-même, ses événements et son orientation.

use std::fmt::Write as _;

use roxmltree::Node;
use serde_json::{Value, json};

use crate::fill;
use crate::soap::{Account, all, ask, escape, find, moment, now, parse, value};
use crate::traductions::tr;

const DEVICE: &str = "http://www.onvif.org/ver10/device/wsdl";
const MEDIA: &str = "http://www.onvif.org/ver10/media/wsdl";
const EVENTS: &str = "http://www.onvif.org/ver10/events/wsdl";
const TURN: &str = "http://www.onvif.org/ver20/ptz/wsdl";
const SCHEMA: &str = "http://www.onvif.org/ver10/schema";
const NOTIFY: &str = "http://docs.oasis-open.org/wsn/b-2";
/// Adresse du service d'une caméra, quand la personne n'en donne pas.
const USUAL_PATH: &str = "/onvif/device_service";

/// Sorte d'événement annoncée par une caméra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Motion,
    Person,
    Vehicle,
    Intrusion,
    Line,
    Tamper,
    Bell,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Motion,
        Self::Person,
        Self::Vehicle,
        Self::Intrusion,
        Self::Line,
        Self::Tamper,
        Self::Bell,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Motion => "motion",
            Self::Person => "person",
            Self::Vehicle => "vehicle",
            Self::Intrusion => "intrusion",
            Self::Line => "line",
            Self::Tamper => "tamper",
            Self::Bell => "bell",
        }
    }

    pub fn read(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Sorte d'un sujet ONVIF, comme `tns1:RuleEngine/PeopleDetector/People`. Chaque marque
    /// a les siens : seuls des mots courants les relient.
    pub fn of(topic: &str) -> Option<Self> {
        let topic = topic.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| topic.contains(word));
        // Le plus précis d'abord : « PeopleDetector » est souvent sous « Motion ».
        if has(&["visitor", "doorbell", "digitalinput"]) {
            Some(Self::Bell)
        } else if has(&["people", "person", "human"]) {
            Some(Self::Person)
        } else if has(&["vehicle"]) {
            Some(Self::Vehicle)
        } else if has(&["linecross", "linedetector", "crossline"]) {
            Some(Self::Line)
        } else if has(&["intrusion", "fielddetector"]) {
            Some(Self::Intrusion)
        } else if has(&["tamper", "globalscenechange"]) {
            Some(Self::Tamper)
        } else if has(&["motion"]) {
            Some(Self::Motion)
        } else {
            None
        }
    }
}

/// Un flux de la caméra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub token: String,
    pub name: String,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub sound: bool,
    pub url: String,
}

/// Tout ce que l'on sait d'une caméra, trouvé en la vérifiant.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// Adresse vérifiée : les autres en dépendent.
    pub address: String,
    pub model: String,
    pub streams: Vec<Stream>,
    /// Image fixe, si la caméra en donne vraiment une.
    pub still: String,
    pub events: String,
    pub kinds: Vec<Kind>,
    pub turn: String,
    /// Flux auquel l'orientation se rapporte.
    pub turned: String,
    pub presets: Vec<(String, String)>,
    pub ahead: i64,
}

impl Found {
    pub fn to_json(&self) -> Value {
        let streams = self.streams.iter().map(|stream| {
            json!({ "token": stream.token, "name": stream.name, "codec": stream.codec,
                "width": stream.width, "height": stream.height, "sound": stream.sound, "url": stream.url })
        });
        json!({
            "address": self.address, "model": self.model, "streams": streams.collect::<Vec<_>>(),
            "still": self.still, "events": self.events, "turn": self.turn, "turned": self.turned,
            "kinds": self.kinds.iter().map(|kind| kind.name()).collect::<Vec<_>>(),
            "presets": self.presets, "ahead": self.ahead,
        })
    }

    pub fn from_json(value: &Value) -> Self {
        let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let size = |value: &Value| {
            value
                .as_u64()
                .and_then(|size| size.try_into().ok())
                .unwrap_or(0)
        };
        let list = |key: &str| value[key].as_array().map_or(&[][..], Vec::as_slice);
        Self {
            address: text(value, "address"),
            model: text(value, "model"),
            streams: list("streams")
                .iter()
                .map(|stream| Stream {
                    token: text(stream, "token"),
                    name: text(stream, "name"),
                    codec: text(stream, "codec"),
                    width: size(&stream["width"]),
                    height: size(&stream["height"]),
                    sound: stream["sound"] == true,
                    url: text(stream, "url"),
                })
                .collect(),
            still: text(value, "still"),
            events: text(value, "events"),
            kinds: list("kinds")
                .iter()
                .filter_map(|kind| Kind::read(kind.as_str()?))
                .collect(),
            turn: text(value, "turn"),
            turned: text(value, "turned"),
            presets: list("presets")
                .iter()
                .filter_map(|preset| {
                    Some((
                        preset[0].as_str()?.to_owned(),
                        preset[1].as_str()?.to_owned(),
                    ))
                })
                .collect(),
            ahead: value["ahead"].as_i64().unwrap_or(0),
        }
    }

    pub fn stream(&self, token: &str) -> Option<&Stream> {
        self.streams.iter().find(|stream| stream.token == token)
    }
}

/// Sépare une adresse : `http://`, hôte et port, puis chemin.
fn parts(url: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let cut = rest.find('/').unwrap_or(rest.len());
    let (place, path) = rest.split_at(cut);
    // Un compte dans l'adresse n'a pas sa place ici.
    let place = place.rsplit('@').next().unwrap_or(place);
    (!place.is_empty()).then_some((scheme, place, path))
}

/// Hôte seul, sans port.
fn host(place: &str) -> &str {
    if let Some(end) = place.find(']') {
        return &place[..=end];
    }
    place.split(':').next().unwrap_or(place)
}

/// Adresse complète de la caméra saisie par la personne.
pub fn complete(url: &str) -> Result<String, String> {
    let wrong = || tr("écris l'adresse comme http://192.168.1.49:2020").to_owned();
    let (scheme, place, path) = parts(url.trim()).ok_or_else(wrong)?;
    if !matches!(scheme, "http" | "https") {
        return Err(wrong());
    }
    let path = if path.len() > 1 { path } else { USUAL_PATH };
    Ok(format!("{scheme}://{place}{path}"))
}

/// Adresse donnée par la caméra, ramenée à l'hôte que la personne a saisi : derrière un
/// routeur, ou après un changement d'adresse, la caméra se trompe souvent sur elle-même.
fn here(given: &str, camera: &str) -> String {
    let (Some((scheme, place, path)), Some((_, ours, _))) = (parts(given), parts(camera)) else {
        return String::new();
    };
    let port = &place[host(place).len()..];
    format!("{scheme}://{}{port}{path}", host(ours))
}

/// Écart entre l'horloge de la caméra et la nôtre.
pub fn ahead(url: &str) -> Result<i64, String> {
    let body = format!(r#"<GetSystemDateAndTime xmlns="{DEVICE}"/>"#);
    let text = ask(url, &body, None, None)?;
    Ok(read_clock(&text)?.map_or(0, |time| time - now()))
}

fn read_clock(text: &str) -> Result<Option<i64>, String> {
    let document = parse(text)?;
    let read = || {
        let time = find(document.root(), "UTCDateTime")?;
        let mut numbers = [0; 6];
        let names = ["Year", "Month", "Day", "Hour", "Minute", "Second"];
        for (number, name) in numbers.iter_mut().zip(names) {
            *number = value(time, name)?.parse().ok()?;
        }
        Some(moment(numbers))
    };
    Ok(read())
}

/// Interroge la caméra sur tout ce qui nous sert.
pub fn discover(address: &str, name: &str, password: &str) -> Result<Found, String> {
    let account = Account {
        name: name.to_owned(),
        password: password.to_owned(),
        ahead: ahead(address)?,
    };
    let get = |url: &str, body: String| ask(url, &body, Some(&account), None);
    let about = get(
        address,
        format!(r#"<GetDeviceInformation xmlns="{DEVICE}"/>"#),
    )?;
    let abilities =
        format!(r#"<GetCapabilities xmlns="{DEVICE}"><Category>All</Category></GetCapabilities>"#);
    let services = read_services(&get(address, abilities)?, address)?;
    let profiles = get(
        &services.media,
        format!(r#"<GetProfiles xmlns="{MEDIA}"/>"#),
    )?;
    let (mut streams, turned) = read_profiles(&profiles)?;
    for stream in &mut streams {
        let token = escape(&stream.token);
        let body = format!(
            r#"<GetStreamUri xmlns="{MEDIA}"><StreamSetup><Stream xmlns="{SCHEMA}">RTP-Unicast</Stream><Transport xmlns="{SCHEMA}"><Protocol>RTSP</Protocol></Transport></StreamSetup><ProfileToken>{token}</ProfileToken></GetStreamUri>"#
        );
        // Un flux qui ne répond pas ne doit pas cacher les autres.
        if let Ok(text) = get(&services.media, body) {
            stream.url = read_uri(&text, address);
        }
    }
    streams.retain(|stream| !stream.url.is_empty());
    if streams.is_empty() {
        return Err(tr("la caméra n'annonce aucun flux").to_owned());
    }
    let token = escape(&streams[0].token);
    let body = format!(
        r#"<GetSnapshotUri xmlns="{MEDIA}"><ProfileToken>{token}</ProfileToken></GetSnapshotUri>"#
    );
    let still =
        get(&services.media, body).map_or_else(|_| String::new(), |text| read_uri(&text, address));
    let kinds = if services.events.is_empty() {
        Vec::new()
    } else {
        let body = format!(r#"<GetEventProperties xmlns="{EVENTS}"/>"#);
        get(&services.events, body).map_or_else(|_| Vec::new(), |text| read_kinds(&text))
    };
    let presets = if services.turn.is_empty() || turned.is_empty() {
        Vec::new()
    } else {
        let token = escape(&turned);
        let body = format!(
            r#"<GetPresets xmlns="{TURN}"><ProfileToken>{token}</ProfileToken></GetPresets>"#
        );
        get(&services.turn, body).map_or_else(|_| Vec::new(), |text| read_presets(&text))
    };
    Ok(Found {
        address: address.to_owned(),
        model: read_model(&about)?,
        streams,
        still,
        events: services.events,
        kinds,
        turn: if turned.is_empty() {
            String::new()
        } else {
            services.turn
        },
        turned,
        presets,
        ahead: account.ahead,
    })
}

fn read_model(text: &str) -> Result<String, String> {
    let document = parse(text)?;
    let words = ["Manufacturer", "Model"].map(|name| value(document.root(), name));
    Ok(words.into_iter().flatten().collect::<Vec<_>>().join(" "))
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Services {
    media: String,
    events: String,
    turn: String,
}

fn read_services(text: &str, address: &str) -> Result<Services, String> {
    let document = parse(text)?;
    let place = |name: &str| {
        let service = find(document.root(), name).and_then(|node| value(node, "XAddr"));
        service.map_or_else(String::new, |url| here(&url, address))
    };
    let media = place("Media");
    if media.is_empty() {
        return Err(tr("cet appareil ONVIF n'est pas une caméra").to_owned());
    }
    Ok(Services {
        media,
        events: place("Events"),
        turn: place("PTZ"),
    })
}

/// Flux de la caméra, et celui qui s'oriente.
fn read_profiles(text: &str) -> Result<(Vec<Stream>, String), String> {
    let document = parse(text)?;
    let mut turned = String::new();
    let mut streams = Vec::new();
    for profile in all(document.root(), "Profiles") {
        let Some(token) = profile.attribute("token") else {
            continue;
        };
        let Some(encoder) = find(profile, "VideoEncoderConfiguration") else {
            continue;
        };
        if turned.is_empty() && find(profile, "PTZConfiguration").is_some() {
            token.clone_into(&mut turned);
        }
        let size = |name: &str| {
            value(encoder, name)
                .and_then(|text| text.parse().ok())
                .unwrap_or(0)
        };
        let own = |node: &Node<'_, '_>| node.is_element() && node.tag_name().name() == "Name";
        let name = profile.children().find(own).and_then(|node| node.text());
        streams.push(Stream {
            token: token.to_owned(),
            name: name.unwrap_or(token).to_owned(),
            codec: value(encoder, "Encoding").unwrap_or_default(),
            width: size("Width"),
            height: size("Height"),
            sound: find(profile, "AudioEncoderConfiguration").is_some(),
            url: String::new(),
        });
    }
    Ok((streams, turned))
}

fn read_uri(text: &str, address: &str) -> String {
    let document = parse(text).ok();
    let uri = document.and_then(|document| value(document.root(), "Uri"));
    uri.map_or_else(String::new, |uri| here(&uri, address))
}

/// Sortes que la caméra annonce, d'après l'arbre de ses sujets.
fn read_kinds(text: &str) -> Vec<Kind> {
    let Ok(document) = parse(text) else {
        return Vec::new();
    };
    let Some(topics) = find(document.root(), "TopicSet") else {
        return Vec::new();
    };
    // Un sujet est un élément marqué `topic="true"` ; son nom complet est son chemin.
    let ends = topics.descendants().filter(|node| {
        node.attributes()
            .any(|known| known.name() == "topic" && known.value() == "true")
    });
    let mut kinds: Vec<Kind> = ends
        .filter_map(|node| {
            let path = node.ancestors().take_while(|other| *other != topics);
            let names: Vec<&str> = path.map(|node| node.tag_name().name()).collect();
            Kind::of(&names.join("/"))
        })
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

fn read_presets(text: &str) -> Vec<(String, String)> {
    let Ok(document) = parse(text) else {
        return Vec::new();
    };
    let presets = all(document.root(), "Preset").filter_map(|preset| {
        let token = preset.attribute("token")?;
        let name = value(preset, "Name").unwrap_or_else(|| token.to_owned());
        Some((token.to_owned(), name))
    });
    presets.take(20).collect()
}

/// S'abonne aux événements ; rend l'adresse où les relever.
pub fn subscribe(found: &Found, account: &Account) -> Result<String, String> {
    let body = format!(
        r#"<CreatePullPointSubscription xmlns="{EVENTS}"><InitialTerminationTime>PT10M</InitialTerminationTime></CreatePullPointSubscription>"#
    );
    let action = format!("{EVENTS}/EventPortType/CreatePullPointSubscriptionRequest");
    let text = ask(
        &found.events,
        &body,
        Some(account),
        Some((&action, &found.events)),
    )?;
    let document = parse(&text)?;
    let place =
        find(document.root(), "SubscriptionReference").and_then(|node| value(node, "Address"));
    let place = place.map(|url| here(&url, &found.address));
    place
        .filter(|url| !url.is_empty())
        .ok_or_else(|| tr("la caméra n'a pas donné d'adresse pour ses alertes").to_owned())
}

/// Prolonge un abonnement.
pub fn renew(place: &str, account: &Account) -> Result<(), String> {
    let body =
        format!(r#"<Renew xmlns="{NOTIFY}"><TerminationTime>PT10M</TerminationTime></Renew>"#);
    let action = "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/RenewRequest";
    ask(place, &body, Some(account), Some((action, place))).map(drop)
}

/// Referme un abonnement, à envoyer sans attendre la réponse.
pub fn unsubscribe(place: &str, account: &Account) -> String {
    let body = format!(r#"<Unsubscribe xmlns="{NOTIFY}"/>"#);
    let action = "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/UnsubscribeRequest";
    crate::soap::envelope(&body, Some(account), Some((action, place)))
}

/// Demande les prochains événements, à envoyer sans attendre la réponse.
pub fn pull(place: &str, account: &Account) -> String {
    let body = format!(
        r#"<PullMessages xmlns="{EVENTS}"><Timeout>PT30S</Timeout><MessageLimit>20</MessageLimit></PullMessages>"#
    );
    let action = format!("{EVENTS}/PullPointSubscription/PullMessagesRequest");
    crate::soap::envelope(&body, Some(account), Some((&action, place)))
}

/// Un événement envoyé par une caméra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Sorte, si on la connaît.
    pub kind: Option<Kind>,
    /// Vrai s'il commence, faux s'il finit.
    pub on: bool,
    /// Vrai si la caméra le donne comme un état de départ. Certaines le disent toujours.
    pub first: bool,
    /// Ce qu'elle a écrit, pour le journal.
    pub about: String,
}

/// Événements d'une réponse.
pub fn events(text: &str) -> Result<Vec<Event>, String> {
    let document = parse(text)?;
    let messages = all(document.root(), "NotificationMessage");
    Ok(messages.map(|message| event(message)).collect())
}

fn event(message: Node<'_, '_>) -> Event {
    let topic = value(message, "Topic").unwrap_or_default();
    let operation = all(message, "Message").find_map(|node| node.attribute("PropertyOperation"));
    let operation = operation.unwrap_or_default();
    // Sans « Data », les valeurs sont quelque part dans le message.
    let data = find(message, "Data").unwrap_or(message);
    let values: Vec<(&str, &str)> = all(data, "SimpleItem")
        .map(|item| {
            let part = |name| item.attribute(name).unwrap_or_default();
            (part("Name"), part("Value"))
        })
        .collect();
    let on = values
        .iter()
        .any(|(_, value)| matches!(value.to_ascii_lowercase().as_str(), "true" | "1"));
    let named = values.iter().find_map(|(name, _)| Kind::of(name));
    let values: Vec<String> = values
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    Event {
        kind: Kind::of(&topic).or(named),
        on,
        first: operation == "Initialized",
        about: format!("{topic} {operation} {}", values.join(" ")),
    }
}

/// Tourne la caméra vers une position enregistrée.
pub fn turn(found: &Found, account: &Account, preset: &str) -> Result<(), String> {
    let (profile, preset) = (escape(&found.turned), escape(preset));
    let body = format!(
        r#"<GotoPreset xmlns="{TURN}"><ProfileToken>{profile}</ProfileToken><PresetToken>{preset}</PresetToken></GotoPreset>"#
    );
    ask(&found.turn, &body, Some(account), None).map(drop)
}

/// Ajoute le compte à l'adresse d'un flux.
pub fn with_account(url: &str, account: &Account) -> String {
    let Some((scheme, place, path)) = parts(url) else {
        return url.to_owned();
    };
    if account.name.is_empty() {
        return format!("{scheme}://{place}{path}");
    }
    let (name, password) = (encode(&account.name), encode(&account.password));
    format!("{scheme}://{name}:{password}@{place}{path}")
}

/// Encode tout ce qui aurait un sens dans une adresse.
fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            // Écrire dans une chaîne n'échoue pas.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Texte d'un flux dans une liste de choix.
pub fn label(stream: &Stream) -> String {
    let size = format!("{} × {}", stream.width, stream.height);
    fill(
        "{name}, {codec} {size}",
        &[
            ("name", &stream.name),
            ("codec", &stream.codec),
            ("size", &size),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMERA: &str = "http://192.168.1.49:2020/onvif/device_service";

    #[test]
    fn complete_l_adresse_saisie() {
        assert_eq!(complete("http://192.168.1.49:2020").unwrap(), CAMERA);
        assert_eq!(complete(" http://192.168.1.49:2020/ ").unwrap(), CAMERA);
        assert_eq!(complete("http://a.ca/x").unwrap(), "http://a.ca/x");
        for wrong in ["192.168.1.49", "rtsp://192.168.1.49", "http://"] {
            complete(wrong).unwrap_err();
        }
    }

    #[test]
    fn garde_l_hote_saisi() {
        let given = "http://10.0.0.5:1024/event-0_2020";
        assert_eq!(here(given, CAMERA), "http://192.168.1.49:1024/event-0_2020");
        assert_eq!(
            here("rtsp://cam/stream1", "http://[fd00::1]:80/x"),
            "rtsp://[fd00::1]/stream1"
        );
        assert_eq!(here("", CAMERA), "");
    }

    #[test]
    fn lit_les_services_et_les_flux_d_une_tapo() {
        let services = read_services(include_str!("../essais/capacites.xml"), CAMERA).unwrap();
        assert_eq!(services.media, "http://192.168.1.49:2020/onvif/service");
        assert_eq!(services.events, "http://192.168.1.49:2020/onvif/service");
        assert_eq!(services.turn, "");
        let (streams, turned) = read_profiles(include_str!("../essais/profils.xml")).unwrap();
        assert_eq!(turned, "");
        let seen: Vec<String> = streams.iter().map(label).collect();
        assert_eq!(
            seen,
            [
                "mainStream, H264 1280 × 720",
                "minorStream, H264 640 × 360",
                "jpegStream, JPEG 640 × 360"
            ]
        );
        assert!(streams.iter().all(|stream| stream.sound));
    }

    #[test]
    fn reconnait_les_sortes_annoncees() {
        let kinds = read_kinds(include_str!("../essais/sujets.xml"));
        assert_eq!(
            kinds,
            [
                Kind::Motion,
                Kind::Person,
                Kind::Intrusion,
                Kind::Line,
                Kind::Tamper
            ]
        );
        assert_eq!(Kind::of("tns1:VideoSource/MotionAlarm"), Some(Kind::Motion));
        assert_eq!(
            Kind::of("tns1:RuleEngine/MyRuleDetector/Visitor"),
            Some(Kind::Bell)
        );
        assert_eq!(Kind::of("tns1:Monitoring/ProcessorUsage"), None);
    }

    #[test]
    fn lit_le_debut_et_la_fin_d_un_mouvement() {
        let text = include_str!("../essais/mouvement.xml");
        let read = events(text).unwrap();
        let states: Vec<_> = read.iter().map(|event| (event.on, event.first)).collect();
        assert_eq!(states, [(true, true), (true, false), (false, false)]);
        assert!(read.iter().all(|event| event.kind == Some(Kind::Motion)));
        assert_eq!(
            read[1].about,
            "tns1:RuleEngine/CellMotionDetector/Motion Changed IsMotion=true"
        );
        // Un sujet inconnu se reconnaît à ses valeurs, même sans « Data ».
        let odd = text
            .replace("CellMotionDetector/Motion", "Autre/Chose")
            .replace("tt:Data", "tt:Autre");
        assert_eq!(events(&odd).unwrap()[1].kind, Some(Kind::Motion));
    }

    #[test]
    fn se_garde_et_se_relit() {
        let found = Found {
            address: CAMERA.to_owned(),
            model: "tp-link Tapo C100".to_owned(),
            streams: read_profiles(include_str!("../essais/profils.xml"))
                .unwrap()
                .0,
            kinds: vec![Kind::Motion, Kind::Bell],
            presets: vec![("1".to_owned(), "Porte".to_owned())],
            ahead: -4,
            ..Found::default()
        };
        assert_eq!(Found::from_json(&found.to_json()), found);
        assert_eq!(Found::from_json(&json!({})), Found::default());
    }

    #[test]
    fn encode_le_mot_de_passe() {
        let account = Account {
            name: "moi".to_owned(),
            password: "a$b@c/é".to_owned(),
            ahead: 0,
        };
        let url = with_account("rtsp://192.168.1.49:554/stream1", &account);
        assert_eq!(
            url,
            "rtsp://moi:a%24b%40c%2F%C3%A9@192.168.1.49:554/stream1"
        );
    }

    #[test]
    fn lit_l_heure_de_la_camera() {
        let text = r#"<E xmlns:t="s"><t:UTCDateTime><t:Time><t:Hour>22</t:Hour><t:Minute>50</t:Minute><t:Second>55</t:Second></t:Time><t:Date><t:Year>2026</t:Year><t:Month>12</t:Month><t:Day>27</t:Day></t:Date></t:UTCDateTime></E>"#;
        assert_eq!(read_clock(text).unwrap(), Some(1_798_411_855));
        assert_eq!(read_clock("<E/>").unwrap(), None);
    }
}
