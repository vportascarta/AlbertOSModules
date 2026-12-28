#!/usr/bin/env python3
"""Montre ce qu'une vraie caméra ONVIF répond quand on lui demande ses alertes.

    scripts/essayer-alertes.py http://192.168.1.49:2020
    scripts/essayer-alertes.py --fermer http://192.168.1.49:1025/event-1025_1025

Demande le compte et le mot de passe, sans les afficher ni les garder. S'abonne, demande les
événements de plusieurs façons, puis se désabonne. Dure environ une minute : passe devant la
caméra quand il le dit. `--fermer` referme seulement un abonnement oublié, dont l'adresse est
dans le journal : une Tapo coupe les demandes tant qu'elle en a deux. Le résultat peut être partagé, le compte n'y est jamais écrit.
"""
import base64
import datetime
import getpass
import hashlib
import os
import re
import socket
import sys
import time
import urllib.parse

EVENTS = "http://www.onvif.org/ver10/events/wsdl"
NOTIFY = "http://docs.oasis-open.org/wsn/b-2"
GESTION = "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager"
WSS = "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss"

fermer_seul = sys.argv[1:2] == ["--fermer"]
adresses = sys.argv[2:] if fermer_seul else sys.argv[1:]
if len(adresses) != 1 or "@" in adresses[0] or not adresses[0].startswith("http"):
    sys.exit(__doc__)
base = adresses[0].rstrip("/")
hote = urllib.parse.urlsplit(base).hostname
compte = input("Compte de la caméra : ")
secret = getpass.getpass("Mot de passe : ")
avance = 0


def dire(texte):
    texte = str(texte)
    for cache in sorted({compte, secret} - {""}, key=len, reverse=True):
        texte = texte.replace(cache, "***")
    print(texte, flush=True)


def enveloppe(corps, action=None, vers=None):
    tete = ""
    if action:
        tete = f'<a:Action s:mustUnderstand="1">{action}</a:Action><a:To s:mustUnderstand="1">{vers}</a:To>'
    hasard = os.urandom(16)
    quand = (datetime.datetime.now(datetime.UTC) + datetime.timedelta(seconds=avance)).strftime("%Y-%m-%dT%H:%M:%SZ")
    preuve = base64.b64encode(hashlib.sha1(hasard + quand.encode() + secret.encode()).digest()).decode()
    nom = compte.replace("&", "&amp;").replace("<", "&lt;")
    tete += (f'<Security s:mustUnderstand="1" xmlns="{WSS}-wssecurity-secext-1.0.xsd"><UsernameToken><Username>{nom}</Username>'
             f'<Password Type="{WSS}-username-token-profile-1.0#PasswordDigest">{preuve}</Password>'
             f'<Nonce EncodingType="{WSS}-soap-message-security-1.0#Base64Binary">{base64.b64encode(hasard).decode()}</Nonce>'
             f'<Created xmlns="{WSS}-wssecurity-utility-1.0.xsd">{quand}</Created></UsernameToken></Security>')
    return ('<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" '
            f'xmlns:a="http://www.w3.org/2005/08/addressing"><s:Header>{tete}</s:Header><s:Body>{corps}</s:Body></s:Envelope>')


def envoyer(adresse, corps, attente=45, fermer=False, coupe=False):
    """Rend l'état, le corps et la durée ; dit la vraie erreur. `coupe` sépare tête et corps."""
    lieu = urllib.parse.urlsplit(adresse)
    corps = corps.encode()
    tete = (f"POST {lieu.path or '/'} HTTP/1.1\r\ncontent-type: application/soap+xml; charset=utf-8\r\n"
            f"user-agent: Mozilla/5.0 (compatible; AlbertOS)\r\naccept: */*\r\nhost: {lieu.netloc}\r\n"
            f"content-length: {len(corps)}\r\n{'connection: close' + chr(13) + chr(10) if fermer else ''}\r\n").encode()
    debut, recu, etape = time.monotonic(), b"", "connexion"
    try:
        with socket.create_connection((lieu.hostname, lieu.port or 80), timeout=5) as prise:
            etape = "envoi"
            prise.settimeout(attente)
            if coupe:
                prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                prise.sendall(tete)
                time.sleep(0.02)
                prise.sendall(corps)
            else:
                prise.sendall(tete + corps)
            etape = "réponse"
            while morceau := prise.recv(65536):
                recu += morceau
                debut_corps = recu.find(b"\r\n\r\n")
                taille = re.search(rb"(?i)content-length: *(\d+)", recu)
                if debut_corps > 0 and taille and len(recu) >= debut_corps + 4 + int(taille[1]):
                    break
    except OSError as erreur:
        return None, f"{etape} : {type(erreur).__name__} {erreur}, {len(recu)} octets reçus", time.monotonic() - debut
    duree = time.monotonic() - debut
    if not recu:
        return None, "la caméra a fermé la connexion sans rien répondre", duree
    tete_recue, _, texte = recu.partition(b"\r\n\r\n")
    return tete_recue.decode(errors="replace").splitlines()[0], texte.decode(errors="replace"), duree


