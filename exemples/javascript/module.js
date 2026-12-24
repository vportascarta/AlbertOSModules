// Jours fériés, module d'AlbertOS en JavaScript.
//
// Chaque fonction de wit/module.wit que l'hôte fournit s'importe par son nom ;
// celles que le module doit écrire s'exportent, en camelCase.
import httpRequest from "http-request";
import log from "log";

const DAYS = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
const MONTHS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const PROVINCES = [["QC", "Québec"], ["ON", "Ontario"], ["NB", "Nouveau-Brunswick"], ["MB", "Manitoba"]];

// Le module reste chargé : sa mémoire dure entre les appels.
let province = "QC";

export function describe() {
  return JSON.stringify({
    name: "Jours fériés",
    version: "1.0.0",
    description: "Prochains jours fériés de ta province.",
    hosts: [{ host: "canada-holidays.ca", why: "Lire les jours fériés" }],
    settings: [{
      key: "province", label: "Province", kind: "choice", default: "QC",
      options: PROVINCES.map(([value, label]) => ({ value, label })),
    }],
    refresh_seconds: 21600,
    tools: [{
      name: "next_holidays",
      title: "Prochains jours fériés",
      description: "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
      parameters: { type: "object", properties: {} },
    }],
  });
}

export function configure(config) {
  const chosen = JSON.parse(config).province;
  // Lancer un texte rend une erreur, que la personne lit.
  if (!PROVINCES.some(([id]) => id === chosen)) throw `province inconnue : ${chosen}`;
  province = chosen;
}

export function call(tool) {
  if (tool !== "next_holidays") throw `outil inconnu : ${tool}`;
  const days = upcoming();
  return {
    summary: `Prochains jours fériés : ${days.map((day) => `${day.name}, ${day.when}`).join(" ; ")}.`,
    widgets: JSON.stringify([{
      type: "table", title: "Jours fériés", columns: ["Jour", "Date"], rows: days.map((day) => [day.name, day.when]),
    }]),
  };
}

export function refresh() {
  const [next] = upcoming();
  return JSON.stringify([{ type: "kpi", title: "Prochain congé", value: next.name, detail: next.when }]);
}

export function onAction(id) {
  throw `bouton inconnu : ${id}`;
}

export function onMessage() {
  return false;
}

export function onClose() {}

/** Jours fériés à venir ; l'API dit elle-même lequel est le prochain. */
function upcoming() {
  let body;
  try {
    body = httpRequest("GET", `https://canada-holidays.ca/api/v1/provinces/${province}`, [], undefined);
  } catch (error) {
    // Le texte de l'erreur rendue par l'hôte est dans `payload`.
    log(`jours fériés : ${error.payload}`);
    throw "le service des jours fériés ne répond pas";
  }
  const { holidays, nextHoliday } = JSON.parse(body).province;
  return [nextHoliday, ...holidays.filter((day) => day.date > nextHoliday.date)]
    .map((day) => ({ name: day.nameFr, when: spell(day.date) }));
}

/** « 2026-12-25 » devient « vendredi 25 décembre ». */
function spell(date) {
  const [year, month, day] = date.split("-").map(Number);
  const weekday = new Date(Date.UTC(year, month - 1, day)).getUTCDay();
  return `${DAYS[weekday]} ${day === 1 ? "1er" : day} ${MONTHS[month - 1]}`;
}
