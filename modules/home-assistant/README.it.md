# Home Assistant

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · **Italiano** · [Português](README.pt.md)

Luci, sensori, riscaldamento, serrature e altri apparecchi del tuo [Home Assistant](https://www.home-assistant.io), sullo schermo e a voce.

## Che cosa puoi dire

- «Accendi la lampada del salotto.»
- «Metti il salotto in blu.»
- «Che temperatura c'è in camera?»

## Collegare Home Assistant

1. Nel tuo profilo Home Assistant, pagina Sicurezza, crea un token di accesso di lunga durata.
2. Incollalo in **Token di accesso a lunga durata**, insieme all'**Indirizzo di Home Assistant**.
3. Scegli le tue entità, per esempio `light.*, climate.salotto`.

## Impostazioni

- **Entità visibili:** mostrate e lette dall'assistente, senza pulsanti.
- **Entità comandabili:** mostrate con i loro pulsanti e comandate dall'assistente.
- **Entità sempre mostrate:** quelle della pagina di riposo. Se vuoto, mostra le scene, gli script e i primi 40 apparecchi.

Albert riconosce un'entità dal suo nome, dai suoi alias, dal nome del suo dispositivo o dalla sua stanza, come li conosce Home Assistant. Aggiungi un alias in Home Assistant, nelle impostazioni dell'entità, per chiamarla in un altro modo.

## Sicurezza

Serrature, allarmi, garage e scene richiedono un tocco sullo schermo: l'assistente da solo non può azionarli. Le scene possono essere liberate nelle impostazioni.

## I tuoi dati

Il modulo raggiunge solo l'indirizzo del tuo Home Assistant.
