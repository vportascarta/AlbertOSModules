# Google Maps

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · **Italiano** · [Português](README.pt.md)

Luoghi, durata dei tragitti in auto con il traffico e ora di partire per i tuoi tragitti abituali, con Google Maps.

## Che cosa puoi dire

- «La farmacia all'angolo è aperta?»
- «Quanto ci vuole per arrivare in aeroporto?»
- «Aggiungi un tragitto Lavoro verso via Roma 100, arrivo alle 9 nei giorni feriali.»
- «Togli il tragitto Lavoro.»

## Ottenere una chiave Google Maps

Google chiede un account di fatturazione, anche se resti nelle chiamate gratuite.

1. Crea un progetto in [Google Cloud](https://console.cloud.google.com/projectselector2/home/dashboard).
2. Collegalo a un [account di fatturazione](https://console.cloud.google.com/project/_/billing).
3. Nell'[elenco dei servizi](https://console.cloud.google.com/project/_/google/maps-apis/api-list), attiva **Places API (New)**, **Routes API** e **Maps Static API**.
4. Nella pagina delle [chiavi](https://console.cloud.google.com/projectselector/google/maps-apis/credentials), crea una chiave API e limitala a questi tre servizi.
5. Nella pagina delle [quote](https://console.cloud.google.com/project/_/google/maps-apis/quotas), imposta un limite al giorno per ogni servizio, come nella tabella.

| Servizio | Chiamate al giorno |
| --- | --- |
| Places API (New), text search | 32 |
| Routes API, Compute Routes | 160 |
| Maps Static API | 320 |

Per Maps Static API, imposta le due righe «al giorno», con e senza firma. Raggiunto il limite, Google rifiuta le chiamate fino al giorno dopo. Un avviso di budget, invece, non ferma la spesa.

## Impostazioni

- **Chiave Google Maps:** la chiave appena creata.
- **Anticipo:** il tempo in più rispetto al tragitto, per uscire e parcheggiare.

L'indirizzo di casa si imposta una volta sola, in **Impostazioni > Casa > Posizione**. Concedi **Esatta** a Google Maps in **Impostazioni > Applicazioni > Permessi**: i tuoi tragitti partono allora da casa tua. Va bene anche un indirizzo scritto a mano, con la sua città.

## I tuoi tragitti abituali

- Aggiungili a voce, o nell'amministrazione: **Applicazioni > Google Maps > Tragitti abituali**. La pagina ti mostra il luogo trovato da Google prima di salvare.
- Il modulo segue il traffico da 90 minuti prima della partenza, e suona quando bisogna partire.
- **Sto partendo** e **Non stavolta** fermano gli avvisi di quel tragitto per la giornata.
- Le notifiche **Ora di partire** e **Traffico insolito** si regolano a parte. La seconda all'inizio è silenziosa.
- Dieci tragitti al massimo.

## I tuoi dati

Google riceve l'indirizzo di casa, i luoghi che cerchi e quelli dei tuoi tragitti. I tragitti restano nel dispositivo.
