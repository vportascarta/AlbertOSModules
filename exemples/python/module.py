"""Jours fériés, module d'AlbertOS en Python.

`wit` est créé d'après wit/module.wit : `wit.imports` a les interfaces que l'hôte fournit, et
la classe marquée `@guest.guest` écrit celle que le module doit offrir.
"""

import json
from datetime import date

from componentize_py_types import Err
from wit.exports.albertos.module_v1_0_0_beta_4 import guest
from wit.exports.albertos.module_v1_0_0_beta_4.guest import Reply
from wit.imports.albertos.module_v1_0_0_beta_4 import database, http, log
from wit.imports.albertos.module_v1_0_0_beta_4.database import Value_Text

# Chaque texte français, et ses traductions.
TEXTS = {
    "Jours fériés": {
        "en": "Public holidays",
        "es": "Festivos",
        "it": "Giorni festivi",
        "pt": "Feriados",
    },
    "Prochains jours fériés de ta province.": {
        "en": "Upcoming public holidays in your province.",
        "es": "Próximos festivos de tu provincia.",
        "it": "Prossimi giorni festivi della tua provincia.",
        "pt": "Próximos feriados da sua província.",
    },
    "Lire les jours fériés": {
        "en": "Read the public holidays",
        "es": "Leer los festivos",
        "it": "Leggere i giorni festivi",
        "pt": "Ler os feriados",
    },
    "Prochains jours fériés": {
        "en": "Upcoming public holidays",
        "es": "Próximos festivos",
        "it": "Prossimi giorni festivi",
        "pt": "Próximos feriados",
    },
    "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.": {
        "en": "Gives the upcoming public holidays in the province of the home, until the end of the year.",
        "es": "Da los próximos festivos de la provincia de la casa, hasta fin de año.",
        "it": "Dà i prossimi giorni festivi della provincia di casa, fino alla fine dell'anno.",
        "pt": "Informa os próximos feriados da província da casa, até o fim do ano.",
    },
    "province inconnue : ": {
        "en": "unknown province: ",
        "es": "provincia desconocida: ",
        "it": "provincia sconosciuta: ",
        "pt": "província desconhecida: ",
    },
    "outil inconnu : ": {
        "en": "unknown tool: ",
        "es": "herramienta desconocida: ",
        "it": "strumento sconosciuto: ",
        "pt": "ferramenta desconhecida: ",
    },
    "bouton inconnu : ": {
        "en": "unknown button: ",
        "es": "botón desconocido: ",
        "it": "pulsante sconosciuto: ",
        "pt": "botão desconhecido: ",
    },
    "Prochains jours fériés : ": {
        "en": "Upcoming public holidays: ",
        "es": "Próximos festivos: ",
        "it": "Prossimi giorni festivi: ",
        "pt": "Próximos feriados: ",
    },
    "Jour": {
        "en": "Holiday",
        "es": "Festivo",
        "it": "Festività",
        "pt": "Feriado",
    },
    "Date": {
        "en": "Date",
        "es": "Fecha",
        "it": "Data",
        "pt": "Data",
    },
    "Prochain congé": {
        "en": "Next holiday",
        "es": "Próximo festivo",
        "it": "Prossima festività",
        "pt": "Próximo feriado",
    },
    "jours fériés : ": {
        "en": "public holidays: ",
        "es": "festivos: ",
        "it": "giorni festivi: ",
        "pt": "feriados: ",
    },
    "le service des jours fériés ne répond pas": {
        "en": "the public holiday service isn't responding",
        "es": "el servicio de festivos no responde",
        "it": "il servizio dei giorni festivi non risponde",
        "pt": "o serviço de feriados não responde",
    },
}
# Écriture d'une date : jours, mois, ordre et premier du mois.
DATES = {
    "fr": (
        "lundi mardi mercredi jeudi vendredi samedi dimanche".split(),
        "janvier février mars avril mai juin juillet août septembre octobre novembre décembre".split(),
        "{weekday} {day} {month}",
        "1er",
    ),
    "en": (
        "Monday Tuesday Wednesday Thursday Friday Saturday Sunday".split(),
        "January February March April May June July August September October November December".split(),
        "{weekday}, {month} {day}",
        "1",
    ),
    "es": (
        "lunes martes miércoles jueves viernes sábado domingo".split(),
        "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre".split(),
        "{weekday}, {day} de {month}",
        "1",
    ),
    "it": (
        "lunedì martedì mercoledì giovedì venerdì sabato domenica".split(),
        "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre".split(),
        "{weekday} {day} {month}",
        "1º",
    ),
    "pt": (
        "segunda-feira terça-feira quarta-feira quinta-feira sexta-feira sábado domingo".split(),
        "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro".split(),
        "{weekday}, {day} de {month}",
        "1º",
    ),
}
PROVINCES = {"QC": "Québec", "ON": "Ontario", "NB": "Nouveau-Brunswick", "MB": "Manitoba"}

# Le module reste chargé : sa mémoire dure entre les appels.
settings = {"province": "QC", "language": "fr"}


def tr(french: str) -> str:
    """Texte dans la langue de l'appareil ; le français sert de repli."""
    return TEXTS[french].get(settings["language"], french)


def all_languages(french: str) -> dict[str, str]:
    """Texte dans toutes les langues, pour la description."""
    return {"fr": french, **TEXTS[french]}