def sans_noms(texte):
    return re.sub(r"<(/?)[\w-]+:", r"<\1", texte)


vus = 0


def raconter(quoi, reponse):
    global vus
    etat, texte, duree = reponse
    if etat is None:
        dire(f"  ÉCHEC  {quoi} ({duree:.1f} s) : {texte}")
        return False
    messages = re.findall(r"<NotificationMessage.*?</NotificationMessage>", sans_noms(texte), re.S)
    faute = re.search(r"<(?:Text|faultstring)[^>]*>([^<]*)<", sans_noms(texte))
    dire(f"  {etat[9:]}  {quoi} ({duree:.1f} s) : {len(texte)} octets, {len(messages)} événement(s)"
         + (f", {faute[1]}" if faute and "200" not in etat else ""))
    for message in messages:
        if vus < 6:
            vus += 1
            dire(f"      {re.sub(r'\s+', ' ', message)}")
    return "200" in etat


def abonner():
    adresse = evenements
    action = f"{EVENTS}/EventPortType/CreatePullPointSubscriptionRequest"
    corps = f'<CreatePullPointSubscription xmlns="{EVENTS}"><InitialTerminationTime>PT10M</InitialTerminationTime></CreatePullPointSubscription>'
    reponse = envoyer(adresse, enveloppe(corps, action, adresse))
    lieu = re.search(r"<SubscriptionReference.*?<Address[^>]*>\s*([^<\s]*)", sans_noms(reponse[1]), re.S)
    if not lieu:
        raconter("abonnement", reponse)
        sys.exit("Aucun abonnement.")
    recu = urllib.parse.urlsplit(lieu[1])
    place = recu._replace(netloc=f"{hote}:{recu.port or 80}").geturl()
    dire(f"  abonné : {place} ({reponse[2]:.2f} s)")
    return place


def tirer(place, secondes=5, limite=20, **options):
    corps = f'<PullMessages xmlns="{EVENTS}"><Timeout>PT{secondes}S</Timeout><MessageLimit>{limite}</MessageLimit></PullMessages>'
    return envoyer(place, enveloppe(corps, f"{EVENTS}/PullPointSubscription/PullMessagesRequest", place), secondes + 15, **options)


def quitter(place):
    raconter("désabonnement", envoyer(place, enveloppe(f'<Unsubscribe xmlns="{NOTIFY}"/>', f"{GESTION}/UnsubscribeRequest", place), 10))


if fermer_seul:
    quitter(base)
    sys.exit()

# L'heure de la caméra se demande sans compte.
reponse = envoyer(f"{base}/onvif/device_service", '<?xml version="1.0"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body><GetSystemDateAndTime xmlns="http://www.onvif.org/ver10/device/wsdl"/></s:Body></s:Envelope>')
utc = re.search(r"<UTCDateTime>.*?</UTCDateTime>", sans_noms(reponse[1]), re.S)
if utc:
    n = {cle: int(valeur) for cle, valeur in re.findall(r"<(\w+)>(\d+)<", utc[0])}
    avance = int((datetime.datetime(n["Year"], n["Month"], n["Day"], n["Hour"], n["Minute"], n["Second"], tzinfo=datetime.UTC)
                  - datetime.datetime.now(datetime.UTC)).total_seconds())
dire(f"Horloge de la caméra : {avance:+d} s")
evenements = f"{base}/onvif/service"

dire("\n1. S'abonner et demander aussitôt, trois fois de suite")
place = abonner()
for _ in range(3):
    raconter("demande", tirer(place))
quitter(place)

dire("\n2. S'abonner, attendre 5 s, puis demander d'autres façons")
place = abonner()
time.sleep(5)
raconter("comme Albert, 30 s", tirer(place, 30)) or raconter("la même, tout de suite après", tirer(place, 30))
raconter("connexion fermée à la fin", tirer(place, fermer=True))
raconter("en-tête et corps séparés", tirer(place, coupe=True))
raconter("un seul événement à la fois", tirer(place, limite=1))

dire("\n3. PASSE DEVANT LA CAMÉRA MAINTENANT (20 s)")
fin, vus = time.monotonic() + 20, 0
while time.monotonic() < fin:
    if not raconter("demande", tirer(place)):
        time.sleep(1)
quitter(place)
