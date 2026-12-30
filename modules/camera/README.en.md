# Cameras

[Français](README.md) · **English** · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Your ONVIF cameras: an image on the home page, the live view in the Media page, and an alert when something moves.

## What you can say

- “Show me the yard.”
- “Which cameras do I have?”
- “Turn the garage camera to the door.”
- “Who is at the door?”, “Is there a car in the yard?”: with a model that reads images.

## Watch live

**Media > Cameras**, then tap a camera. **Next** goes to the following one. The home page button and your voice open it too.

## Add a camera

1. In the camera's app, turn on **ONVIF** if there is such a setting, and create a **camera account**. For a Tapo: **Advanced Settings > Camera Account**. It is not your account with the brand.
2. In the admin page, open **Applications > Cameras > Your cameras**, then **Add**.
3. Give a name, the address with the ONVIF port (`http://192.168.1.49:2020` for a Tapo, often port 80 elsewhere), the account and the password.
4. **Check** asks the camera and takes an image. The form then shows only what this camera allows.
5. Set it up, then **Save**. Four cameras at most.

Give the camera a fixed address in your router: otherwise it may change.

## Settings

- **Image on the home page:** how often to renew it, or no image.
- **Where the image comes from:** the camera's still image if it has one, otherwise one of its streams. The lightest is enough.
- **Live stream:** the one you watch. Preferably 1080p or less.
- **Alert me:** the kinds the camera announces: motion, person, vehicle, intrusion, line crossed, camera covered, doorbell. None at first. Some must also be turned on in the camera's app.
- **Between two alerts, at least:** so you are not disturbed all the time. Snow and headlights often trigger plain motion; **Person** is more reliable.

Each kind can also be set like any notification: shown, silent, analyzed or ignored.

## If it does not work

| Message | What to do |
| --- | --- |
| The camera refuses this account | Use the camera account, not the brand's |
| Something other than ONVIF | Check the port; turn on ONVIF in the app |
| Its image does not come | Try closing other apps watching it: many cameras accept only two or three streams |
| No alert arrives | Turn on this detection in the camera's app |

## Your data

Everything stays at home: the module only talks to your cameras. Nothing is recorded, except the last image, in memory. AlbertOS keeps the passwords and does not show them again.
