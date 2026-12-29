#!/usr/bin/env python3
"""Maneja la app de desarrollo (scripts/build.sh test) con una carpeta de usuario vacía y un Claude simulado.

No toca los datos, el arranque ni los navegadores de quien la corre. Con una carpeta como argumento deja ahí las fotos.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "target/debug/bundle/macos/Kravn.app/Contents/MacOS/kravn-local"
# Probar una copia vieja da por bueno lo que no se probó.
SOURCES = [ROOT.parent / "kravn-core/dist/web/panel/kravn_panel_bg.wasm", *(ROOT / "src-tauri/src").glob("*.rs")]
if not APP.exists() or APP.stat().st_mtime < max(f.stat().st_mtime for f in SOURCES):
    sys.exit("La app de desarrollo es vieja: corré scripts/build.sh test")
PHOTOS = Path(sys.argv[1]) if len(sys.argv) > 1 else None

# Lo que se busca adentro del chat que está adelante.
FRAME = "const f = document.querySelector('iframe:not(.hidden)'); const c = f && f.contentDocument; const q = (s) => c.querySelector(s);"
WINDOWS = """
import CoreGraphics
for w in CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]] {
  if (w[kCGWindowOwnerPID as String] as! Int) == Int(CommandLine.arguments[1])!, (w[kCGWindowLayer as String] as! Int) == 0 { print(w[kCGWindowNumber as String]!) }
}
"""


class App:
    def __init__(self):
        # La ruta de un socket tiene que ser corta.
        self.home = Path(tempfile.mkdtemp(prefix="kravn-", dir="/tmp"))
        (self.home / "bin").mkdir()
        shutil.copy(ROOT / "test/claude.py", self.home / "bin/claude")
        self.path = f"{self.home}/bin:/usr/bin:/bin:/usr/sbin"
        (self.home / ".zprofile").write_text(f"export PATH={self.path}\n")
        self.data = self.home / "Library/Application Support/Kravn Code"
        self.data.mkdir(parents=True)
        self.projects = [str(self.home / n) for n in ("tienda", "sitio")]
        for p in self.projects:
            Path(p).mkdir()
        self.save(language="es", login=False, notifications=False, suggestions=False, projects=self.projects)
        self.process = None
        self.extra = {}
        self.app = APP

    def save(self, **prefs):
        (self.data / "app.json").write_text(json.dumps(prefs))

    def open(self, *args):
        env = {"HOME": str(self.home), "CFFIXED_USER_HOME": str(self.home), "PATH": self.path, "SHELL": "/bin/zsh", "USER": "prueba", "LANG": "es_AR.UTF-8", "TMPDIR": os.environ.get("TMPDIR", "/tmp"), "KRAVN_PROBE": str(self.home), **self.extra}
        self.log = open(self.home / "app.log", "a")
        self.process = subprocess.Popen([self.app, *args], env=env, stdout=self.log, stderr=self.log)

    def js(self, code, timeout=5):
        out = self.home / "out.json"
        out.unlink(missing_ok=True)
        (self.home / "in.part").write_text(code)
        (self.home / "in.part").rename(self.home / "in.js")
        end = time.time() + timeout
        while time.time() < end:
            if out.exists():
                r = json.loads(out.read_text())
                if "error" in r:
                    raise RuntimeError(r["error"])
                return r["ok"]
            time.sleep(0.02)
        raise TimeoutError(code)

    def until(self, what, code, timeout=15):
        """Espera a que `code` dé algo verdadero."""
        end, last = time.time() + timeout, None
        while time.time() < end:
            try:
                last = self.js(code, 2)
                if last:
                    return last
            except (RuntimeError, TimeoutError) as e:
                last = e
            time.sleep(0.1)
        raise AssertionError(f"no pasó: {what} (último: {last})")

    def menu(self, item):
        (self.home / "menu.part").write_text(item)
        (self.home / "menu.part").rename(self.home / "menu")

    def write(self, text):
        # GPT viene con Kravn y contesta antes: sin cuenta no se tiene que elegir solo.
        self.until("se elige Claude, que es el que tiene cuenta", FRAME + "return !!c && c.querySelector('.composer')?.innerText.includes('Opus')")
        self.until("el chat está listo para escribir", FRAME + "return !!q('.composer textarea')")
        self.js(FRAME + f"const t = q('textarea'); t.value = {json.dumps(text)}; t.dispatchEvent(new f.contentWindow.Event('input', {{ bubbles: true }}))")
        self.until("el botón de enviar se habilita", FRAME + "return !q('.send').disabled")
        self.js(FRAME + "q('.send').click()")

    def shows(self, text, timeout=15):
        self.until(f"el chat muestra «{text}»", FRAME + f"return c.body.innerText.includes({json.dumps(text)})", timeout)

    def click(self, text, where="document"):
        """Aprieta el botón que dice `text`."""
        code = FRAME + f"const b = [...{where}.querySelectorAll('button')].find(b => b.innerText.includes({json.dumps(text)}) || b.title === {json.dumps(text)}); b?.click(); return !!b"
        self.until(f"hay un botón «{text}»", code)

    def rows(self):
        return self.js("return [...document.querySelectorAll('.chat')].map(b => [b.querySelector('.name').innerText, b.querySelector('.mark').title])")

    def window(self):
        out = subprocess.run([self.home / "windows", str(self.process.pid)], capture_output=True, text=True).stdout.split()
        return out[0] if out else None

    def photo(self, name):
        if PHOTOS:
            time.sleep(0.4)
            # Sin el permiso de grabar la pantalla macOS no deja sacarla: se avisa y la prueba sigue.
            if subprocess.run(["screencapture", "-x", "-o", "-l", self.window() or "0", PHOTOS / f"{name}.png"], capture_output=True).returncode:
                print(f"   sin foto: {name}", flush=True)

    def agents(self):
        out = subprocess.run(["/usr/sbin/lsof", "-t", self.data / "agent.lock"], capture_output=True, text=True).stdout
        return [int(p) for p in out.split()]

    def end(self, keep=False):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            self.process.wait(5)
        for p in self.agents():
            os.kill(p, 15)
        # Los procesos de trabajo todavía escriben en la carpeta.
        time.sleep(1)
        if keep:
            print("quedó en", self.home)
        else:
            shutil.rmtree(self.home, ignore_errors=True)


def wait(what, is_done, timeout=10):
    end = time.time() + timeout
    while time.time() < end:
        if is_done():
            return
        time.sleep(0.1)
    raise AssertionError(f"no pasó: {what}")


def run(app):
    (app.home / "w.swift").write_text(WINDOWS)
    subprocess.run(["swiftc", app.home / "w.swift", "-o", app.home / "windows"], check=True)
    step = lambda name: print("ok", name, flush=True)

    app.open()
    app.until("la bienvenida muestra los proyectos", "return document.querySelectorAll('.choices button').length === 2")
    wait("el agente se prende", lambda: len(app.agents()) == 1)
    app.photo("1-inicio")
    step("abre con los proyectos y prende el agente")

    app.click("tienda", "document.querySelector('.choices')")
    app.write("hola, mirá la carpeta")
    app.shows("Listo, quedó hecho")
    app.until("la conversación aparece en la lista", "return document.querySelectorAll('.chat').length === 1")
    app.photo("2-chat")
    step("se puede conversar")

    # Apagada hasta que se active, y vale desde el pedido siguiente.
    app.write("¿tenés la computadora?")
    app.shows("Sin computadora")
    app.click("Agregar contexto", "c")
    app.click("Usar la computadora", "c")
    app.photo("2-computadora")
    app.js(FRAME + "q('.backdrop').click()")
    app.write("¿y ahora la computadora?")
    app.shows("Con computadora")
    app.photo("2-computadora-activada")
    app.click("Puede usar la computadora. Tocá para quitarlo", "c")
    app.write("¿y sin la computadora?")
    app.until("se vuelve a apagar", FRAME + "return c.body.innerText.split('Sin computadora').length === 3")
    assert (app.data / "computer/s").exists(), "la app no atiende a las conversaciones"
    step("la computadora se activa y se apaga en cada conversación")

    app.click("Nueva conversación", "document.querySelector('.side')")
    app.until("se abre otra vacía", FRAME + "return document.querySelectorAll('iframe').length === 2 && !c.body.innerText.includes('Listo')")
    app.write("hacelo lento")
    app.shows("Empiezo")
    app.until("dice cuánto lleva", FRAME + "return /Trabajando… \\d+ s/.test(c.body.innerText)")
    app.click("hola, mirá", "document.querySelector('nav')")
    app.shows("Listo, quedó hecho")
    app.until("se ve que la otra trabaja", "return !!document.querySelector('.mark.working')")
    app.photo("3-dos")
    app.until("avisa que terminó la que no se mira", "return !!document.querySelector('.mark.new')")
    app.click("hacelo lento", "document.querySelector('nav')")
    app.shows("Listo, quedó hecho")
    app.until("al mirarla se va la marca", "return !document.querySelector('.mark.new')")
    step("dos a la vez, y avisa cuál terminó")

    app.click("Agentes y otras sesiones", "c")
    app.until("se ve la otra sesión, libre", FRAME + "const m = q('.menu.agents'); return !!m && [...m.querySelectorAll('button')].some((b) => b.innerText.includes('hola, mirá') && b.innerText.includes('libre'))")
    app.photo("3-agentes")
    app.js(FRAME + "[...c.querySelectorAll('.menu.agents button')].find((b) => b.innerText.includes('hola, mirá')).click()")
    app.until("va a esa conversación", FRAME + "return !!q('.log') && q('.log').innerText.includes('hola, mirá la carpeta')")
    app.click("hacelo lento", "document.querySelector('nav')")
    app.shows("Empiezo")
    step("el botón de agentes muestra las otras sesiones y lleva a ellas")

    app.write("necesito permiso")
    app.until("pide permiso", FRAME + "return !!q('.ask')")
    app.until("la lista lo muestra", "return !!document.querySelector('.mark.waiting')")
    app.photo("4-permiso")
    app.click("Ver los cambios", "c")
    app.until("se ven al costado", "const d = document.querySelector('.diff'); return !!d && d.querySelectorAll('.line.plus').length === 2 && d.innerText.includes('saludo.txt')")
    app.photo("4-cambios")
    app.menu("close")
    wait("la ventana se cierra", lambda: not app.window())
    assert app.process.poll() is None and len(app.agents()) == 1, "Kravn sigue prendido"
    app.menu("show")
    app.until("al volver a abrir, el permiso sigue esperando", FRAME + "return !!c && !!q('.ask')")
    app.click("Permitir", "c")
    app.shows("Archivo creado")
    step("cerrar la ventana no corta nada")

    os.kill(app.agents()[0], 9)
    wait("el agente vuelve solo", lambda: len(app.agents()) == 1, 15)
    app.write("seguís ahí?")
    app.until("contesta después de la caída", FRAME + "return (c.body.innerText.match(/Listo, quedó/g) || []).length === 2")

    # Un workflow: un permiso, el avance a la vista y el resultado.
    app.write("hacé un workflow")
    app.until("el permiso dice qué va a hacer", FRAME + "const t = q('.ask')?.innerText ?? ''; return t.includes('Correr el workflow «revisar»') && t.includes('Fases: Buscar → Confirmar') && t.includes('hasta 50')")
    app.photo("5-workflow-permiso")
    app.click("Permitir", "c")
    app.until("se ve quién trabaja", FRAME + "const t = q('.flow')?.innerText ?? ''; return t.includes('0 de 2') && t.includes('uno') && t.includes('dos')")
    app.photo("5-workflow")
    app.until("termina y Claude recibe el resultado", FRAME + "const t = q('.flow')?.innerText ?? ''; return t.includes('3 de 3') && !t.includes('Detener') && /Resultado:\\s+Listo/.test(c.body.innerText)", 40)
    app.photo("5-workflow-listo")
    app.write("otro workflow")
    app.click("Permitir", "c")
    app.until("se puede detener", FRAME + "const b = [...c.querySelectorAll('.flow button')].at(-1); b?.click(); return !!b")
    app.shows("Lo detuvo el usuario")
    step("si el agente se cae, vuelve y la conversación sigue")

    app.click("Chat", "document.querySelector('.tabs')")
    app.until("abre un chat vacío, sin proyecto", FRAME + "return !!c && !c.body.innerText.includes('Listo') && !document.querySelector('.where').innerText")
    app.write("hacelo lento: qué es un cuervo?")
    app.shows("Empiezo")
    app.js(FRAME + "q('.composer button[title=\"Agregar contexto\"]').click()")
    app.until("no habla de reglas ni de código", FRAME + "return !c.body.innerText.includes('Contexto') && !c.body.innerText.includes('Kravn Code')")
    app.until("no ofrece lo que es de archivos", FRAME + "const t = q('.menu')?.innerText ?? ''; return t.includes('Adjuntar') && !t.includes('Mencionar') && !t.includes('copia')")
    app.js(FRAME + "q('.backdrop').click()")
    app.photo("8-general")
    app.click("Code", "document.querySelector('.tabs')")
    app.shows("Archivo creado")
    app.until("la otra pestaña avisa que terminó", "return !!document.querySelector('.tabs .mark.new')")
    assert not app.js("return document.querySelector('.codes').textContent.includes('cuervo')"), "no se mezcla con los proyectos"
    app.photo("9-aviso")
    app.menu("talk")
    app.shows("Listo, quedó hecho")
    app.until("vuelve a la misma", "return document.querySelector('.talks .chat.on')?.innerText.includes('cuervo') && !document.querySelector('.tabs .mark.new')")
    app.menu("work")
    app.shows("Archivo creado")
    step("los chats sin proyecto van aparte")

    # Un PNG de 1×1, pegado en el chat.
    app.js(FRAME + """const w = f.contentWindow, d = new w.DataTransfer();
        d.items.add(new w.File([Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='), (c) => c.charCodeAt(0))], 'foto.png', { type: 'image/png' }));
        q('.composer textarea').dispatchEvent(new w.ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }))""")
    app.until("se ve la imagen pegada", FRAME + "return q('.thumb img')?.naturalWidth === 1")
    app.js(FRAME + "q('.thumb .open').click()")
    app.until("se amplía", FRAME + "return q('dialog.zoom').open && q('dialog.zoom img')?.naturalWidth === 1")
    app.js(FRAME + "q('dialog.zoom').click()")
    app.until("se cierra", FRAME + "return !q('dialog.zoom').open")
    app.js(FRAME + "q('.thumb .remove').click()")
    app.until("se quita", FRAME + "return !q('.thumb')")
    step("las imágenes pegadas se ven y se amplían")

    double = "const b = document.querySelector('.bar'); for (const t of ['mousedown', 'mouseup']) b.dispatchEvent(new MouseEvent(t, { bubbles: true, composed: true, detail: 2, clientX: 600, clientY: 8 }))"
    width = app.js("return innerWidth")
    app.js(double)
    app.until("doble clic en la barra maximiza", f"return innerWidth > {width}")
    app.js(double)
    app.until("y otra vez la deja como estaba", f"return innerWidth === {width}")
    step("doble clic en la barra")

    app.menu("settings")
    app.until("se abren los ajustes", "return !!document.querySelector('.settings')")
    app.photo("5-ajustes")
    app.js("const s = document.querySelectorAll('.settings select')[1]; s.value = 'light'; s.dispatchEvent(new Event('change', { bubbles: true }))")
    app.until("se guarda", "return document.documentElement.style.colorScheme === 'light'")
    app.js("dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))")
    app.until("se cierran con Escape", "return !document.querySelector('.settings')")
    app.photo("6-claro")
    wait("los ajustes quedan guardados", lambda: json.loads((app.data / "app.json").read_text())["theme"] == "light")
    step("los ajustes valen al instante")

    app.menu("off")
    wait("la app se apaga", lambda: app.process.poll() is not None)
    wait("y el agente también", lambda: not app.agents())
    step("apagar apaga todo")

    app.open("--hidden")
    wait("arranca el agente sin ventana", lambda: len(app.agents()) == 1)
    assert not app.window(), "no muestra la ventana"
    app.menu("show")
    app.until("vuelve la última conversación", FRAME + "return !!c && c.body.innerText.includes('Archivo creado')")
    step("arranca oculta y recuerda lo último")


def main(run):
    app = App()
    good = False
    try:
        run(app)
        good = True
    finally:
        app.end(keep=not good)
    print("todo bien")


if __name__ == "__main__":
    main(run)
