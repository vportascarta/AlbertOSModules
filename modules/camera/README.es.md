# Cámaras

[Français](README.md) · [English](README.en.md) · **Español** · [Italiano](README.it.md) · [Português](README.pt.md)

Tus cámaras ONVIF: una imagen en la página de reposo, el directo en la página Multimedia y una alerta cuando algo se mueve.

## Lo que puedes decir

- «Enséñame el patio.»
- «¿Qué cámaras tengo?»
- «Gira la cámara del garaje hacia la puerta.»
- «¿Quién está en la puerta?», «¿Hay un coche en el patio?»: con un modelo que lee imágenes.

## Ver el directo

**Multimedia > Cámaras**, y toca una cámara. **Siguiente** pasa a la próxima. El botón de la página de reposo y la voz también lo abren.

## Añadir una cámara

1. En la aplicación de la cámara, activa **ONVIF** si es un ajuste, y crea una **cuenta de cámara**. En una Tapo: **Ajustes avanzados > Cuenta de la cámara**. No es tu cuenta con la marca.
2. En la administración, abre **Aplicaciones > Cámaras > Tus cámaras** y luego **Añadir**.
3. Da un nombre, la dirección con el puerto ONVIF (`http://192.168.1.49:2020` para una Tapo, a menudo el puerto 80 en otras), la cuenta y la contraseña.
4. **Comprobar** consulta la cámara y toma una imagen. Después, el formulario muestra solo lo que esta cámara permite.
5. Ajusta y **Guarda**. Cuatro cámaras como máximo.

Dale a la cámara una dirección fija en tu router: si no, puede cambiar.

## Ajustes

- **Imagen en la página de reposo:** cada cuánto renovarla, o ninguna imagen.
- **De dónde viene la imagen:** la imagen fija de la cámara si la ofrece; si no, uno de sus flujos. El más ligero basta.
- **Flujo en directo:** el que miras. Mejor en 1080p o menos.
- **Avisarme:** los tipos que la cámara anuncia: movimiento, persona, vehículo, intrusión, línea cruzada, cámara tapada, timbre. Ninguno al principio. Algunos también se activan en la aplicación de la cámara.
- **Entre dos alertas, al menos:** para no molestarte sin parar. La nieve y los faros suelen activar el simple movimiento; **Persona** es más seguro.

Cada tipo se ajusta también como una notificación: mostrada, silenciosa, analizada o ignorada.

## Si no funciona

| Mensaje | Qué hacer |
| --- | --- |
| La cámara rechaza esta cuenta | Usa la cuenta de la cámara, no la de la marca |
| Algo que no es ONVIF | Comprueba el puerto; activa ONVIF en la aplicación |
| Su imagen no llega | Cierra otras aplicaciones que la miren: muchas cámaras solo aceptan dos o tres flujos |
| No llega ninguna alerta | Activa esa detección en la aplicación de la cámara |

## Tus datos

Todo se queda en casa: el módulo solo habla con tus cámaras. No se graba nada, salvo la última imagen, en memoria. AlbertOS guarda las contraseñas y no las vuelve a mostrar.
