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
PROVINCES = {"QC": "Québec", "ON": "Ontario", "NB": "Nouveau-Brunswick", "MB": "Manitoba"}

# Le module reste chargé : sa mémoire dure entre les appels.
settings = {"province": "QC"}


@guest
class Module:
    def describe(self) -> str:
        return json.dumps({
            "name": "Jours fériés",
            "version": "1.0.0",
            "description": "Prochains jours fériés de ta province.",
            "hosts": [{"host": "canada-holidays.ca", "why": "Lire les jours fériés"}],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": [{"value": value, "label": label} for value, label in PROVINCES.items()],
            }],
            "refresh_seconds": 21600,
            "tools": [{
                "name": "next_holidays",
                "title": "Prochains jours fériés",
                "description": "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
                "parameters": {"type": "object", "properties": {}},
            }],
        })

    def configure(self, config: str) -> None:
        chosen = json.loads(config).get("province")
        if chosen not in PROVINCES:
            # `Err` rend une erreur, que la personne lit ; toute autre exception est un plantage.
            raise Err(f"province inconnue : {chosen}")
        settings["province"] = chosen

    def call(self, tool: str, args: str) -> Reply:
        if tool != "next_holidays":
            raise Err(f"outil inconnu : {tool}")
        days = upcoming()
        text = " ; ".join(f"{name}, {when}" for name, when in days)
        table = {"type": "table", "title": "Jours fériés", "columns": ["Jour", "Date"], "rows": days}
        return Reply(summary=f"Prochains jours fériés : {text}.", widgets=json.dumps([table]))

    def refresh(self) -> str:
        name, when = upcoming()[0]
        return json.dumps([{"type": "kpi", "title": "Prochain congé", "value": name, "detail": when}])

    def on_action(self, id: str) -> None:
        raise Err(f"bouton inconnu : {id}")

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
        wit.log(f"jours fériés : {error.value}")
        raise Err("le service des jours fériés ne répond pas") from error
    province = json.loads(body)["province"]
    following = province["nextHoliday"]
    days = [following] + [day for day in province["holidays"] if day["date"] > following["date"]]
    return [(day["nameFr"], spell(day["date"])) for day in days]


def spell(text: str) -> str:
    """« 2026-12-25 » devient « vendredi 25 décembre »."""
    day = date.fromisoformat(text)
    number = "1er" if day.day == 1 else day.day
    return f"{DAYS[day.weekday()]} {number} {MONTHS[day.month - 1]}"
