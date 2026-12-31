//! Trajets réguliers : quand ils ont lieu, et quand partir.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::google::Drive;

/// Avance sur l'heure de départ à laquelle le trafic se suit.
const WATCH: SignedDuration = SignedDuration::from_mins(90);
/// Suivi gardé après l'heure de départ : ensuite, on est parti ou en retard.
const LINGER: SignedDuration = SignedDuration::from_mins(15);
/// Écart entre deux regards au trafic ; un peu moins que cinq tours d'une minute.
const PERIOD: SignedDuration = SignedDuration::from_secs(290);
/// Attente après un, deux, trois échecs d'affilée, puis davantage : un appel raté compte
/// souvent dans la limite de Google.
const RETRIES: [SignedDuration; 4] = [
    SignedDuration::from_secs(110),
    SignedDuration::from_mins(5),
    SignedDuration::from_mins(15),
    SignedDuration::from_mins(60),
];
/// Attente la plus longue quand l'arrivée approche.
const PRESSED: SignedDuration = SignedDuration::from_mins(15);
/// Délai avant l'arrivée où elle approche.
const NEAR: SignedDuration = SignedDuration::from_hours(3);
/// Appels de trajet par jour où le module se met à économiser, puis s'arrête de lui-même.
/// Le mode d'emploi conseille une limite de 160 chez Google : le reste va aux questions.
const SPARING: i64 = 100;
pub const MOST: i64 = 150;
/// Avance du suivi quand le module économise.
const SHORT: SignedDuration = SignedDuration::from_mins(30);
/// Délai avant l'arrivée où une première estimation devient utile.
const AHEAD: SignedDuration = SignedDuration::from_hours(12);
/// Durée supposée avant la première réponse.
const GUESS: i64 = 45 * 60;
/// Jours à venir où chercher la prochaine fois.
const HORIZON: i64 = 7;

/// Lieu d'un trajet, dans les mots de la personne, et son identifiant chez Google.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub text: String,
    pub id: String,
}

/// Trajet régulier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub id: i64,
    pub name: String,
    /// Départ ; la maison s'il manque.
    pub origin: Option<Stop>,
    pub destination: Stop,
    pub days: Days,
    /// Heure d'arrivée voulue, en minutes depuis minuit.
    pub arrive: i16,
}

impl Route {
    /// Vrai si le trajet part de la maison ou y mène.
    pub fn needs_home(&self) -> bool {
        self.origin.is_none() || crate::is_home(&self.destination.text)
    }
}

/// Jours de la semaine, un bit chacun, lundi d'abord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Days(pub u8);

/// Noms donnés par le modèle, dans l'ordre des bits.
pub const NAMES: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

impl Days {
    pub const ALL: Self = Self(0b111_1111);
    pub const WEEK: Self = Self(0b001_1111);
    pub const WEEKEND: Self = Self(0b110_0000);

    pub fn has(self, rank: usize) -> bool {
        self.0 >> rank & 1 == 1
    }

    /// Lit une liste de noms ; rien si l'un est inconnu ou s'il n'y en a aucun.
    pub fn read<'a>(names: impl Iterator<Item = &'a str>) -> Option<Self> {
        let mut days = 0;
        for name in names {
            days |= 1 << NAMES.iter().position(|known| *known == name.trim())?;
        }
        (days != 0).then_some(Self(days))
    }
}

/// Lit une heure comme « 9:00 », « 09h05 » ou « 9 h ».
pub fn read_time(text: &str) -> Option<i16> {
    let (hour, minute) = text.split_once([':', 'h'])?;
    let hour: i16 = hour.trim().parse().ok()?;
    let minute: i16 = match minute.trim() {
        "" => 0,
        minute => minute.parse().ok()?,
    };
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// Une fois d'un trajet.
#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    pub route: Route,
    /// Jour de l'arrivée.
    pub date: Date,
    pub arrival: Timestamp,
}

impl Trip {
    pub fn key(&self) -> (i64, Date) {
        (self.route.id, self.date)
    }

    /// Heure de départ pour un trajet de `seconds`, avec `margin` minutes d'avance.
    pub fn leave(&self, seconds: i64, margin: i64) -> Timestamp {
        self.arrival - SignedDuration::from_secs(seconds + margin * 60)
    }
}

