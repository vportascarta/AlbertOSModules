//! Lit un agenda iCalendar (RFC 5545) : ce qui a lieu dans une période, répétitions comprises.

use std::collections::BTreeSet;

use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};

/// Rendez-vous lus dans un agenda, au plus.
const MOST: usize = 3_000;
/// Périodes parcourues par une répétition, au plus : un siècle de jours.
const TURNS: i64 = 36_600;

/// Ce qui a lieu, une fois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Le même d'une lecture à l'autre.
    pub key: String,
    pub title: String,
    pub place: String,
    /// En secondes depuis 1970. Sur des jours entiers, minuit en heure universelle.
    pub start: i64,
    pub end: i64,
    pub whole: bool,
}

#[derive(Debug)]
pub struct Calendar {
    /// Nom que l'agenda se donne, ou vide.
    pub name: String,
    pub events: Vec<Event>,
}

/// Une ligne : son nom, ses paramètres et sa valeur.
struct Line {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Line {
    /// `NOM;PARAMÈTRE="a:b":VALEUR`.
    fn read(text: &str) -> Option<Self> {
        let mut quoted = false;
        let end = text.char_indices().find(|&(_, letter)| {
            quoted ^= letter == '"';
            letter == ':' && !quoted
        });
        let (head, value) = (&text[..end?.0], &text[end?.0 + 1..]);
        let mut parts = head.split(';');
        let name = parts.next()?.trim().to_ascii_uppercase();
        let params = parts.filter_map(|part| part.split_once('='));
        let params = params.map(|(key, value)| {
            let value = value.trim_matches('"').to_owned();
            (key.trim().to_ascii_uppercase(), value)
        });
        Some(Self {
            name,
            params: params.collect(),
            value: value.trim_end().to_owned(),
        })
    }

    fn param(&self, name: &str) -> &str {
        let found = self.params.iter().find(|(key, _)| key == name);
        found.map_or("", |(_, value)| value)
    }

