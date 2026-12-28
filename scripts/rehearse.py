#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Fills a new notenwart with an invented library, as people use it through the API, and tells later whether all of it is
there again: how a backup and its restoration are tried. Python's standard library alone.

    rehearse.py fill URL STATE < what `notenwart set-up` printed    a library, and what everyone sees of it in STATE
    rehearse.py busy URL STATE SECONDS                              goes on adding and deleting, and notes what was answered
    rehearse.py compare URL STATE                                   signs in again and compares everything, file by file
    rehearse.py whole URL STATE SINCE                               after `busy`: what was there at SINCE (Unix time) is
                                                                    there, and every file the library names can be read

STATE holds the passwords of the invented people. URL is the public address; the server is asked on this machine.
"""

import hashlib
import http.client
import json
import secrets
import struct
import sys
import time
import urllib.parse
from pathlib import Path

API = "/notenwart/api/v1"
# What changes by itself: when somebody last opened a link.
VOLATILE = {"last_used_on"}


def fail(message):
    sys.exit(f"rehearse: {message}")


class Server:
    def __init__(self, url):
        parts = urllib.parse.urlsplit(url)
        self.host, self.port = parts.netloc, parts.port or 80

    def ask(self, method, path, body=None, token=None, headers=None, kind="application/json"):
        """The status and the bytes of the answer."""
        headers = {"Host": self.host, **(headers or {})}
        if token:
            headers["Authorization"] = f"Bearer {token}"
        if body is not None:
            headers["Content-Type"] = kind
            if not isinstance(body, bytes):
                body = json.dumps(body).encode()
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=120)
        try:
            connection.request(method, path, body, headers)
            answer = connection.getresponse()
            return answer.status, answer.read()
        finally:
            connection.close()

    def get(self, method, path, *args, **more):
        """The answer, which must be a good one: JSON, or bytes."""
        status, answer = self.ask(method, path, *args, **more)
        if not 200 <= status < 300:
            fail(f"{method} {path}: {status} {answer[:300]!r}")
        try:
            return json.loads(answer) if answer else None
        except ValueError:
            return answer

    def sign_in(self, address, password):
        return self.get("POST", "/v1/sessions", {"address": address, "password": password})["token"]

    def choose(self, link, password):
        self.get("POST", "/v1/password-links/redeem", {"token": link.strip().partition("#")[2], "password": password})


def pdf(title, pages):
    """A PDF with a page for each heading, no two alike. Each has a picture of 90 KB, like a scan: originals of at most 64 KiB
    are kept in the database, and those in the folder are to be tried, too."""
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>", b"", b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    kids = []

    def add(body, content=None):
        if content is not None:
            body = f"<< {body} /Length {len(content)} >>\nstream\n".encode() + content + b"\nendstream"
        objects.append(body if isinstance(body, bytes) else body.encode())
        return len(objects)

    for heading in pages:
        text = f"BT /F 20 Tf 60 760 Td ({heading}) Tj 160 -40 Td ({title}) Tj ET\nq 90 0 0 90 440 40 cm /I Do Q\n"
        for staff in range(6):
            for line in range(5):
                y = 640 - staff * 75 - line * 7
                text += f"0.7 w 60 {y} m 535 {y} l S\n"
        picture = add("/Type /XObject /Subtype /Image /Width 300 /Height 300 /ColorSpace /DeviceGray /BitsPerComponent 8",
                      secrets.token_bytes(90_000))
        content = add("", text.encode("latin-1"))
        page = add(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {content} 0 R "
                   f"/Resources << /Font << /F 3 0 R >> /XObject << /I {picture} 0 R >> >> >>")
        kids.append(f"{page} 0 R")
    objects[1] = f"<< /Type /Pages /Kids [{' '.join(kids)}] /Count {len(kids)} >>".encode()
    out, places = b"%PDF-1.7\n", []
    for number, body in enumerate(objects, 1):
        places.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    start, size = len(out), len(objects) + 1
    out += f"xref\n0 {size}\n0000000000 65535 f \n".encode() + b"".join(b"%010d 00000 n \n" % place for place in places)
    return out + f"trailer\n<< /Root 1 0 R /Size {size} >>\nstartxref\n{start}\n%%EOF\n".encode()


def silence(seconds):
    data = b"\x80" * (8000 * seconds)
    head = b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 8000, 8000, 1, 8) + b"data" + struct.pack("<I", len(data))
    return b"RIFF" + struct.pack("<I", len(head) + len(data)) + head + data


def day(offset):
    return time.strftime("%Y-%m-%d", time.localtime(time.time() + offset * 86400))


def strokes(colour):
    points = [[0.15 + n / 50, 0.2 + (n % 3) / 100] for n in range(12)]
    return {"1": [{"tool": "pen", "colour": colour, "width": 0.004, "points": points}]}


WORKS = {
    "Marsch der Laternen": ("Mara Lindqvist", ["Direktion", "Trompete 1", "Trompete 2", "Horn"]),
    "Abendlied am See": ("Tobias Rehwinkel", ["Direktion", "Trompete 1", "Horn"]),
    "Kleine Hafensuite": ("Ida Sommerfeld", ["Direktion", "Trompete 1", "Trompete 2", "Horn"]),
}
PEOPLE = {"lib": ("Jona Birkholz", "library"), "lea": ("Lea Morgenroth", "leader"),
          "tim": ("Tim Feldhaus", "member"), "hana": ("Hana Winterberg", "member")}


def add_work(server, token, instruments, title, composer, labels):
    """A work with a file and its parts: their ids, and what was uploaded."""
    work = server.get("POST", f"{API}/works", {"title": title, "composer": composer, "publisher": "Verlag Beispiel",
                                               "duration_seconds": 245, "tags": ["Konzert"]}, token)["id"]
    content = pdf(title, [label for label in labels for _ in range(2)])
    name = urllib.parse.quote(f"{title}.pdf")
    source = server.get("POST", f"{API}/works/{work}/sources?name={name}", content, token, kind="application/pdf")["id"]
    parts = {}
    for index, label in enumerate(labels):
        instrument, _, number = label.partition(" ")
        part = {"source": source, "label": label, "pages": [2 * index + 1, 2 * index + 2]}
        if instrument in instruments:
            part |= {"instrument": instruments[instrument]} | ({"number": int(number)} if number else {})
        parts[label] = server.get("POST", f"{API}/works/{work}/parts", part, token)["id"]
    return {"work": work, "source": source, "parts": parts, "sha256": hashlib.sha256(content).hexdigest()}


def fill(server, state, printed):
    links = [line.strip() for line in printed.splitlines() if "#" in line and "://" in line]
    if not links:
        fail("no link in what set-up printed")
    state["passwords"] = {name: secrets.token_hex(16) for name in ["ada", *PEOPLE]}
    state["addresses"] = {name: f"{name}@band.example" for name in state["passwords"]}
    server.choose(links[-1], state["passwords"]["ada"])
    ada = server.sign_in(state["addresses"]["ada"], state["passwords"]["ada"])
    server.get("POST", f"{API}/library", {"name": "Stadtkapelle Beispiel", "language": "de"}, ada)
    tokens, accounts = {"ada": ada}, {}
    for name, (shown, role) in PEOPLE.items():
        new = {"name": shown, "address": state["addresses"][name], "role": role}
        added = server.get("POST", f"{API}/people", new, ada)
        accounts[name] = added["account"]
        server.choose(added["link"]["url"], state["passwords"][name])
        tokens[name] = server.sign_in(state["addresses"][name], state["passwords"][name])
    instruments = {one["name"]: one["id"] for one in server.get("GET", f"{API}/instruments", token=ada)}
    band = server.get("POST", f"{API}/ensembles", {"name": "Blaskapelle", "description": "dienstags"}, ada)["id"]
    trumpet, horn = instruments["Trompete"], instruments["Horn"]
    for name, leads, plays in [("lea", True, []), ("tim", False, [{"instrument": trumpet, "number": 1}]),
                               ("hana", False, [{"instrument": horn}])]:
        server.get("PUT", f"{API}/ensembles/{band}/members/{accounts[name]}", {"leads": leads, "plays": plays}, ada)
    works = {t: add_work(server, tokens["lib"], instruments, t, c, labels) for t, (c, labels) in WORKS.items()}
    march, lake, harbour = works.values()
    server.get("POST", f"{API}/ensembles/{band}/works", {"works": [one["work"] for one in works.values()]}, tokens["lib"])
    server.get("PUT", f"{API}/ensembles/{band}/grants/{accounts['hana']}/{march['parts']['Direktion']}", token=tokens["lea"])
    own, shared = march["parts"]["Trompete 1"], f"{march['parts']['Trompete 1']}/markings/{band}"
    server.get("PUT", f"{API}/parts/{own}/markings", {"pages": strokes("#b3261e"), "since": None}, tokens["tim"])
    server.get("PUT", f"{API}/parts/{shared}", {"pages": strokes("#1a56b0"), "since": None}, tokens["lea"])
    loan = {"item": "Horn", "borrower": accounts["hana"], "due_on": day(14)}
    server.get("POST", f"{API}/works/{lake['work']}/loans", loan, tokens["lib"])
    server.get("POST", f"{API}/works/{lake['work']}/loans", {"item": "Satz", "borrower_name": "Chor nebenan"}, tokens["lib"])
    link = {"name": "Aushilfe Trompete", "parts": [march["parts"]["Trompete 2"]], "expires_on": day(30)}
    state["guest"] = server.get("POST", f"{API}/ensembles/{band}/guest-links", link, tokens["lea"])["url"].partition("#")[2]
    recording = f"{API}/works/{harbour['work']}/recordings?name=a.wav&title=Probe&kind=full&origin=recorded&duration_seconds=12"
    server.get("POST", recording, silence(12), tokens["lea"], kind="audio/wav")
    concert = {"name": "Herbstkonzert", "date": day(40), "start_time": "19:30", "venue": "Stadthalle"}
    programme = server.get("POST", f"{API}/ensembles/{band}/programmes", concert, tokens["lea"])["id"]
    items = [{"kind": "work", "work": march["work"]}, {"kind": "break", "label": "Pause", "duration_seconds": 900},
             {"kind": "work", "work": lake["work"], "note": "leise"}]
    server.get("PUT", f"{API}/programmes/{programme}/items", {"items": items}, tokens["lea"])
    state |= {"band": band, "programme": programme, "works": works, "accounts": accounts, "instruments": instruments}
    settled(server, state)
    state["seen"] = seen(server, state)


def settled(server, state):
    """Waits until the members get their parts and every file was read."""
    until = time.time() + 180
    tim = server.sign_in(state["addresses"]["tim"], state["passwords"]["tim"])
    lib = server.sign_in(state["addresses"]["lib"], state["passwords"]["lib"])
    for one in state["works"].values():
        for path, token in [(f"/parts/{one['parts']['Trompete 1']}/file", tim), (f"/sources/{one['source']}/proposals", lib)]:
            while (said := server.ask("GET", API + path, token=token))[0] != 200:
                if time.time() > until:
                    fail(f"{path} is not there after three minutes: {said}")
                time.sleep(0.3)


def steady(value):
    if isinstance(value, dict):
        return {key: steady(one) for key, one in sorted(value.items()) if key not in VOLATILE}
    return [steady(one) for one in value] if isinstance(value, list) else value


def seen(server, state):
    """Everything everyone gets, by who and what: what the API says, and the hash of each file."""
    out = {}

    def look(who, path, token, headers=None):
        status, answer = server.ask("GET", path, token=token, headers=headers)
        try:
            out[f"{who} {path}"] = [status, steady(json.loads(answer))]
        except ValueError:
            out[f"{who} {path}"] = [status, hashlib.sha256(answer).hexdigest()]

    works = state["works"].values()
    for who, password in state["passwords"].items():
        token = server.sign_in(state["addresses"][who], password)
        paths = ["/music", "/music/loans", "/works", "/instruments", "/instrument-families", "/people", "/loans", "/ensembles",
                 f"/ensembles/{state['band']}", f"/ensembles/{state['band']}/grants", f"/ensembles/{state['band']}/guest-links",
                 f"/programmes/{state['programme']}"]
        for one in works:
            paths += [f"/works/{one['work']}", f"/works/{one['work']}/recordings", f"/works/{one['work']}/loans",
                      f"/sources/{one['source']}/file", f"/sources/{one['source']}/pages/1", f"/sources/{one['source']}/proposals"]
            for part in one["parts"].values():
                paths += [f"/parts/{part}/{what}" for what in ("file", "markings", "marked")]
        for path in paths:
            look(who, API + path, token)
        for recording in out[f"{who} {API}/works/{state['works']['Kleine Hafensuite']['work']}/recordings"][1]:
            if isinstance(recording, dict):
                look(who, f"{API}/recordings/{recording['id']}/file", token)
    secret = {"notenwart-guest-link": state["guest"]}
    look("guest", f"{API}/guest", None, secret)
    for part in out[f"guest {API}/guest"][1]["parts"]:
        look("guest", f"{API}/guest/parts/{part['id']}/file", None, secret)
    return out


def compare(server, state):
    now, then = seen(server, state), state["seen"]
    wrong = [key for key in sorted(now.keys() | then.keys()) if now.get(key) != then.get(key)]
    for key in wrong[:20]:
        print(f"other than before: {key}\n  then {str(then.get(key))[:300]}\n  now  {str(now.get(key))[:300]}", file=sys.stderr)
    good = sum(status == 200 for status, _ in now.values())
    if wrong:
        fail(f"{len(wrong)} of {len(now)} answers are other than before")
    print(f"the same: {len(now)} answers to {len(state['passwords'])} people and a guest, {good} with content, the rest refused")


def busy(server, state, seconds):
    until, added = time.time() + seconds, []
    lib = server.sign_in(state["addresses"]["lib"], state["passwords"]["lib"])
    while time.time() < until:
        title = f"Etüde {len(added) + 1}"
        one = add_work(server, lib, state["instruments"], title, "Mara Lindqvist", ["Trompete 1", "Horn"])
        added.append(one | {"title": title, "since": time.time(), "gone": None})
        if len(added) % 3 == 0:
            victim = added[-3]
            victim["gone"] = time.time()
            server.get("DELETE", f"{API}/works/{victim['work']}", token=lib)
    state["busy"] = added
    print(f"{len(added)} works added, {sum(bool(one['gone']) for one in added)} of them deleted")


def whole(server, state, since):
    lib = server.sign_in(state["addresses"]["lib"], state["passwords"]["lib"])
    works = {one["id"] for one in server.get("GET", f"{API}/works", token=lib)}
    kept = [one for one in state["busy"] if one["since"] < since and (one["gone"] is None or one["gone"] > since)]
    # Deleted a moment after `since` it may be gone in the backup already.
    missing = [one["title"] for one in kept if one["gone"] is None and one["work"] not in works]
    if missing:
        fail(f"these were there before the backup and are not now: {missing}")
    uploaded = {one["source"]: one["sha256"] for one in [*state["works"].values(), *state["busy"]]}
    files = 0
    for work in works:
        about = server.get("GET", f"{API}/works/{work}", token=lib)
        for source in about["sources"]:
            content = server.ask("GET", f"{API}/sources/{source['id']}/file", token=lib)
            if content[0] != 200 or hashlib.sha256(content[1]).hexdigest() != uploaded.get(source["id"]):
                fail(f"the file of {about['title']} is not what was uploaded: {content[0]}")
            files += 1
        for part in about["parts"]:
            status, content = server.ask("GET", f"{API}/parts/{part['id']}/file", token=lib)
            if status != 200 or not content.startswith(b"%PDF"):
                fail(f"{part['label']} of {about['title']} cannot be read: {status}")
            files += 1
    of_busy = len(works & {one["work"] for one in state["busy"]})
    print(f"whole: {len(works)} works ({of_busy} added while it was busy, {len(kept)} of them before the backup), {files} files read")


def main():
    if len(sys.argv) < 4 or sys.argv[1] not in ("fill", "busy", "compare", "whole"):
        sys.exit(__doc__)
    what, server, path = sys.argv[1], Server(sys.argv[2]), Path(sys.argv[3])
    state = json.loads(path.read_text()) if what != "fill" else {}
    if what == "fill":
        fill(server, state, sys.stdin.read())
        print(f"filled: {len(state['works'])} works, {len(state['passwords'])} people, {len(state['seen'])} answers noted")
    elif what == "busy":
        busy(server, state, float(sys.argv[4]))
    elif what == "whole":
        whole(server, state, float(sys.argv[4]))
    else:
        compare(server, state)
    if what in ("fill", "busy"):
        path.touch(mode=0o600)
        path.write_text(json.dumps(state, indent=1))


if __name__ == "__main__":
    main()
