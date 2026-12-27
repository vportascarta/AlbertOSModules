//! Image radar : les précipitations de `RainViewer` sur une carte d'`OpenStreetMap`, sans clé.

use std::cell::RefCell;
use std::f64::consts::TAU;
use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use serde_json::{Value, json};

use crate::bindings::albertos::module::http;
use crate::traductions::tr;
use crate::{Place, get};

/// Côté des images, en pixels.
const SIDE: u16 = 512;
const SIZE: usize = SIDE as usize;
/// Agrandissement : la carte montre environ 200 km autour de la ville. `RainViewer` s'arrête à 7.
const ZOOM: u32 = 6;
/// Rayon de la Terre dans la projection des cartes, en mètres.
const RADIUS: f64 = 6_378_137.0;
/// Opacité à partir de laquelle un écho compte : plus bas, la palette de `RainViewer` montre
/// des échos si faibles que rien n'atteint souvent le sol.
const STRONG: u8 = 200;

/// Pixels d'une image, en rouge, vert, bleu et opacité.
type Pixels = Vec<[u8; 4]>;

/// Ce qui ne change pas pour un lieu : sa carte, absente là où aucun radar ne porte.
#[derive(Clone)]
struct Ground {
    latitude: f64,
    longitude: f64,
    map: Option<Pixels>,
}

thread_local! {
    /// Dernière carte, gardée pour ne pas la redemander à chaque rafraîchissement.
    static GROUND: RefCell<Option<Ground>> = const { RefCell::new(None) };
}

/// Phrase pour le modèle et widget du radar autour de `place`.
pub fn look(place: &Place) -> Result<(String, Value), String> {
    let Some(mut picture) = ground(place)? else {
        let text = tr("Aucun radar météo ne couvre {place}.").replace("{place}", &place.name);
        let widget = json!({ "type": "text", "id": "radar", "title": "Radar", "body": text });
        return Ok((text, widget));
    };
    let frames = get("https://api.rainviewer.com/public/weather-maps.json")?;
    let path = latest(&frames).ok_or_else(|| tr("image radar absente").to_owned())?;
    let echoes = fetch(&tile(path, place, "2/1_1"))?;
    let text = describe(place, &echoes);
    draw(&mut picture, &echoes);
    let widget = json!({
        "type": "image",
        "id": "radar",
        // Les deux services demandent d'être nommés à l'écran.
        "title": "Radar · RainViewer, © OpenStreetMap",
        "alt": text,
        "data": base64(&encode(&picture)?),
    });
    Ok((text, widget))
}

/// Carte pâlie du lieu, ou rien si aucun radar ne le couvre.
fn ground(place: &Place) -> Result<Option<Pixels>, String> {
    let known = GROUND.with_borrow(|ground| {
        let same = ground.as_ref().filter(|ground| {
            (ground.latitude, ground.longitude) == (place.latitude, place.longitude)
        });
        same.map(|ground| ground.map.clone())
    });
    if let Some(map) = known {
        return Ok(map);
    }
    // Le masque est noir là où aucun radar ne porte, transparent ailleurs.
    let mask = fetch(&tile("/v2/coverage/0", place, "0/0_0"))?;
    let map = if mask[SIZE / 2 * SIZE + SIZE / 2][3] == 0 {
        let mut map = fetch(&map_url(place))?;
        map.iter_mut().for_each(fade);
        Some(map)
    } else {
        None
    };
    GROUND.set(Some(Ground {
        latitude: place.latitude,
        longitude: place.longitude,
        map: map.clone(),
    }));
    Ok(map)
}

/// Adresse d'une image de `RainViewer` centrée sur le lieu.
fn tile(path: &str, place: &Place, style: &str) -> String {
    format!(
        "https://tilecache.rainviewer.com{path}/{SIZE}/{ZOOM}/{:.4}/{:.4}/{style}.png",
        place.latitude, place.longitude
    )
}

