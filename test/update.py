#!/usr/bin/env python3
"""Actualiza la app de verdad: una vieja y una nueva, con un sitio de mentira en esta Mac y una clave de prueba.

Usa las apps que deja `scripts/build.sh update`. No toca la Kravn instalada ni los datos de quien la corre.
"""
import http.server
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path
from types import SimpleNamespace

from app import FRAME, ROOT, WINDOWS, App, wait

OLD, NEW = (ROOT / f"target/update/{n}/Kravn.app" for n in ("old", "new"))
if not NEW.exists() or NEW.stat().st_mtime < max(f.stat().st_mtime for f in (ROOT / "src-tauri/src").glob("*.rs")):
    sys.exit("Las apps de prueba son viejas: corré scripts/build.sh update")
READY = "return document.querySelector('.bar .update')?.innerText === 'Reiniciar para actualizar'"
NEWS = "return document.querySelector('.news')?.innerText ?? ''"


def step(what):
    print("ok", what, flush=True)


def sign(key, file, version):
    env = {**os.environ, "TAURI_SIGNING_PRIVATE_KEY_PASSWORD": ""}
    env.pop("TAURI_SIGNING_PRIVATE_KEY", None)
    subprocess.run(["cargo", "tauri", "signer", "sign", "-f", key, "--app-version", version, file], env=env, check=True, capture_output=True)
    return Path(f"{file}.sig").read_text().strip()


def new_key(path):
    subprocess.run(["cargo", "tauri", "signer", "generate", "--ci", "-p", "", "-w", path], check=True, capture_output=True)
    return Path(f"{path}.pub").read_text().strip()


def version(bundle):
    return subprocess.run(["defaults", "read", bundle / "Contents/Info", "CFBundleShortVersionString"], capture_output=True, text=True).stdout.strip()


def running(bundle, what="Contents/MacOS/kravn-local"):
    """Los procesos de esa copia, y de ninguna otra."""
    rows = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines()
    return [int(pid) for pid, command in (r.split(None, 1) for r in rows) if command.startswith(f"{bundle}/{what}")]


