#!/usr/bin/env python3
"""Faux Google Maps, pour essayer le module sans clé ni dépense :

    python3 essais/faux_google.py 8099
    GOOGLE_MAPS_ESSAI=127.0.0.1:8099 ./compiler.sh /tmp/google-maps.wasm
    albertos module /tmp/google-maps.wasm --hote 127.0.0.1:8099 --reglage key=essai \
        --position '{"address":"12 rue Exemple","place":"Alma"}' travel_time '{"destination":"pharmacie"}'

Avec la clé « refus », Google refuse tout ; avec « sanscarte », il refuse la carte ; avec
« sansroute », aucune route ne mène au lieu ; avec « panne », les trajets échouent.
Un `save_route` suivi de `--geste skip:99:2026-01-01` rafraîchit la tuile tout de suite.
Ne livre jamais un module compilé avec GOOGLE_MAPS_ESSAI.
"""

import json
import struct
import sys
import zlib
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

DAYS = "lundi mardi mercredi jeudi vendredi samedi dimanche".split()


def picture(width=960, height=540):
    """PNG gris, de la taille d'une vraie carte."""

    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = (b"\0" + b"\xd8" * width) * height
    header = struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", header) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def place(key, name):
    return {
        "id": key,
        "displayName": {"text": name},
        "formattedAddress": "1 rue Principale, Montréal, QC",
        "location": {"latitude": 45.52, "longitude": -73.58},
        "timeZone": {"id": "America/Toronto"},
    }


def search(body):
    query = body["textQuery"]
    if "nulle part" in query:
        return {}
    found = place("lieu-" + str(zlib.crc32(query.encode())), query)
    if body["pageSize"] > 1:
        closing = datetime.now(timezone.utc) + timedelta(hours=2)
        found |= {
            "businessStatus": "OPERATIONAL",
            "rating": 4.4,
            "userRatingCount": 1234,
            "nationalPhoneNumber": "(514) 555-0100",
            "websiteUri": "https://www.exemple.ca/",
            "currentOpeningHours": {
                "openNow": True,
                "nextCloseTime": closing.strftime("%Y-%m-%dT%H:00:00Z"),
                "weekdayDescriptions": [f"{day}: 09:00 – 21:00" for day in DAYS],
            },
        }
    return {"places": [found]}


ROUTE = {
    "distanceMeters": 12400,
    "duration": "2040s",
    "staticDuration": "1440s",
    "description": "A-20 O",
    "polyline": {"encodedPolyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@"},
}


class Google(BaseHTTPRequestHandler):
    def answer(self, status, body, kind="application/json"):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if parse_qs(urlparse(self.path).query).get("key") == ["sanscarte"]:
            self.answer(403, b"The Google Maps Platform server rejected your request.", "text/plain")
        else:
            self.answer(200, picture(), "image/png")

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        print(self.path, json.dumps(body, ensure_ascii=False), flush=True)
        if self.headers["X-Goog-Api-Key"] == "refus":
            error = {"code": 400, "message": "API key not valid.", "status": "INVALID_ARGUMENT"}
            self.answer(400, json.dumps({"error": error}).encode())
        elif self.path.endswith(":searchText"):
            self.answer(200, json.dumps(search(body)).encode())
        elif self.headers["X-Goog-Api-Key"] == "panne":
            self.answer(500, b"{}")
        else:
            routes = [] if self.headers["X-Goog-Api-Key"] == "sansroute" else [ROUTE]
            self.answer(200, json.dumps({"routes": routes} if routes else {}).encode())


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Google).serve_forever()