/// Adresse de la carte qui couvre exactement la même zone.
fn map_url(place: &Place) -> String {
    let x = place.longitude.to_radians() * RADIUS;
    let y = place.latitude.to_radians().tan().asinh() * RADIUS;
    let half = TAU * RADIUS / f64::from(1_u32 << ZOOM) / 2.0;
    format!(
        "https://ows.terrestris.de/osm/service?SERVICE=WMS&VERSION=1.1.1&REQUEST=GetMap\
         &LAYERS=OSM-WMS&STYLES=&SRS=EPSG:3857&BBOX={:.0},{:.0},{:.0},{:.0}\
         &WIDTH={SIZE}&HEIGHT={SIZE}&FORMAT=image/png",
        x - half,
        y - half,
        x + half,
        y + half
    )
}

/// Chemin de l'image la plus récente.
fn latest(frames: &Value) -> Option<&str> {
    frames["radar"]["past"].as_array()?.last()?["path"].as_str()
}

fn fetch(url: &str) -> Result<Pixels, String> {
    let answer = http::fetch("GET", url, &[], None)?;
    if answer.status != 200 {
        return Err(format!("HTTP {}", answer.status));
    }
    decode(&answer.body)
}

fn decode(bytes: &[u8]) -> Result<Pixels, String> {
    let unreadable = || tr("image radar illisible").to_owned();
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| unreadable())?;
    let (width, height) = reader.info().size();
    // Une autre taille ne se superposerait pas ; la refuser borne aussi la mémoire.
    if (width as usize, height as usize) != (SIZE, SIZE) {
        return Err(unreadable());
    }
    let mut data = vec![0; reader.output_buffer_size().ok_or_else(unreadable)?];
    let frame = reader.next_frame(&mut data).map_err(|_| unreadable())?;
    let data = &data[..frame.buffer_size()];
    match frame.color_type {
        ColorType::Rgba => Ok(data.as_chunks().0.to_vec()),
        ColorType::Rgb => {
            let pixels = data.as_chunks().0.iter();
            Ok(pixels.map(|&[r, g, b]| [r, g, b, u8::MAX]).collect())
        }
        _ => Err(unreadable()),
    }
}

fn encode(pixels: &[[u8; 4]]) -> Result<Vec<u8>, String> {
    let rgb: Vec<u8> = pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    let mut file = Vec::new();
    let mut encoder = Encoder::new(&mut file, SIDE.into(), SIDE.into());
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    let written = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgb));
    written.map_err(|error| error.to_string())?;
    Ok(file)
}

/// `share` / 255 de `over` sur `under`.
fn mix(under: u8, over: u8, share: u8) -> u8 {
    let (under, over, share) = (u32::from(under), u32::from(over), u32::from(share));
    u8::try_from((under * (255 - share) + over * share) / 255).unwrap_or(u8::MAX)
}

/// Pâlit la carte et lui retire ses couleurs, pour que le radar ressorte.
fn fade(pixel: &mut [u8; 4]) {
    let [r, g, b, _] = *pixel;
    let sum = 3 * u32::from(r) + 6 * u32::from(g) + u32::from(b);
    let grey = u8::try_from(sum / 10).unwrap_or(u8::MAX);
    *pixel = [r, g, b, u8::MAX].map(|channel| mix(mix(channel, grey, 190), u8::MAX, 90));
}

/// Pose les échos sur la carte, puis un point sur la ville, au centre.
fn draw(picture: &mut Pixels, echoes: &[[u8; 4]]) {
    for (under, &[r, g, b, alpha]) in picture.iter_mut().zip(echoes) {
        // La carte reste lisible sous la pluie.
        let share = mix(0, alpha, 210);
        for (channel, over) in under.iter_mut().zip([r, g, b]) {
            *channel = mix(*channel, over, share);
        }
    }
    for (index, pixel) in picture.iter_mut().enumerate() {
        match from_center(index) {
            0..=25 => *pixel = [200, 20, 40, u8::MAX],
            26..=52 => *pixel = [u8::MAX; 4],
            _ => {}
        }
    }
}

/// Carré de la distance d'un pixel au centre.
fn from_center(index: usize) -> u32 {
    let square = |place: usize| place.abs_diff(SIZE / 2).pow(2);
    u32::try_from(square(index % SIZE) + square(index / SIZE)).unwrap_or(u32::MAX)
}

