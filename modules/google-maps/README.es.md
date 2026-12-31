# Google Maps

[Français](README.md) · [English](README.en.md) · **Español** · [Italiano](README.it.md) · [Português](README.pt.md)

Lugares, duración de los trayectos en coche con tráfico y hora de salir para tus trayectos habituales, con Google Maps.

## Lo que puedes decir

- «¿Está abierta la farmacia de la esquina?»
- «¿Cuánto se tarda en llegar al aeropuerto?»
- «Añade un trayecto Trabajo a la calle Mayor 100, llegada a las 9 entre semana.»
- «Quita el trayecto Trabajo.»

## Conseguir una clave de Google Maps

Google pide una cuenta de facturación, aunque no pases de sus llamadas gratuitas.

1. Crea un proyecto en [Google Cloud](https://console.cloud.google.com/projectselector2/home/dashboard).
2. Vincúlalo a una [cuenta de facturación](https://console.cloud.google.com/project/_/billing).
3. En la [lista de servicios](https://console.cloud.google.com/project/_/google/maps-apis/api-list), activa **Places API (New)**, **Routes API** y **Maps Static API**.
4. En la página de [claves](https://console.cloud.google.com/projectselector/google/maps-apis/credentials), crea una clave de API y limítala a estos tres servicios.
5. En la página de [cuotas](https://console.cloud.google.com/project/_/google/maps-apis/quotas), fija un límite diario para cada servicio, como en la tabla.

| Servicio | Llamadas al día |
| --- | --- |
| Places API (New), text search | 32 |
| Routes API, Compute Routes | 160 |
| Maps Static API | 320 |

Para Maps Static API, ajusta las dos líneas «por día», con y sin firma. Al llegar al límite, Google rechaza las llamadas hasta el día siguiente. Una alerta de presupuesto no detiene el gasto.

## Ajustes

- **Clave de Google Maps:** la clave que acabas de crear.
- **Margen:** el tiempo añadido al trayecto, para salir y aparcar.

La dirección de casa se ajusta una sola vez, en **Ajustes > Casa > Ubicación**. Permite **Exacta** a Google Maps en **Ajustes > Aplicaciones > Permisos**: tus trayectos salen entonces de tu casa. Una dirección escrita a mano también sirve, con su ciudad.

## Tus trayectos habituales

- Añádelos con la voz, o en la administración: **Aplicaciones > Google Maps > Trayectos habituales**. La página te muestra el lugar encontrado por Google antes de guardar.
- El módulo sigue el tráfico desde 90 minutos antes de la salida, y suena cuando hay que salir.
- **Ya salgo** y **Esta vez no** detienen los avisos de ese trayecto durante el día.
- Las notificaciones **Hora de salir** y **Tráfico inusual** se ajustan por separado. La segunda es silenciosa al principio.
- Diez trayectos como máximo.

## Tus datos

Google recibe la dirección de casa, los lugares que buscas y los de tus trayectos. Los trayectos se quedan en el dispositivo.
