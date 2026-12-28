// Jours fériés, module d'AlbertOS en JavaScript.
//
// Chaque interface de wit/module.wit que l'hôte fournit s'importe par son nom et la version
// du contrat ; ce que le module doit écrire s'exporte dans `guest`, en camelCase.
import { execute } from "albertos:module/database@1.0.0-beta.3";
import { request } from "albertos:module/http@1.0.0-beta.3";
import { write as log } from "albertos:module/log@1.0.0-beta.3";

// Chaque texte français, et ses traductions.
const TEXTS = {
  "Jours fériés": { en: "Public holidays", es: "Festivos", it: "Giorni festivi", pt: "Feriados" },
  "Prochains jours fériés de ta province.": { en: "Upcoming public holidays in your province.", es: "Próximos festivos de tu provincia.", it: "Prossimi giorni festivi della tua provincia.", pt: "Próximos feriados da sua província." },
  "Lire les jours fériés": { en: "Read the public holidays", es: "Leer los festivos", it: "Leggere i giorni festivi", pt: "Ler os feriados" },
  "Prochains jours fériés": { en: "Upcoming public holidays", es: "Próximos festivos", it: "Prossimi giorni festivi", pt: "Próximos feriados" },
  "Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année.": { en: "Gives the upcoming public holidays in the province of the home, until the end of the year.", es: "Da los próximos festivos de la provincia de la casa, hasta fin de año.", it: "Dà i prossimi giorni festivi della provincia di casa, fino alla fine dell'anno.", pt: "Informa os próximos feriados da província da casa, até o fim do ano." },
  "province inconnue : ": { en: "unknown province: ", es: "provincia desconocida: ", it: "provincia sconosciuta: ", pt: "província desconhecida: " },
  "outil inconnu : ": { en: "unknown tool: ", es: "herramienta desconocida: ", it: "strumento sconosciuto: ", pt: "ferramenta desconhecida: " },
  "bouton inconnu : ": { en: "unknown button: ", es: "botón desconocido: ", it: "pulsante sconosciuto: ", pt: "botão desconhecido: " },
  "Prochains jours fériés : ": { en: "Upcoming public holidays: ", es: "Próximos festivos: ", it: "Prossimi giorni festivi: ", pt: "Próximos feriados: " },
  "Jour": { en: "Holiday", es: "Festivo", it: "Festività", pt: "Feriado" },
  "Date": { en: "Date", es: "Fecha", it: "Data", pt: "Data" },
  "Prochain congé": { en: "Next holiday", es: "Próximo festivo", it: "Prossima festività", pt: "Próximo feriado" },
  "jours fériés : ": { en: "public holidays: ", es: "festivos: ", it: "giorni festivi: ", pt: "feriados: " },
  "le service des jours fériés ne répond pas": { en: "the public holiday service isn't responding", es: "el servicio de festivos no responde", it: "il servizio dei giorni festivi non risponde", pt: "o serviço de feriados não responde" },
};
// Écriture d'une date : jours, mois, ordre et premier du mois.
const DATES = {
  fr: {
    days: ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    order: "{weekday} {day} {month}", first: "1er",
  },
  en: {
    days: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    order: "{weekday}, {month} {day}", first: "1",
  },
  es: {
    days: ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
    months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    order: "{weekday}, {day} de {month}", first: "1",
  },
  it: {
    days: ["domenica", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato"],
    months: ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    order: "{weekday} {day} {month}", first: "1º",
  },
  pt: {
    days: ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"],
    months: ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    order: "{weekday}, {day} de {month}", first: "1º",
  },
};
const PROVINCES = [["QC", "Québec"], ["ON", "Ontario"], ["NB", "Nouveau-Brunswick"], ["MB", "Manitoba"]];

// Le module reste chargé : sa mémoire dure entre les appels.
let province = "QC";
let language = "fr";

/** Texte dans la langue de l'appareil ; le français sert de repli. */
const tr = (french) => TEXTS[french][language] ?? french;
/** Texte dans toutes les langues, pour la description. */
const all = (french) => ({ fr: french, ...TEXTS[french] });

function describe() {
  // Un texte montré à la personne peut être donné dans plusieurs langues.
  return JSON.stringify({
    // Le même d'une version à l'autre. Mets ton nom d'auteur à la place d'« exemple ».
    id: "exemple.jours-feries",
    name: all("Jours fériés"),
    version: "1.0.0",
    description: all("Prochains jours fériés de ta province."),
    // Ce que la personne lui permet, avec la raison de chaque demande.
    permissions: [
      { name: "http", why: all("Lire les jours fériés"), hosts: ["canada-holidays.ca"] },
      // Une base SQLite privée, pour retenir la dernière réponse.
      { name: "database" },
    ],
    settings: [{
      key: "province", label: "Province", kind: "choice", default: "QC",
      options: PROVINCES.map(([value, label]) => ({ value, label })),
    }],
    refresh_seconds: 21600,
    tools: [{
      name: "next_holidays",
      title: all("Prochains jours fériés"),
      description: all("Donne les prochains jours fériés de la province de la maison, d'ici la fin de l'année."),
      parameters: { type: "object", properties: {} },
    }],
  });
}

function configure(config) {
  const { language: code, province: chosen } = JSON.parse(config);
  // « pt-BR » vaut « pt » ; une langue inconnue s'affiche en français.
  const [base] = code.split("-");
  language = base in DATES ? base : "fr";
  // Lancer un texte rend une erreur, que la personne lit.
  if (!PROVINCES.some(([id]) => id === chosen)) throw tr("province inconnue : ") + chosen;
  province = chosen;
  // La personne peut effacer ces données à tout moment : la table se recrée ici.
  sql("CREATE TABLE IF NOT EXISTS replies (province TEXT PRIMARY KEY, body TEXT)");
}

function call(tool) {
  if (tool !== "next_holidays") throw tr("outil inconnu : ") + tool;
  const days = upcoming();
  return {
    summary: `${tr("Prochains jours fériés : ")}${days.map((day) => `${day.name}, ${day.when}`).join(" ; ")}.`,
    images: [],
    widgets: JSON.stringify([{
      type: "table", title: tr("Jours fériés"), columns: [tr("Jour"), tr("Date")], rows: days.map((day) => [day.name, day.when]),
    }]),
  };
}

function refresh() {
  const [next] = upcoming();
  return JSON.stringify([{ type: "kpi", id: "next", title: tr("Prochain congé"), value: next.name, detail: next.when }]);
}

function onAction(id) {
  throw tr("bouton inconnu : ") + id;
}

function onMessage() {
  return false;
}

function onClose() {}

function onResponse() {
  return false;
}

// Permissions, identifiants et tâches : ce module ne s'en sert pas.
const onPermission = () => false;
const onCredential = () => false;
const onTask = () => false;
const run = () => "";

export const guest = {
  describe, configure, call, refresh, onAction, onMessage, onClose, onResponse, onPermission, onCredential, onTask, run,
};

/** Exécute une instruction. Les valeurs, ici des textes, se donnent à part, jamais dans `text`. */
function sql(text, ...values) {
  try {
    return execute(text, values.map((val) => ({ tag: "text", val })));
  } catch ({ payload }) {
    throw `${tr("jours fériés : ")}${payload.tag} ${payload.val ?? ""}`;
  }
}

/** Jours fériés à venir ; l'API dit elle-même lequel est le prochain. */
function upcoming() {
  try {
    const url = `https://canada-holidays.ca/api/v1/provinces/${province}`;
    let answer = request("GET", url, [], undefined);
    const year = JSON.parse(answer).province;
    // Après le dernier de l'année, ce sont ceux de la suivante.
    if (!year.nextHoliday) answer = request("GET", `${url}?year=${Number(year.holidays.at(-1).date.slice(0, 4)) + 1}`, [], undefined);
    sql("INSERT OR REPLACE INTO replies (province, body) VALUES (?, ?)", province, answer);
  } catch (error) {
    // Un échec de la base est déjà une phrase ; celui de l'hôte est dans `payload`.
    if (typeof error === "string") throw error;
    log(`${tr("jours fériés : ")}${error.payload ?? error}`);
  }
  // Sans réseau, la dernière réponse gardée suffit.
  const [row] = sql("SELECT body FROM replies WHERE province = ?", province).rows;
  if (!row) throw tr("le service des jours fériés ne répond pas");
  const body = row[0].val;
  const { holidays, nextHoliday = holidays[0] } = JSON.parse(body).province;
  // Le service nomme les jours en français et en anglais seulement.
  const name = language === "fr" ? "nameFr" : "nameEn";
  return [nextHoliday, ...holidays.filter((day) => day.date > nextHoliday.date)]
    .map((day) => ({ name: day[name], when: spell(day.date) }));
}

/** « 2026-12-25 » devient « vendredi 25 décembre », ou « Friday, December 25 ». */
function spell(date) {
  const [year, month, day] = date.split("-").map(Number);
  const weekday = new Date(Date.UTC(year, month - 1, day)).getUTCDay();
  const { days, months, order, first } = DATES[language];
  return order.replace("{weekday}", days[weekday]).replace("{day}", day === 1 ? first : day).replace("{month}", months[month - 1]);
}
