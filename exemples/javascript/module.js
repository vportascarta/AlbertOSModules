// Jours fériés, module d'AlbertOS en JavaScript.
//
// Chaque fonction de wit/module.wit que l'hôte fournit s'importe par son nom ;
// celles que le module doit écrire s'exportent, en camelCase.
import httpRequest from "http-request";
import log from "log";

const DAYS = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
const MONTHS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const DAYS_EN = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS_EN = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const PROVINCES = [["QC", "Québec"], ["ON", "Ontario"], ["NB", "Nouveau-Brunswick"], ["MB", "Manitoba"]];

// Le module reste chargé : sa mémoire dure entre les appels.
let province = "QC";
let english = false;

/** Choisit le texte dans la langue de l'appareil. */
const tr = (fr, en) => (english ? en : fr);

export function describe() {
  // Un texte montré à la personne peut être donné dans plusieurs langues.
  return JSON.stringify({
    name: { fr: "Jours fériés", en: "Public holidays" },
    version: "1.0.0",
    description: { fr: "Prochains jours fériés de ta province.", en: "Upcoming public holidays in your province." },
    hosts: [{ host: "canada-holidays.ca", why: { fr: "Lire les jours fériés", en: "Read the public holidays" } }],
    settings: [{
      key: "province", label: "Province", kind: "choice", default: "QC",
      options: PROVINCES.map(([value, label]) => ({ value, label })),
    }],
    refresh_seconds: 21600,
    tools: [{
      name: "next_holidays",
      title: { fr: "Prochains jours fériés", en: "Upcoming public holidays" },
      description: {
        fr: "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.",
        en: "Gives the upcoming public holidays in the province of the home, until the end of the year.",
      },
      parameters: { type: "object", properties: {} },
    }],
  });
}

export function configure(config) {
  const { language, province: chosen } = JSON.parse(config);
  english = language.startsWith("en");
  // Lancer un texte rend une erreur, que la personne lit.
  if (!PROVINCES.some(([id]) => id === chosen)) throw tr("province inconnue : ", "unknown province: ") + chosen;
  province = chosen;
}

export function call(tool) {
  if (tool !== "next_holidays") throw tr("outil inconnu : ", "unknown tool: ") + tool;
  const days = upcoming();
  return {
    summary: `${tr("Prochains jours fériés : ", "Upcoming public holidays: ")}${days.map((day) => `${day.name}, ${day.when}`).join(" ; ")}.`,
    widgets: JSON.stringify([{
      type: "table", title: tr("Jours fériés", "Public holidays"), columns: [tr("Jour", "Holiday"), "Date"], rows: days.map((day) => [day.name, day.when]),
    }]),
  };
}

export function refresh() {
  const [next] = upcoming();
  return JSON.stringify([{ type: "kpi", id: "next", title: tr("Prochain congé", "Next holiday"), value: next.name, detail: next.when }]);
}

export function onAction(id) {
  throw tr("bouton inconnu : ", "unknown button: ") + id;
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
    log(tr("jours fériés : ", "public holidays: ") + error.payload);
    throw tr("le service des jours fériés ne répond pas", "the public holiday service isn't responding");
  }
  const { holidays, nextHoliday } = JSON.parse(body).province;
  return [nextHoliday, ...holidays.filter((day) => day.date > nextHoliday.date)]
    .map((day) => ({ name: tr(day.nameFr, day.nameEn), when: spell(day.date) }));
}

/** « 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 ». */
function spell(date) {
  const [year, month, day] = date.split("-").map(Number);
  const weekday = new Date(Date.UTC(year, month - 1, day)).getUTCDay();
  if (english) return `${DAYS_EN[weekday]}, ${MONTHS_EN[month - 1]} ${day}`;
  return `${DAYS[weekday]} ${day === 1 ? "1er" : day} ${MONTHS[month - 1]}`;
}
