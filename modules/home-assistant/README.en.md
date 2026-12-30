# Home Assistant

[Français](README.md) · **English** · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Lights, sensors, heating, locks and other devices from your [Home Assistant](https://www.home-assistant.io), on screen and by voice.

## What you can say

- “Turn on the living room lamp.”
- “Make the living room blue.”
- “What's the temperature in the bedroom?”

## Connect Home Assistant

1. In your Home Assistant profile, on the Security page, create a long-lived access token.
2. Paste it into **Long-lived access token**, along with the **Home Assistant address**.
3. Choose your entities, for example `light.*, climate.living_room`.

## Settings

- **Visible entities:** shown, and read by the assistant, without buttons.
- **Controllable entities:** shown with their buttons, and controlled by the assistant.
- **Entities always shown:** those on the home page. If empty, it shows scenes, scripts and the first 40 devices.

Albert recognizes an entity by its name, its aliases, the name of its device or its room, as Home Assistant knows them. Add an alias in Home Assistant, in the entity's settings, to call it something else.

## Security

Locks, alarms, garage doors and scenes require a touch on the screen: the assistant cannot operate them on its own. Scenes can be freed in the settings.

## Your data

The module only reaches the address of your Home Assistant.