/// Prochaines fois de chaque trajet, la plus proche d'abord, sans celles que `done` écarte.
pub fn trips(
    routes: &[Route],
    now: Timestamp,
    zone: &TimeZone,
    done: impl Fn(i64, Date) -> bool,
) -> Vec<Trip> {
    let today = now.to_zoned_datetime(zone.clone()).date();
    let mut found: Vec<Trip> = Vec::new();
    for route in routes {
        for offset in 0..=HORIZON {
            let Ok(date) = today.checked_add(offset.days()) else {
                continue;
            };
            let rank = usize::from(date.weekday().to_monday_zero_offset().unsigned_abs());
            if !route.days.has(rank) || done(route.id, date) {
                continue;
            }
            // Une heure sautée au changement d'heure donne la suivante.
            let Some(arrival) = arrival(date, route.arrive, zone) else {
                continue;
            };
            if arrival > now {
                found.push(Trip {
                    route: route.clone(),
                    date,
                    arrival,
                });
            }
        }
    }
    found.sort_by_key(|trip| trip.arrival);
    found
}

fn arrival(date: Date, minutes: i16, zone: &TimeZone) -> Option<Timestamp> {
    let hour = i8::try_from(minutes / 60).ok()?;
    let minute = i8::try_from(minutes % 60).ok()?;
    let time = Time::new(hour, minute, 0, 0).ok()?;
    let moment = zone.to_ambiguous_zoned_datetime(date.to_datetime(time));
    Some(moment.compatible().ok()?.timestamp())
}

/// Ce que le module sait d'une fois ; perdu au redémarrage, puis redemandé.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    /// Dernière réponse et son heure.
    pub drive: Option<(Drive, Timestamp)>,
    /// Dernier essai, réussi ou non.
    pub tried: Option<Timestamp>,
    /// Échecs d'affilée.
    pub failures: usize,
    /// Vrai si aucune route n'y mène : redemander ne changerait rien.
    pub unreachable: bool,
    /// Carte, et la route qu'elle montre.
    pub map: Option<String>,
    pub mapped: Option<String>,
    /// Cartes demandées.
    pub maps: u8,
    /// Vrai une fois la notification de départ envoyée.
    pub told: bool,
    /// Heure de départ annoncée par la notification de trafic.
    pub warned: Option<Timestamp>,
}

impl Watch {
    pub fn known(&self) -> Option<&Drive> {
        self.drive.as_ref().map(|(drive, _)| drive)
    }

    /// Heure de départ d'après la dernière réponse.
    pub fn leave(&self, trip: &Trip, margin: i64) -> Option<Timestamp> {
        self.known().map(|drive| trip.leave(drive.seconds, margin))
    }

    /// Vrai pendant que le trafic se suit, jusqu'à l'arrivée voulue.
    pub fn is_active(&self, trip: &Trip, margin: i64, now: Timestamp) -> bool {
        self.leave(trip, margin)
            .is_some_and(|leave| now >= leave - WATCH)
    }

    /// Vrai s'il faut redemander le trafic à Google, après `calls` appels aujourd'hui.
    pub fn is_due(&self, trip: &Trip, margin: i64, now: Timestamp, calls: i64) -> bool {
        if self.unreachable || calls >= MOST {
            return false;
        }
        let sparing = calls >= SPARING;
        let left = trip.arrival.duration_since(now);
        let rested = self
            .tried
            .is_none_or(|tried| now.duration_since(tried) >= self.wait(left));
        let Some((_, asked)) = &self.drive else {
            return rested && left <= if sparing { NEAR } else { AHEAD };
        };
        let ahead = if sparing { SHORT } else { WATCH };
        let watched = self
            .leave(trip, margin)
            .is_some_and(|leave| (leave - ahead..=leave + LINGER).contains(&now));
        watched && rested && now.duration_since(*asked) >= PERIOD
    }

    /// Retient une réponse de Google, ou son échec.
    pub fn note<E>(&mut self, answer: Result<Option<Drive>, E>, now: Timestamp) {
        self.tried = Some(now);
        match answer {
            Ok(Some(drive)) => {
                self.drive = Some((drive, now));
                self.failures = 0;
            }
            Ok(None) => self.unreachable = true,
            // La dernière durée connue reste bonne à prendre.
            Err(_) => self.failures += 1,
        }
    }

