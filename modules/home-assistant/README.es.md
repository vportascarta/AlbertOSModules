# Home Assistant

[Français](README.md) · [English](README.en.md) · **Español** · [Italiano](README.it.md) · [Português](README.pt.md)

Luces, sensores, calefacción, cerraduras y otros aparatos de tu [Home Assistant](https://www.home-assistant.io), en la pantalla y con la voz.

## Lo que puedes decir

- «Enciende la lámpara del salón.»
- «Pon el salón en azul.»
- «¿Qué temperatura hace en el dormitorio?»

## Conectar Home Assistant

1. En tu perfil de Home Assistant, página Seguridad, crea un token de acceso de larga duración.
2. Pégalo en **Token de acceso de larga duración**, junto con la **Dirección de Home Assistant**.
3. Elige tus entidades, por ejemplo `light.*, climate.salon`.

## Ajustes

- **Entidades visibles:** mostradas y leídas por el asistente, sin botones.
- **Entidades controlables:** mostradas con sus botones y controladas por el asistente.
- **Entidades mostradas permanentemente:** las de la página de reposo. Vacío, muestra las escenas, los scripts y los 40 primeros aparatos.

Albert reconoce una entidad por su nombre, sus alias, el nombre de su dispositivo o su habitación, tal como los conoce Home Assistant. Añade un alias en Home Assistant, en los ajustes de la entidad, para llamarla de otra manera.

## Seguridad

Las cerraduras, alarmas, garajes y escenas piden un toque en la pantalla: el asistente no puede accionarlas por sí solo. Las escenas se pueden liberar en los ajustes.

## Tus datos

El módulo solo se conecta a la dirección de tu Home Assistant.
