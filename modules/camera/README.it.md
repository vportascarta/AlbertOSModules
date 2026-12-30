# Telecamere

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · **Italiano** · [Português](README.pt.md)

Le tue telecamere ONVIF: un'immagine nella pagina di riposo, la diretta nella pagina Media e un avviso quando qualcosa si muove.

## Cosa puoi dire

- «Mostrami il cortile.»
- «Quali telecamere ho?»
- «Gira la telecamera del garage verso la porta.»
- «Chi è alla porta?», «C’è un’auto in cortile?»: con un modello che legge le immagini.

## Vedere la diretta

**Media > Telecamere**, poi tocca una telecamera. **Successivo** passa alla prossima. Anche il pulsante della pagina di riposo e la voce la aprono.

## Aggiungere una telecamera

1. Nell'app della telecamera, attiva **ONVIF** se è un'impostazione, e crea un **account della telecamera**. Per una Tapo: **Impostazioni avanzate > Account videocamera**. Non è il tuo account presso la marca.
2. Nell'amministrazione, apri **Applicazioni > Telecamere > Le tue telecamere**, poi **Aggiungi**.
3. Indica un nome, l'indirizzo con la porta ONVIF (`http://192.168.1.49:2020` per una Tapo, spesso la porta 80 altrove), l'account e la password.
4. **Verifica** interroga la telecamera e prende un'immagine. Il modulo mostra poi solo ciò che questa telecamera permette.
5. Regola, poi **Salva**. Quattro telecamere al massimo.

Assegna alla telecamera un indirizzo fisso nel router: altrimenti può cambiare.

## Impostazioni

- **Immagine nella pagina di riposo:** ogni quanto rinnovarla, o nessuna immagine.
- **Da dove viene l'immagine:** l'immagine fissa della telecamera se la offre, altrimenti uno dei suoi flussi. Il più leggero basta.
- **Flusso in diretta:** quello che guardi. Meglio in 1080p o meno.
- **Avvisami:** i tipi che la telecamera annuncia: movimento, persona, veicolo, intrusione, linea attraversata, telecamera coperta, campanello. Nessuno all'inizio. Alcuni vanno attivati anche nell'app della telecamera.
- **Tra due avvisi, almeno:** per non essere disturbato di continuo. La neve e i fari attivano spesso il semplice movimento; **Persona** è più affidabile.

Ogni tipo si regola anche come una notifica: mostrata, silenziosa, analizzata o ignorata.

## Se non funziona

| Messaggio | Cosa fare |
| --- | --- |
| La telecamera rifiuta questo account | Usa l'account della telecamera, non quello della marca |
| Qualcosa di diverso da ONVIF | Controlla la porta; attiva ONVIF nell'app |
| La sua immagine non arriva | Prova a chiudere le altre app che la guardano: molte telecamere accettano solo due o tre flussi |
| Non arriva alcun avviso | Attiva questo rilevamento nell'app della telecamera |

## I tuoi dati

Tutto resta a casa: il modulo parla solo con le tue telecamere. Nulla viene registrato, tranne l'ultima immagine, in memoria. AlbertOS conserva le password e non le mostra più.
