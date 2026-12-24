"""Jours fériés, module d'AlbertOS en Python.

`wit` est créé d'après wit/module.wit et a les fonctions que l'hôte fournit. La classe
marquée `@guest` a celles que le module doit écrire.
"""

import json
from datetime import date

import wit
from componentize_py_types import Err
from wit import Reply, guest

DAYS = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]
MONTHS = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet",
    "août", "septembre", "octobre", "novembre", "décembre",
]  # fmt: skip
DAYS_EN = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
MONTHS_EN = [
    "January", "February", "March", "April", "May", "June", "July",
    "August", "September", "October", "November", "December",
]  # fmt: skip
PROVINCES = {"QC": "Québec", "ON": "Ontario", "NB": "Nouveau-Brunswick", "MB": "Manitoba"}

# Le module reste chargé : sa mémoire dure entre les appels.
settings = {"province": "QC", "english": False}


def tr(french: str, english: str) -> str:
    """Choisit le texte dans la langue de l'appareil."""
    return english if settings["english"] else french


@guest
class Module:
    def describe(self) -> str:
        # Un texte montré à la personne peut être donné dans plusieurs langues.
        return json.dumps({
            "name": {"fr": "Jours fériés", "en": "Public holidays"},
            "version": "1.0.0",
            "description": {
                "fr": "Prochains jours fériés de ta province.",
                "en": "Upcoming public holidays in your province.",
            },
            "hosts": [{
                "host": "canada-holidays.ca",
                "why": {"fr": "Lire les jours fériés", "en": "Read the public holidays"},
            }],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": [{"value": value, "label": label} for value, label in PROVINCES.items()],
            }],
            "refresh_seconds": 21600,
            "tools": [{
                "name": "next_holidays",
                "title": {"fr": "Prochains jours fériés", "en": "Upcoming public holidays"},
                "description": {
                    "fr": "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
                    "en": "Gives the upcoming public holidays in the province of the home, until the end of the year.",
                },
                "parameters": {"type": "object", "properties": {}},
            }],
        })

    def configure(self, config: str) -> None:
        received = json.loads(config)
        settings["english"] = received["language"].startswith("en")
        chosen = received.get("province")
        if chosen not in PROVINCES:
            # `Err` rend une erreur, que la personne lit ; toute autre exception est un plantage.
            raise Err(tr("province inconnue : ", "unknown province: ") + str(chosen))
        settings["province"] = chosen

    def call(self, tool: str, args: str) -> Reply:
        if tool != "next_holidays":
            raise Err(tr("outil inconnu : ", "unknown tool: ") + tool)
        days = upcoming()
        text = " ; ".join(f"{name}, {when}" for name, when in days)
        table = {
            "type": "table",
            "title": tr("Jours fériés", "Public holidays"),
            "columns": [tr("Jour", "Holiday"), "Date"],
            "rows": days,
        }
        start = tr("Prochains jours fériés : ", "Upcoming public holidays: ")
        return Reply(summary=f"{start}{text}.", widgets=json.dumps([table]))

    def refresh(self) -> str:
        name, when = upcoming()[0]
        title = tr("Prochain congé", "Next holiday")
        return json.dumps([{"type": "kpi", "id": "next", "title": title, "value": name, "detail": when}])

    def on_action(self, id: str) -> None:
        raise Err(tr("bouton inconnu : ", "unknown button: ") + id)

    def on_message(self, socket: int, message: str) -> bool:
        return False

    def on_close(self, socket: int) -> None:
        pass


def upcoming() -> list[tuple[str, str]]:
    """Jours fériés à venir ; l'API dit elle-même lequel est le prochain."""
    url = f"https://canada-holidays.ca/api/v1/provinces/{settings['province']}"
    try:
        body = wit.http_request("GET", url, [], None)
    except Err as error:
        wit.log(tr("jours fériés : ", "public holidays: ") + str(error.value))
        raise Err(tr("le service des jours fériés ne répond pas", "the public holiday service isn't responding")) from error
    province = json.loads(body)["province"]
    following = province["nextHoliday"]
    days = [following] + [day for day in province["holidays"] if day["date"] > following["date"]]
    return [(day[tr("nameFr", "nameEn")], spell(day["date"])) for day in days]


def spell(text: str) -> str:
    """« 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 »."""
    day = date.fromisoformat(text)
    if settings["english"]:
        return f"{DAYS_EN[day.weekday()]}, {MONTHS_EN[day.month - 1]} {day.day}"
    number = "1er" if day.day == 1 else day.day
    return f"{DAYS[day.weekday()]} {number} {MONTHS[day.month - 1]}"
