#!/usr/bin/env python3
"""Visual Studio Code y la app a la vez, con la misma conversación. Usa la app de app.py y la extensión ya armada.

Abre una ventana aparte del editor, con sus propios datos y extensiones: no toca las que ya están abiertas.
"""
import json
import os
import subprocess
import time
from pathlib import Path

from app import FRAME, PHOTOS, ROOT, WINDOWS, App

EDITOR = Path("/Applications/Visual Studio Code.app/Contents")
VSIX = ROOT.parent / "kravn-code/dist/kravn-code-darwin-arm64.vsix"
PORT = 9377
# El chat está en un marco adentro de otro.
CHAT = "var c = document.querySelector('iframe')?.contentDocument ?? document;"
# Ejecuta algo en la ventana del editor (`page`) o en el chat (`chat`).
RUN = """
const [, , kind, code] = process.argv
const all = await (await fetch('http://127.0.0.1:%d/json')).json()
const one = all.find((t) => (kind === 'page' ? t.type === 'page' : t.type === 'iframe' && /kravn/i.test(t.url)))
if (!one) process.exit(1)
const ws = new WebSocket(one.webSocketDebuggerUrl)
await new Promise((r) => (ws.onopen = r))
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id === 1) { console.log(JSON.stringify(d.result?.result?.value ?? null)); process.exit() } }
ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: code, returnByValue: true } }))
""" % PORT


class Editor:
    def __init__(self, app):
        self.home = app.home
        settings = {"security.workspace.trust.enabled": False, "workbench.startupEditor": "none", "kravn-code.language": "es", "telemetry.telemetryLevel": "off", "update.mode": "none"}
        (self.home / "code/User").mkdir(parents=True)
        (self.home / "code/User/settings.json").write_text(json.dumps(settings))
        (self.home / "run.mjs").write_text(RUN)
        own = ["--user-data-dir", self.home / "code", "--extensions-dir", self.home / "extensions"]
        env = {"HOME": str(self.home), "PATH": app.path, "SHELL": "/bin/zsh", "USER": "prueba", "TMPDIR": os.environ.get("TMPDIR", "/tmp")}
        subprocess.run([EDITOR / "Resources/app/bin/code", *own, "--install-extension", VSIX, "--force"], env=env, check=True, capture_output=True, timeout=60)
        self.log = open(self.home / "code.log", "w")
        # Sin llavero propio, macOS le pediría la clave a quien corre la prueba y el editor quedaría esperando.
        self.process = subprocess.Popen([EDITOR / "MacOS/Code", *own, f"--remote-debugging-port={PORT}", "--use-mock-keychain", "--new-window", app.projects[0]], env=env, stdout=self.log, stderr=self.log)

    def js(self, code, kind="chat"):
        try:
            out = subprocess.run(["node", self.home / "run.mjs", kind, CHAT + code], capture_output=True, text=True, timeout=15).stdout
        except subprocess.TimeoutExpired:
            # El editor a veces se queda sin contestar al abrir: `until` insiste hasta su propio límite.
            return None
        return json.loads(out) if out.strip() else None

    def until(self, what, code, kind="chat", timeout=40):
        end = time.time() + timeout
        while time.time() < end:
            if self.js(code, kind):
                return
            time.sleep(0.3)
        raise AssertionError(f"no pasó: {what}. Dice: {self.js('c.body.innerText.slice(-500)')}")

    def photo(self, name, windows):
        if PHOTOS:
            number = subprocess.run([windows, str(self.process.pid)], capture_output=True, text=True).stdout.split()[0]
            subprocess.run(["screencapture", "-x", "-o", "-l", number, PHOTOS / f"{name}.png"], check=True)

    def end(self):
        self.process.terminate()
        try:
            self.process.wait(15)
        except subprocess.TimeoutExpired:
            # Colgado, dejaría el puerto ocupado para la próxima vez.
            self.process.kill()
            self.process.wait(5)


def run(app, editor):
    (app.home / "w.swift").write_text(WINDOWS)
    subprocess.run(["swiftc", app.home / "w.swift", "-o", app.home / "windows"], check=True)
    editor.until("se abre el editor", "!!document.querySelector('.action-label[aria-label=\"Kravn Code\"]')", "page")
    editor.js("for (const e of ['mousedown', 'mouseup', 'click']) document.querySelector('.action-label[aria-label=\"Kravn Code\"]').dispatchEvent(new MouseEvent(e, { bubbles: true }))", "page")
    editor.until("se ve el chat con Claude elegido", "!!c.querySelector('.composer textarea') && c.querySelector('.composer').innerText.includes('Opus')")
    editor.js("var t = c.querySelector('textarea'); t.value = 'hacelo lento'; t.dispatchEvent(new Event('input', { bubbles: true })); setTimeout(() => c.querySelector('.send').click(), 200)")
    editor.until("contesta en el editor", "c.body.innerText.includes('Empiezo')")
    print("ok el editor funciona solo", flush=True)

    app.open()
    app.click("hacelo lento", "document.querySelector('nav')")
    app.shows("Listo, quedó hecho")
    print("ok la app muestra lo que se hizo en el editor", flush=True)
    app.write("ahora desde la app")
    editor.until("el editor muestra lo de la app", "c.body.innerText.includes('ahora desde la app') && c.body.innerText.match(/Listo, quedó/g).length === 2")
    assert len(app.agents()) == 1, "un solo agente para los dos"
    print("ok el editor muestra lo que se escribió en la app", flush=True)

    app.write("necesito permiso")
    app.until("la app pide permiso", FRAME + "return !!q('.ask')")
    editor.until("el editor también", "!!c.querySelector('.ask')")
    editor.photo("7-editor", app.home / "windows")
    editor.js("[...c.querySelectorAll('.ask button')].find((b) => b.innerText.includes('Permitir')).click()")
    app.shows("Archivo creado")
    app.until("el pedido se va de la app", FRAME + "return !q('.ask')")
    print("ok se contesta en uno y sigue en los dos", flush=True)

    app.click("Nueva conversación", "document.querySelector('.side')")
    app.until("se abre otra vacía", FRAME + "return !!c && !!q('textarea') && !c.body.innerText.includes('Listo')")
    app.write("la segunda")
    app.shows("Listo, quedó hecho")
    editor.js("c.querySelector('.composer button[title=\"Agentes y otras sesiones\"]').click()")
    editor.until("el editor lista la otra sesión", "[...c.querySelectorAll('.menu.agents button')].some((b) => b.innerText.includes('la segunda') && b.innerText.includes('libre'))")
    editor.photo("8-agentes", app.home / "windows")
    editor.js("[...c.querySelectorAll('.menu.agents button')].find((b) => b.innerText.includes('la segunda')).click()")
    editor.until("la abre en otra pestaña", "[...document.querySelectorAll('.tab')].some((t) => t.innerText.includes('la segunda'))", "page")
    print("ok el botón de agentes abre la otra sesión en el editor", flush=True)


app = App()
editor = None
good = False
try:
    editor = Editor(app)
    run(app, editor)
    good = True
finally:
    if editor:
        editor.end()
    app.end(keep=not good)
print("todo bien")