    /// Attente depuis le dernier essai, à `left` de l'arrivée.
    fn wait(&self, left: SignedDuration) -> SignedDuration {
        let Some(rank) = self.failures.checked_sub(1) else {
            return SignedDuration::ZERO;
        };
        let wait = RETRIES[rank.min(RETRIES.len() - 1)];
        if left <= NEAR {
            wait.min(PRESSED)
        } else {
            wait
        }
    }

    /// Heure de départ à donner à Google, ou rien pour « maintenant ».
    pub fn departure(&self, trip: &Trip, margin: i64, now: Timestamp) -> Option<Timestamp> {
        let seconds = self.known().map_or(GUESS, |drive| drive.seconds);
        let leave = trip.leave(seconds, margin);
        // Une heure passée, ne serait-ce que d'une seconde, est refusée.
        (leave > now + SignedDuration::from_mins(2)).then_some(leave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(id: i64, days: Days, arrive: i16) -> Route {
        Route {
            id,
            name: format!("Trajet {id}"),
            origin: None,
            destination: Stop {
                text: "ici".to_owned(),
                id: "ChIJ".to_owned(),
            },
            days,
            arrive,
        }
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn toronto() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    fn drive(minutes: i64, moment: &str) -> Option<(Drive, Timestamp)> {
        let drive = Drive {
            seconds: minutes * 60,
            usual: minutes * 60,
            ..Drive::default()
        };
        Some((drive, at(moment)))
    }

    #[test]
    fn lit_jours_et_heures() {
        assert_eq!(read_time("9:05"), Some(545));
        assert_eq!(read_time("09h00"), Some(540));
        assert_eq!(read_time("9 h"), Some(540));
        for wrong in ["", "9", "24:00", "9:60", "-1:30", "9:5x"] {
            assert_eq!(read_time(wrong), None, "{wrong}");
        }
        assert_eq!(Days::read(NAMES[..5].iter().copied()), Some(Days::WEEK));
        assert_eq!(Days::read(["lundi"].into_iter()), None);
        assert_eq!(Days::read([].into_iter()), None);
    }

    #[test]
    fn trouve_la_prochaine_fois() {
        // Vendredi 8 janvier 2027, 8 h à Toronto.
        let now = at("2027-01-08T13:00:00Z");
        let routes = [route(1, Days::WEEK, 540), route(2, Days::ALL, 1_020)];
        let found = trips(&routes, now, &toronto(), |_, _| false);
        assert_eq!(found[0].route.id, 1);
        assert_eq!(found[0].arrival, at("2027-01-08T14:00:00Z"));
        assert_eq!(found[1].arrival, at("2027-01-08T22:00:00Z"));
        // Écarté aujourd'hui, le travail revient lundi.
        let today = found[0].date;
        let found = trips(&routes[..1], now, &toronto(), |_, date| date == today);
        assert_eq!(found[0].arrival, at("2027-01-11T14:00:00Z"));
    }

    #[test]
    fn suit_le_changement_d_heure() {
        // L'heure avance dans la nuit du 13 au 14 mars 2027.
        let now = at("2027-03-13T15:00:00Z");
        let found = trips(&[route(1, Days::ALL, 540)], now, &toronto(), |_, _| false);
        assert_eq!(found[0].arrival, at("2027-03-14T13:00:00Z"));
        // 2 h 30 n'existe pas ce jour-là.
        let found = trips(&[route(1, Days::ALL, 150)], now, &toronto(), |_, _| false);
        assert_eq!(found[0].arrival, at("2027-03-14T07:30:00Z"));
    }

    #[test]
    fn le_soir_a_toronto_reste_le_meme_jour() {
        // Dimanche 22 h à Toronto, déjà lundi à Londres.
        let now = at("2027-01-11T03:00:00Z");
        let found = trips(&[route(1, Days(1 << 6), 1_380)], now, &toronto(), |_, _| {
            false
        });
        assert_eq!(found[0].arrival, at("2027-01-11T04:00:00Z"));
    }

    #[test]
    fn suit_le_trafic_avant_le_depart_seulement() {
        let now = at("2027-01-08T06:00:00Z");
        let trip = trips(&[route(1, Days::WEEK, 540)], now, &toronto(), |_, _| false).remove(0);
        // Arrivée à 14 h UTC : rien à demander douze heures d'avance.
        let mut watch = Watch::default();
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T01:00:00Z"), 0));
        assert!(watch.is_due(&trip, 10, now, 0));
        watch.tried = Some(now);
        watch.failures = 1;
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T06:01:00Z"), 0));
        assert!(watch.is_due(&trip, 10, at("2027-01-08T06:02:00Z"), 0));
        watch.failures = 0;
        // 30 minutes et 10 de marge : départ à 13 h 20, suivi dès 11 h 50.
        watch.drive = drive(30, "2027-01-08T06:02:00Z");
        assert_eq!(watch.leave(&trip, 10), Some(at("2027-01-08T13:20:00Z")));
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T11:49:00Z"), 0));
        assert!(watch.is_due(&trip, 10, at("2027-01-08T11:50:00Z"), 0));
        watch.drive = drive(30, "2027-01-08T13:18:00Z");
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T13:21:00Z"), 0));
        assert!(watch.is_due(&trip, 10, at("2027-01-08T13:23:00Z"), 0));
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T13:36:00Z"), 0));
        assert!(watch.is_active(&trip, 10, at("2027-01-08T13:36:00Z")));
    }

    #[test]
    fn ne_demande_jamais_une_heure_passee() {
        let now = at("2027-01-08T06:00:00Z");
        let trip = trips(&[route(1, Days::WEEK, 540)], now, &toronto(), |_, _| false).remove(0);
        let watch = Watch::default();
        assert_eq!(
            watch.departure(&trip, 10, now),
            Some(at("2027-01-08T13:05:00Z"))
        );
        assert_eq!(watch.departure(&trip, 10, at("2027-01-08T13:04:00Z")), None);
    }

    /// Appels faits en suivant un trajet minute par minute, de 24 h avant l'arrivée à celle-ci.
    fn count(answer: Option<i64>, before: i64) -> (i64, Option<Timestamp>) {
        let start = at("2027-01-07T14:00:00Z");
        let trip = trips(&[route(1, Days(1 << 4), 540)], start, &toronto(), |_, _| {
            false
        })
        .remove(0);
        let (mut watch, mut calls, mut last) = (Watch::default(), before, None);
        for minute in 0..24 * 60 {
            let now = start + SignedDuration::from_mins(minute);
            if watch.is_due(&trip, 10, now, calls) {
                calls += 1;
                last = Some(now);
                let found = answer.map(|minutes| Drive {
                    seconds: minutes * 60,
                    usual: minutes * 60,
                    ..Drive::default()
                });
                watch.note(found.map(Some).ok_or(()), now);
            }
        }
        (calls - before, last)
    }

    #[test]
    fn menage_les_appels_a_google() {
        // Un trajet ordinaire : une estimation, puis le suivi avant le départ.
        assert_eq!(count(Some(30), 0).0, 23);
        // En panne toute la journée, au lieu de 360.
        let (calls, last) = count(None, 0);
        assert!(calls <= 25, "{calls}");
        // Il essaie encore à l'approche du départ.
        assert!(last > Some(at("2027-01-08T13:30:00Z")));
        // Passé cent appels, il ne suit plus que la dernière demi-heure ; puis plus rien.
        assert!((8..=12).contains(&count(Some(30), SPARING).0));
        assert_eq!(count(Some(30), MOST).0, 0);
        assert_eq!(count(None, MOST - 3).0, 3);
    }

    #[test]
    fn ne_redemande_pas_un_lieu_sans_route() {
        let now = at("2027-01-08T06:00:00Z");
        let trip = trips(&[route(1, Days::WEEK, 540)], now, &toronto(), |_, _| false).remove(0);
        let mut watch = Watch::default();
        watch.note(Ok::<_, ()>(None), now);
        assert!(!watch.is_due(&trip, 10, at("2027-01-08T13:00:00Z"), 0));
    }
}