    fn text(&self) -> String {
        let mut text = String::new();
        let mut letters = self.value.chars();
        while let Some(letter) = letters.next() {
            text.push(match letter {
                '\\' => match letters.next() {
                    Some('n' | 'N') => ' ',
                    Some(other) => other,
                    None => break,
                },
                other => other,
            });
        }
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// Un moment tel qu'écrit : une heure dans un fuseau, ou un jour entier.
#[derive(Debug, Clone, PartialEq)]
struct Moment {
    local: DateTime,
    zone: TimeZone,
    whole: bool,
}

impl Moment {
    /// `home` sert aux heures sans fuseau.
    fn read(text: &str, zone: &str, home: &TimeZone) -> Option<Self> {
        let text = text.trim();
        let number = |from: usize, to: usize| text.get(from..to)?.parse::<i8>().ok();
        let year = text.get(..4)?.parse().ok()?;
        let date = Date::new(year, number(4, 6)?, number(6, 8)?).ok()?;
        let Some(time) = text.get(8..).filter(|rest| rest.starts_with('T')) else {
            return Some(Self {
                local: date.to_datetime(jiff::civil::Time::midnight()),
                zone: TimeZone::UTC,
                whole: true,
            });
        };
        // Une seconde intercalaire n'existe pas ici.
        let second = number(13, 15).unwrap_or(0).min(59);
        let zone = if time.ends_with('Z') {
            TimeZone::UTC
        } else {
            named(zone).unwrap_or_else(|| home.clone())
        };
        Some(Self {
            local: date.at(number(9, 11)?, number(11, 13)?, second, 0),
            zone,
            whole: false,
        })
    }

    fn seconds(&self) -> Option<i64> {
        self.at(self.local)
    }

    /// Le même, à une autre date ou heure locale.
    fn at(&self, local: DateTime) -> Option<i64> {
        let moment = local.to_zoned_datetime(self.zone.clone()).ok()?;
        Some(moment.timestamp().as_second())
    }
}

/// Fuseau IANA, ou celui que désigne un nom de Windows, qu'écrivent Outlook et Exchange.
fn named(name: &str) -> Option<TimeZone> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let known = WINDOWS.iter().find(|(windows, _)| *windows == name);
    let name = known.map_or(name, |(_, zone)| zone);
    // Certains logiciels écrivent un chemin devant : « /mozilla.org/20050126_1/Europe/Paris ».
    let parts: Vec<&str> = name.split('/').filter(|part| !part.is_empty()).collect();
    (0..parts.len()).find_map(|from| TimeZone::get(&parts[from..].join("/")).ok())
}

const WINDOWS: [(&str, &str); 38] = [
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Mountain Standard Time", "America/Denver"),
    ("Central Standard Time", "America/Chicago"),
    ("Canada Central Standard Time", "America/Regina"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("Eastern Standard Time", "America/Toronto"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Argentina Standard Time", "America/Buenos_Aires"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Romance Standard Time", "Europe/Paris"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("India Standard Time", "Asia/Calcutta"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pace {
    Day,
    Week,
    Month,
    Year,
}

/// Répétition (`RRULE`).
#[derive(Debug)]
struct Rule {
    pace: Pace,
    interval: i64,
    count: usize,
    until: Option<Moment>,
    /// Jour de la semaine, et son rang dans le mois : 0 pour tous, -1 pour le dernier.
    weekdays: Vec<(i8, Weekday)>,
    days: Vec<i8>,
    months: Vec<i8>,
    places: Vec<i32>,
    week: Weekday,
}

fn weekday(text: &str) -> Option<Weekday> {
    Some(match text {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return None,
    })
}

impl Rule {
    /// Rien si la règle demande ce qui n'est pas prévu ici, comme un numéro de semaine : mieux
    /// vaut la première fois seule que des dates fausses.
    fn read(text: &str, home: &TimeZone) -> Option<Self> {
        let mut rule = Self {
            pace: Pace::Day,
            interval: 1,
            count: usize::MAX,
            until: None,
            weekdays: Vec::new(),
            days: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
            week: Weekday::Monday,
        };
        let mut paced = false;
        for part in text.split(';').filter(|part| !part.trim().is_empty()) {
            let (key, value) = part.split_once('=')?;
            let value = value.trim().to_ascii_uppercase();
            let each = || value.split(',').map(str::trim);
            match key.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    paced = true;
                    rule.pace = match value.as_str() {
                        "DAILY" => Pace::Day,
                        "WEEKLY" => Pace::Week,
                        "MONTHLY" => Pace::Month,
                        "YEARLY" => Pace::Year,
                        _ => return None,
                    };
                }
                "INTERVAL" => rule.interval = value.parse().ok().filter(|step| *step > 0)?,
                "COUNT" => rule.count = value.parse().ok()?,
                "UNTIL" => rule.until = Some(Moment::read(&value, "", home)?),
                "WKST" => rule.week = weekday(&value)?,
                "BYDAY" => {
                    for day in each() {
                        let (rank, name) = day.split_at_checked(day.len().checked_sub(2)?)?;
                        let rank = if rank.is_empty() {
                            0
                        } else {
                            rank.parse().ok()?
                        };
                        rule.weekdays.push((rank, weekday(name)?));
                    }
                }
                "BYMONTHDAY" => {
                    rule.days = each().map(str::parse).collect::<Result<_, _>>().ok()?;
                }
                "BYMONTH" => rule.months = each().map(str::parse).collect::<Result<_, _>>().ok()?,
                "BYSETPOS" => {
                    rule.places = each().map(str::parse).collect::<Result<_, _>>().ok()?;
                }
                _ => return None,
            }
        }
        // Le rang d'un jour dans l'année entière est rare, et se confondrait avec celui du mois.
        let yearly = rule.pace == Pace::Year && rule.months.is_empty();
        let odd = yearly && !(rule.weekdays.is_empty() && rule.days.is_empty());
        (paced && !odd).then_some(rule)
    }

    fn in_month(&self, date: Date) -> bool {
        self.months.is_empty() || self.months.contains(&date.month())
    }

    fn on_day(&self, date: Date) -> bool {
        let last = date.days_in_month();
        let fits = |day: &i8| *day == date.day() || (*day < 0 && last + *day + 1 == date.day());
        self.days.is_empty() || self.days.iter().any(fits)
    }

    /// Vrai si `date` tombe un des jours voulus ; `ranked` : au bon rang dans le mois.
    fn on_weekday(&self, date: Date, ranked: bool) -> bool {
        let rank = (date.day() - 1) / 7 + 1;
        let back = -((date.days_in_month() - date.day()) / 7 + 1);
        self.weekdays.is_empty()
            || self.weekdays.iter().any(|(wanted, day)| {
                let placed = *wanted == 0 || *wanted == rank || *wanted == back;
                *day == date.weekday() && (!ranked || placed)
            })
    }

    /// Jours voulus d'un mois.
    fn month(&self, start: Date, first: Date) -> Vec<Date> {
        let free = self.days.is_empty() && self.weekdays.is_empty();
        let days = start
            .series(1.day())
            .take(usize::try_from(start.days_in_month()).unwrap_or(0));
        days.filter(|date| {
            if free {
                date.day() == first.day()
            } else {
                self.on_day(*date) && self.on_weekday(*date, true)
            }
        })
        .collect()
    }

    /// Début de la période de rang `turn`, et ses jours. Rien après la fin des temps.
    fn period(&self, first: Date, turn: i64) -> Option<(Date, Vec<Date>)> {
        let step = turn.checked_mul(self.interval)?;
        let (start, mut dates) = match self.pace {
            Pace::Day => {
                let date = first.checked_add(step.days()).ok()?;
                let kept = self.on_day(date) && self.on_weekday(date, false);
                (date, if kept { vec![date] } else { Vec::new() })
            }
            Pace::Week => {
                let back = first.weekday().since(self.week);
                let monday = first.checked_sub(i64::from(back).days()).ok()?;
                let monday = monday.checked_add(step.weeks()).ok()?;
                let week = monday.series(1.day()).take(7);
                let dates = week.filter(|date| {
                    if self.weekdays.is_empty() {
                        date.weekday() == first.weekday()
                    } else {
                        self.on_weekday(*date, false)
                    }
                });
                (monday, dates.collect())
            }
            Pace::Month => {
                let month = first.first_of_month().checked_add(step.months()).ok()?;
                (month, self.month(month, first))
            }
            Pace::Year => {
                let year = first.first_of_year().checked_add(step.years()).ok()?;
                let own = [first.month()];
                let mut months = if self.months.is_empty() {
                    own.to_vec()
                } else {
                    self.months.clone()
                };
                months.sort_unstable();
                let starts = months.into_iter();
                let starts = starts.filter_map(|month| Date::new(year.year(), month, 1).ok());
                (
                    year,
                    starts.flat_map(|month| self.month(month, first)).collect(),
                )
            }
        };
        dates.retain(|date| self.in_month(*date));
        if !self.places.is_empty() {
            let count = i32::try_from(dates.len()).unwrap_or(0);
            let at = |place: &i32| if *place < 0 { count + place } else { place - 1 };
            let kept: BTreeSet<i32> = self.places.iter().map(at).collect();
            let mut rank = -1;
            dates.retain(|_| {
                rank += 1;
                kept.contains(&rank)
            });
        }
        Some((start, dates))
    }

    /// Débuts, en secondes, d'ici `limit`.
    fn starts(&self, first: &Moment, limit: i64) -> Vec<i64> {
        let (day, time) = (first.local.date(), first.local.time());
        let ended = |at: i64, date: Date| match &self.until {
            None => false,
            Some(until) if until.whole => date > until.local.date(),
            Some(until) => until.seconds().is_some_and(|until| at > until),
        };
        let (mut found, mut seen) = (Vec::new(), 0);
        for turn in 0..TURNS {
            let Some((start, dates)) = self.period(day, turn) else {
                break;
            };
            if first
                .at(start.to_datetime(time))
                .is_none_or(|start| start > limit)
            {
                break;
            }
            for date in dates.into_iter().filter(|date| *date >= day) {
                let Some(at) = first.at(date.to_datetime(time)) else {
                    continue;
                };
                if seen >= self.count || ended(at, date) || at > limit {
                    return found;
                }
                seen += 1;
                found.push(at);
            }
        }
        found
    }
}

/// `P1DT2H30M`, en secondes.
fn duration(text: &str) -> Option<i64> {
    let text = text.trim().trim_start_matches('+').strip_prefix('P')?;
    let (mut total, mut number) = (0, 0_i64);
    for letter in text.chars() {
        if let Some(digit) = letter.to_digit(10) {
            number = number.checked_mul(10)?.checked_add(digit.into())?;
            continue;
        }
        let unit = match letter {
            'W' => 604_800,
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            'S' => 1,
            'T' => 0,
            _ => return None,
        };
        total += number.checked_mul(unit)?;
        number = 0;
    }
    Some(total)
}

/// Un `VEVENT`, avant ses répétitions.
#[derive(Default)]
struct Draft {
    uid: String,
    title: String,
    place: String,
    start: Option<Moment>,
    end: Option<Moment>,
    length: Option<i64>,
    rule: String,
    more: Vec<Moment>,
    except: Vec<Moment>,
    /// Début, dans la série, de la fois que celui-ci remplace.
    replaces: Option<Moment>,
    cancelled: bool,
}

impl Draft {
    fn take(&mut self, line: &Line, home: &TimeZone) {
        let zone = line.param("TZID");
        let moment = || Moment::read(&line.value, zone, home);
        let moments = || {
            let each = line.value.split(',');
            each.filter_map(|one| Moment::read(one, zone, home))
        };
        match line.name.as_str() {
            "UID" => self.uid.clone_from(&line.value),
            "SUMMARY" => self.title = line.text(),
            "LOCATION" => self.place = line.text(),
            "DTSTART" => self.start = moment(),
            "DTEND" => self.end = moment(),
            "DURATION" => self.length = duration(&line.value),
            "RRULE" => self.rule.clone_from(&line.value),
            "RDATE" => self.more.extend(moments()),
            "EXDATE" => self.except.extend(moments()),
            "RECURRENCE-ID" => self.replaces = moment(),
            "STATUS" => self.cancelled = line.value.eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    /// Chaque fois entre `from` et `to`, sauf celles de `replaced`.
    fn events(
        &self,
        (from, to): (i64, i64),
        replaced: &BTreeSet<(&str, i64)>,
        home: &TimeZone,
    ) -> Vec<Event> {
        let Some((start, first)) = self.start.as_ref().and_then(|at| Some((at, at.seconds()?)))
        else {
            return Vec::new();
        };
        let end = self
            .end
            .as_ref()
            .and_then(Moment::seconds)
            .map(|end| end - first);
        let usual = if start.whole { 86_400 } else { 0 };
        let length = end
            .or(self.length)
            .filter(|length| *length >= 0)
            .unwrap_or(usual);
        // Un jour qui finit le même jour dure ce jour-là.
        let length = if start.whole {
            length.max(86_400)
        } else {
            length
        };
        let mut starts = match Rule::read(&self.rule, home) {
            Some(rule) => rule.starts(start, to),
            None => vec![first],
        };
        starts.extend(self.more.iter().filter_map(Moment::seconds));
        starts.sort_unstable();
        starts.dedup();
        let except: Vec<i64> = self.except.iter().filter_map(Moment::seconds).collect();
        starts.retain(|at| {
            let mine = self.replaces.is_some() || !replaced.contains(&(self.uid.as_str(), *at));
            mine && !except.contains(at) && *at < to && *at + length.max(1) > from
        });
        let each = starts.into_iter().map(|at| Event {
            key: format!("{}/{at}", self.uid),
            title: self.title.clone(),
            place: self.place.clone(),
            start: at,
            end: at + length,
            whole: start.whole,
        });
        each.collect()
    }
}

/// Rend les lignes entières : une longue est coupée, et sa suite commence par un blanc.
fn lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.to_owned()),
        }
    }
    lines
}

/// Lit ce qui a lieu entre `from` et `to`. Rien si `text` n'est pas un agenda.
pub fn read(text: &str, home: &TimeZone, from: Timestamp, to: Timestamp) -> Option<Calendar> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if !text.get(..15)?.eq_ignore_ascii_case("BEGIN:VCALENDAR") {
        return None;
    }
    let (mut name, mut drafts, mut inside) = (String::new(), Vec::new(), Vec::<String>::new());
    for line in lines(text).iter().filter_map(|line| Line::read(line)) {
        match line.name.as_str() {
            "BEGIN" => {
                inside.push(line.value.to_ascii_uppercase());
                if inside.last().is_some_and(|part| part == "VEVENT") {
                    drafts.push(Draft::default());
                }
            }
            "END" => drop(inside.pop()),
            "X-WR-CALNAME" if inside.len() == 1 => name = line.text(),
            // Une alarme a aussi un titre et une durée.
            _ if inside.last().is_some_and(|part| part == "VEVENT") => {
                if let Some(draft) = drafts.last_mut() {
                    draft.take(&line, home);
                }
            }
            _ => {}
        }
    }
    let replaced: BTreeSet<(&str, i64)> = drafts
        .iter()
        .filter_map(|draft| Some((draft.uid.as_str(), draft.replaces.as_ref()?.seconds()?)))
        .collect();
    let period = (from.as_second(), to.as_second());
    let kept = drafts.iter().filter(|draft| !draft.cancelled);
    let mut events: Vec<Event> = kept
        .flat_map(|draft| draft.events(period, &replaced, home))
        .collect();
    events.sort_by_key(|event| (event.start, event.end));
    events.truncate(MOST);
    Some(Calendar { name, events })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    /// Débuts, à l'heure de la maison, de ce que `body` décrit d'ici la fin de 2027.
    fn starts(body: &str) -> Vec<String> {
        let text = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\n{body}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let calendar = read(
            &text,
            &home(),
            "2026-01-01T00:00Z".parse().unwrap(),
            "2028-01-01T00:00Z".parse().unwrap(),
        );
        let events = calendar.unwrap().events.into_iter();
        events
            .map(|event| {
                let zone = if event.whole { TimeZone::UTC } else { home() };
                let at = Timestamp::from_second(event.start)
                    .unwrap()
                    .to_zoned_datetime(zone);
                at.strftime(if event.whole { "%F" } else { "%F %H:%M" })
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn lit_un_agenda_reel() {
        let text = include_str!("../essais/agenda.ics");
        let from = "2026-12-20T00:00Z".parse().unwrap();
        let calendar = read(text, &home(), from, "2027-02-01T00:00Z".parse().unwrap()).unwrap();
        assert_eq!(calendar.name, "Léa, travail");
        let events: Vec<_> = calendar
            .events
            .iter()
            .map(|event| (event.title.as_str(), event.place.as_str(), event.whole))
            .collect();
        assert_eq!(
            events,
            [
                ("Réunion d'équipe", "Salle 2", false),
                ("Congé", "", true),
                (
                    "Dentiste, contrôle annuel",
                    "Clinique du Parc, 100 rue Principale",
                    false
                ),
                ("Réunion d'équipe, déplacée", "Salle 2", false),
                ("Réunion d'équipe", "Salle 2", false),
            ]
        );
    }

    #[test]
    fn garde_l_heure_locale_quand_l_heure_change() {
        let weekly = "DTSTART;TZID=America/Toronto:20260302T093000\r\nRRULE:FREQ=WEEKLY;COUNT=3";
        assert_eq!(
            starts(weekly),
            ["2026-03-02 09:30", "2026-03-09 09:30", "2026-03-16 09:30"]
        );
        // Windows, chemin de Mozilla, heure universelle, sans fuseau.
        assert_eq!(
            starts("DTSTART;TZID=Romance Standard Time:20260701T150000"),
            ["2026-07-01 09:00"]
        );
        assert_eq!(
            starts("DTSTART;TZID=\"/mozilla.org/1_1/Europe/Paris\":20260701T150000"),
            ["2026-07-01 09:00"]
        );
        assert_eq!(starts("DTSTART:20260701T150000Z"), ["2026-07-01 11:00"]);
        assert_eq!(starts("DTSTART:20260701T150000"), ["2026-07-01 15:00"]);
        assert_eq!(
            starts("DTSTART;TZID=Nulle/Part:20260701T150000"),
            ["2026-07-01 15:00"]
        );
    }

    #[test]
    fn repete_comme_la_norme() {
        let day = |rule: &str| starts(&format!("DTSTART;VALUE=DATE:20260130\r\nRRULE:{rule}"));
        assert_eq!(
            day("FREQ=DAILY;INTERVAL=10;UNTIL=20260220"),
            ["2026-01-30", "2026-02-09", "2026-02-19"]
        );
        // Un mois sans 30 est sauté.
        assert_eq!(
            day("FREQ=MONTHLY;COUNT=3"),
            ["2026-01-30", "2026-03-30", "2026-04-30"]
        );
        assert_eq!(
            day("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3"),
            ["2026-01-30", "2026-02-27", "2026-03-27"]
        );
        assert_eq!(
            day("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3"),
            ["2026-01-30", "2026-02-27", "2026-03-31"]
        );
        assert_eq!(
            day("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=2"),
            ["2026-01-31", "2026-02-28"]
        );
        assert_eq!(
            day("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR;COUNT=4"),
            ["2026-01-30", "2026-02-09", "2026-02-13", "2026-02-23"]
        );
        assert_eq!(
            day("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH"),
            ["2026-11-26", "2027-11-25"]
        );
        assert_eq!(day("FREQ=YEARLY"), ["2026-01-30", "2027-01-30"]);
        // Ce qui n'est pas prévu ne donne que la première fois.
        assert_eq!(day("FREQ=YEARLY;BYWEEKNO=20"), ["2026-01-30"]);
        assert_eq!(day("FREQ=DAILY;INTERVAL=0"), ["2026-01-30"]);
        // Commencé il y a longtemps, sans fin.
        let old = starts("DTSTART:19950101T120000Z\r\nRRULE:FREQ=DAILY");
        assert_eq!((old.len(), old[0].as_str()), (730, "2026-01-01 07:00"));
    }

    #[test]
    fn retire_et_ajoute_des_fois() {
        let body = "DTSTART:20260601T120000Z\r\nRRULE:FREQ=DAILY;COUNT=4\r\nEXDATE:20260602T120000Z,20260603T120000Z\r\nRDATE:20260610T120000Z";
        assert_eq!(
            starts(body),
            ["2026-06-01 08:00", "2026-06-04 08:00", "2026-06-10 08:00"]
        );
        assert_eq!(
            starts("DTSTART:20260601T120000Z\r\nSTATUS:CANCELLED"),
            [""; 0]
        );
    }

    #[test]
    fn refuse_autre_chose_sans_paniquer() {
        let (from, to) = (Timestamp::UNIX_EPOCH, Timestamp::MAX);
        for text in ["", "<html>", "BEGIN:VCALENDAé", "BEGIN:VCARD\nEND:VCARD"] {
            assert!(read(text, &home(), from, to).is_none(), "{text}");
        }
        for body in [
            "DTSTART:é0261301T99",
            "DTSTART:20261301",
            "DTSTART",
            "DTSTART:20260101\r\nRRULE:é",
            "DTSTART:20260101\r\nRRULE:FREQ=WEEKLY;BYDAY=é",
            "DTSTART:20260101\r\nDURATION:P99999999999999999999D",
        ] {
            starts(body);
        }
        assert_eq!(duration("P1DT2H30M"), Some(95_400));
        assert_eq!(duration("-PT5M"), None);
    }
}
