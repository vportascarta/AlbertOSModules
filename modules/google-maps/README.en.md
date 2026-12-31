# Google Maps

[Français](README.md) · **English** · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Places, driving times with traffic, and when to leave for your regular routes, from Google Maps.

## What you can say

- “Is the corner pharmacy open?”
- “How long does it take to get to the airport?”
- “Add a Work route to 100 Main Street, arriving at 9 on weekdays.”
- “Remove the Work route.”

## Get a Google Maps key

Google asks for a billing account, even if you stay within its free calls.

1. Create a project in [Google Cloud](https://console.cloud.google.com/projectselector2/home/dashboard).
2. Link it to a [billing account](https://console.cloud.google.com/project/_/billing).
3. In the [list of services](https://console.cloud.google.com/project/_/google/maps-apis/api-list), enable **Places API (New)**, **Routes API** and **Maps Static API**.
4. On the [keys](https://console.cloud.google.com/projectselector/google/maps-apis/credentials) page, create an API key and restrict it to these three services.
5. On the [quotas](https://console.cloud.google.com/project/_/google/maps-apis/quotas) page, set a daily limit for each service, as in the table.

| Service | Calls per day |
| --- | --- |
| Places API (New), text search | 32 |
| Routes API, Compute Routes | 160 |
| Maps Static API | 320 |

For Maps Static API, set both “per day” rows, with and without a signature. Once the limit is reached, Google refuses calls until the next day. A budget alert does not stop spending.

## Settings

- **Google Maps key:** the key you just created.
- **Extra time:** the time kept on top of the route, to get out and park.

The home address is set only once, in **Settings > Home > Location**. Allow **Exact** for Google Maps in **Settings > Applications > Permissions**: your routes then start from your home. An address typed by hand works too, with its city.

## Your regular routes

- Add them by voice, or in the admin page: **Applications > Google Maps > Regular routes**. The page shows you the place Google found before saving.
- The module follows traffic from 90 minutes before departure, and rings when it's time to leave.
- **On my way** and **Not this time** stop the reminders for that route for the day.
- The **Time to leave** and **Unusual traffic** notifications are set separately. The second is silent by default.
- Ten routes at most.

## Your data

Google receives the home address, the places you look for and those in your routes. The routes stay in the device.