@guest.guest
class Module:
    def describe(self) -> str:
        # Un texte montré à la personne peut être donné dans plusieurs langues.
        return json.dumps({
            # Le même d'une version à l'autre. Mets ton nom d'auteur à la place d'« exemple ».
            "id": "exemple.jours-feries",
            "name": all_languages("Jours fériés"),
            "version": "1.0.0",
            "description": all_languages("Prochains jours fériés de ta province."),
            # Ce que la personne lui permet, avec la raison de chaque demande.
            "permissions": [
                {"name": "http", "why": all_languages("Lire les jours fériés"), "hosts": ["canada-holidays.ca"]},
                # Une base SQLite privée, pour retenir la dernière réponse.
                {"name": "database"},
            ],
            "settings": [{
                "key": "province", "label": "Province", "kind": "choice", "default": "QC",
                "options": [{"value": value, "label": label} for value, label in PROVINCES.items()],
            }],
            "refresh_seconds": 21600,
            "tools": [{
                "name": "next_holidays",
                "title": all_languages("Prochains jours fériés"),
                "description": all_languages("Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année."),
                "parameters": {"type": "object", "properties": {}},
            }],
        })

    def configure(self, config: str) -> None:
        received = json.loads(config)
        # « pt-BR » vaut « pt » ; une langue inconnue s'affiche en français.
        base = received["language"].split("-")[0]
        settings["language"] = base if base in DATES else "fr"
        chosen = received.get("province")
        if chosen not in PROVINCES:
            # `Err` rend une erreur, que la personne lit ; toute autre exception est un plantage.
            raise Err(tr("province inconnue : ") + str(chosen))
        settings["province"] = chosen
        # La personne peut effacer ces données à tout moment : la table se recrée ici.
        sql("CREATE TABLE IF NOT EXISTS replies (province TEXT PRIMARY KEY, body TEXT)")

    def call(self, tool: str, args: str) -> Reply:
        if tool != "next_holidays":
            raise Err(tr("outil inconnu : ") + tool)
        days = upcoming()
        text = " ; ".join(f"{name}, {when}" for name, when in days)
        table = {
            "type": "table",
            "title": tr("Jours fériés"),
            "columns": [tr("Jour"), tr("Date")],
            "rows": days,
        }
        start = tr("Prochains jours fériés : ")
        return Reply(summary=f"{start}{text}.", widgets=json.dumps([table]), images=[])

    def refresh(self) -> str:
        name, when = upcoming()[0]
        title = tr("Prochain congé")
        return json.dumps([{"type": "kpi", "id": "next", "title": title, "value": name, "detail": when}])

    def on_action(self, id: str) -> None:
        raise Err(tr("bouton inconnu : ") + id)

    def on_message(self, socket: int, message: str) -> bool:
        return False

    def on_close(self, socket: int) -> None:
        pass

    def on_response(self, request: int, answer) -> bool:
        return False

    # Permissions, identifiants et tâches : ce module ne s'en sert pas.
    def on_permission(self, name: str, granted: bool) -> bool:
        return False

    def on_credential(self, need: str, credential: str | None) -> bool:
        return False

    def on_task(self, task: int, outcome, answer: str) -> bool:
        return False

    def run(self, name: str, args: str) -> str:
        return ""


def sql(text: str, *values: str) -> list:
    """Exécute une instruction. Les valeurs se donnent à part, jamais dans `text`."""
    try:
        return database.execute(text, [Value_Text(value) for value in values]).rows
    except Err as error:
        raise Err(tr("jours fériés : ") + str(error.value)) from error


def upcoming() -> list[tuple[str, str]]:
    """Jours fériés à venir ; l'API dit elle-même lequel est le prochain."""
    province = settings["province"]
    try:
        url = f"https://canada-holidays.ca/api/v1/provinces/{province}"
        answer = http.request("GET", url, [], None)
        year = json.loads(answer)["province"]
        # Après le dernier de l'année, ce sont ceux de la suivante.
        if "nextHoliday" not in year:
            following = int(year["holidays"][-1]["date"][:4]) + 1
            answer = http.request("GET", f"{url}?year={following}", [], None)
    except Err as error:
        log.write(tr("jours fériés : ") + str(error.value))
    else:
        sql("INSERT OR REPLACE INTO replies (province, body) VALUES (?, ?)", province, answer)
    # Sans réseau, la dernière réponse gardée suffit.
    rows = sql("SELECT body FROM replies WHERE province = ?", province)
    if not rows:
        raise Err(tr("le service des jours fériés ne répond pas"))
    body = rows[0][0].value
    province = json.loads(body)["province"]
    following = province.get("nextHoliday") or province["holidays"][0]
    days = [following] + [day for day in province["holidays"] if day["date"] > following["date"]]
    # Le service nomme les jours en français et en anglais seulement.
    name = "nameFr" if settings["language"] == "fr" else "nameEn"
    return [(day[name], spell(day["date"])) for day in days]


def spell(text: str) -> str:
    """« 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 »."""
    day = date.fromisoformat(text)
    days, months, order, first = DATES[settings["language"]]
    number = first if day.day == 1 else day.day
    return order.format(weekday=days[day.weekday()], day=number, month=months[day.month - 1])