def run(app):
    (app.home / "w.swift").write_text(WINDOWS)
    subprocess.run(["swiftc", app.home / "w.swift", "-o", app.home / "windows"], check=True)
    site = app.home / "site"
    site.mkdir()
    asked = []

    class Site(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a):
            super().__init__(*a, directory=str(site))

        def log_message(self, *a):
            asked.append(self.path)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}"
    public = new_key(app.home / "good.key")
    new_key(app.home / "bad.key")
    package = site / "Kravn.app.tar.gz"
    subprocess.run(["tar", "czf", package, "-C", NEW.parent, "Kravn.app"], env={**os.environ, "COPYFILE_DISABLE": "1"}, check=True)

    def publish(number="9.9.9", key="good.key", signed=None):
        signature = sign(app.home / key, package, signed or number)
        latest = {"version": number, "pub_date": "2026-01-01T00:00:00Z", "platforms": {"darwin-aarch64": {"url": f"{url}/{package.name}", "signature": signature}}}
        (site / "latest.json").write_text(json.dumps(latest))

    here = app.home.resolve() / "Applications/Kravn.app"

    def put_old():
        shutil.rmtree(here, ignore_errors=True)
        subprocess.run(["cp", "-cR", OLD, here], check=True)

    def look(what, text):
        app.menu("updates")
        app.until(what, f"return (document.querySelector('.news')?.innerText ?? '').includes({json.dumps(text)})", 30)

    here.parent.mkdir()
    put_old()
    before = version(here)
    app.app = here / "Contents/MacOS/kravn-local"
    app.extra = {"KRAVN_UPDATE_ENDPOINT": f"{url}/latest.json", "KRAVN_UPDATE_PUBKEY": public}
    # Que siga trabajando mientras la app se reinicia.
    claude = app.home / "bin/claude"
    claude.write_text(claude.read_text().replace("time.sleep(4)", "time.sleep(20)"))

    # Nada de esto se tiene que poder instalar.
    publish(before)
    app.open()
    app.until("abre", "return !!document.querySelector('.choices button')")
    look("no hay nada más nuevo", "Ya tenés la última versión.")
    step("avisa que ya está al día")
    publish(key="bad.key")
    look("rechaza otra clave", "No se pudo buscar actualizaciones.")
    publish(signed="9.9.8")
    look("rechaza una firma de otra versión", "No se pudo buscar actualizaciones.")
    publish()
    with package.open("r+b") as f:
        f.seek(5000)
        f.write(b"otra cosa")
    look("rechaza un paquete cambiado", "No se pudo buscar actualizaciones.")
    (site / "latest.json").unlink()
    look("no hay de dónde leer", "No se pudo buscar actualizaciones.")
    assert not app.js(READY) and version(here) == before
    step("no instala nada que no esté bien firmado")
    app.menu("off")
    wait("se apaga", lambda: app.process.poll() is not None)
    assert version(here) == before

    # Sola, desde que abre, con una conversación en el medio.
    subprocess.run(["tar", "czf", package, "-C", NEW.parent, "Kravn.app"], env={**os.environ, "COPYFILE_DISABLE": "1"}, check=True)
    publish()
    app.open()
    app.until("abre un proyecto", "const b = document.querySelector('.choices button'); b?.click(); return !!b")
    app.until("la baja sin que se lo pidan", READY, 60)
    app.photo("update-1-lista")
    step("la baja sola y ofrece reiniciar")
    app.write("hacelo lento")
    app.shows("Empiezo.")
    work = running(here, "Contents/Resources/bin/kravn-core work")
    assert work, "la conversación tiene su proceso"
    old = app.process.pid
    app.js("document.querySelector('.bar .update').click()")
    wait("la vieja se cierra", lambda: app.process.poll() is not None, 40)
    wait("se abre la nueva", lambda: any(p != old for p in running(here)), 20)
    assert version(here) == "9.9.9"
    app.until("avisa que se actualizó", "return document.body.innerText.includes('Kravn se actualizó a la versión 9.9.9.')", 20)
    app.process = SimpleNamespace(pid=next(p for p in running(here) if p != old), poll=lambda: 0)
    app.photo("update-2-hecho")
    step("se reinicia en la versión nueva y lo avisa")
    assert set(work) <= set(running(here, "Contents/Resources/bin/kravn-core work")), "el trabajo no se corta"
    assert not app.js(FRAME + "return !!c && c.body.innerText.includes('hecho')"), "todavía estaba trabajando"
    app.shows("quedó hecho", 40)
    step("la conversación siguió mientras tanto")
    look("la nueva está al día", "Ya tenés la última versión.")
    app.menu("off")
    wait("la nueva se apaga", lambda: not running(here), 15)

    # Al apagar.
    put_old()
    app.open("--hidden")
    wait("la baja sin ventana", lambda: f"GET /{package.name}" in " ".join(asked) or len([a for a in asked if a.endswith(package.name)]) > 3, 40)
    app.menu("show")
    app.until("queda lista", READY, 30)
    app.menu("off")
    wait("se apaga", lambda: app.process.poll() is not None, 30)
    assert version(here) == "9.9.9" and not running(here)
    step("al apagar la instala, sin volver a abrir")

    # Donde la administra otro.
    put_old()
    app.extra["KRAVN_AUTO_UPDATE"] = "off"
    asked.clear()
    app.open()
    app.until("solo avisa", "return document.querySelector('.bar .update')?.innerText === 'Hay una versión nueva'", 40)
    assert not [a for a in asked if a.endswith(package.name)], "no la baja"
    app.js("document.querySelector('.bar .update').click()")
    app.until("se puede pedir", "const b = document.querySelector('.news button'); return b?.innerText === 'Bajar la actualización' && (b.click(), true)")
    app.until("queda lista", READY, 40)
    app.photo("update-3-ajustes")
    step("si se le dice que no, espera a que se la pidan")
    server.shutdown()


if __name__ == "__main__":
    app, good = App(), False
    try:
        run(app)
        good = True
    finally:
        for p in running(app.home.resolve() / "Applications/Kravn.app"):
            os.kill(p, 15)
        app.end(keep=not good)
    print("todo bien")