/// Dit où sont les précipitations les plus proches.
fn describe(place: &Place, echoes: &[[u8; 4]]) -> String {
    let strong = |index: usize| echoes.get(index).is_some_and(|echo| echo[3] >= STRONG);
    // Un écho isolé est un parasite : ses quatre voisins doivent en être aussi.
    let nearest = (SIZE..SIZE * (SIZE - 1))
        .filter(|&index| {
            [index, index - 1, index + 1, index - SIZE, index + SIZE]
                .into_iter()
                .all(strong)
        })
        .map(from_center)
        .min();
    let pixel = TAU * RADIUS * place.latitude.to_radians().cos()
        / f64::from(1_u32 << ZOOM)
        / f64::from(SIDE)
        / 1000.0;
    let kilometres = |squared: u32| f64::from(squared).sqrt() * pixel;
    let (text, distance) = match nearest.map(kilometres) {
        Some(distance) if distance < 5.0 => {
            (tr("Le radar montre des précipitations à {place}."), 0.0)
        }
        Some(distance) => (
            tr("Le radar montre des précipitations à {km} km de {place}, rien plus près."),
            distance,
        ),
        None => (
            tr("Le radar ne montre aucune précipitation à moins de {km} km de {place}."),
            f64::from(SIDE / 2) * pixel,
        ),
    };
    text.replace("{km}", &format!("{distance:.0}"))
        .replace("{place}", &place.name)
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |rank: usize| usize::from(chunk.get(rank).copied().unwrap_or(0));
        let all = byte(0) << 16 | byte(1) << 8 | byte(2);
        for rank in 0..4 {
            if rank <= chunk.len() {
                text.push(char::from(LETTERS[all >> (18 - 6 * rank) & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: [u8; 4] = [0; 4];
    const RAIN: [u8; 4] = [0, 154, 213, 255];

    fn montreal() -> Place {
        Place {
            name: "Montréal".to_owned(),
            latitude: 45.5,
            longitude: -73.57,
        }
    }

    /// Un carré de pluie de 9 pixels de côté, à `right` pixels à droite du centre.
    fn rain(right: usize) -> Pixels {
        let mut echoes = vec![CLEAR; SIZE * SIZE];
        for row in 0..9 {
            let start = (SIZE / 2 - 4 + row) * SIZE + SIZE / 2 + right;
            echoes[start..start + 9].fill(RAIN);
        }
        echoes
    }

    #[test]
    fn dit_ou_il_pleut() {
        let place = montreal();
        assert_eq!(
            describe(&place, &rain(0)),
            "Le radar montre des précipitations à Montréal."
        );
        // Le premier pixel entouré est à 101 pixels, de 0,857 km chacun.
        assert_eq!(
            describe(&place, &rain(100)),
            "Le radar montre des précipitations à 87 km de Montréal, rien plus près."
        );
        let mut noise = vec![CLEAR; SIZE * SIZE];
        noise[SIZE * SIZE / 2] = RAIN;
        noise[..SIZE * 100].fill([214, 200, 143, 170]);
        assert_eq!(
            describe(&place, &noise),
            "Le radar ne montre aucune précipitation à moins de 219 km de Montréal."
        );
    }

    #[test]
    fn dessine_et_relit() {
        let mut picture = vec![[u8::MAX; 4]; SIZE * SIZE];
        draw(&mut picture, &rain(100));
        let again = decode(&encode(&picture).unwrap()).unwrap();
        assert_eq!(again, picture);
        assert_eq!(again[0], [u8::MAX; 4]);
        assert_eq!(again[SIZE / 2 * SIZE + SIZE / 2], [200, 20, 40, 255]);
        assert!(again[SIZE / 2 * SIZE + SIZE / 2 + 104][0] < 60);
        assert!(decode(b"<ServiceException>").is_err());
    }

    #[test]
    fn adresses() {
        assert_eq!(
            tile("/v2/radar/abc", &montreal(), "2/1_1"),
            "https://tilecache.rainviewer.com/v2/radar/abc/512/6/45.5000/-73.5700/2/1_1.png"
        );
        assert!(map_url(&montreal()).contains("BBOX=-8502861,5387497,-7876689,6013669&"));
        let frames = json!({ "radar": { "past": [{ "path": "/a" }, { "path": "/b" }] } });
        assert_eq!(latest(&frames), Some("/b"));
        assert_eq!(latest(&json!({})), None);
    }

    #[test]
    fn code_en_base64() {
        for (bytes, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v")] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
    }
}
