#!/usr/bin/env python3
"""La lista de la izquierda: fijar, cambiar el nombre, archivar, borrar, buscar, volver atrás y los proyectos de Chat.

Usa lo mismo que app.py y se puede correr a la vez.
"""
import json
import subprocess
import time

from app import FRAME, WINDOWS, main, wait

SIDE = "document.querySelector('.side')"


def run(app):
    (app.home / "w.swift").write_text(WINDOWS)
    subprocess.run(["swiftc", app.home / "w.swift", "-o", app.home / "windows"], check=True)
    step = lambda name: print("ok", name, flush=True)
    prefs = lambda: json.loads((app.data / "app.json").read_text())

    def names(where):
        return f"[...document.querySelectorAll('{where} .chat .name')].map(n => n.textContent)"

    def menu(title, item):
        """Abre el menú de una conversación y elige algo."""
        app.until(f"está «{title}»", f"const r = [...document.querySelectorAll('.side .row')].find(r => r.textContent.includes({json.dumps(title)})); r?.querySelector('.dots').click(); return !!r")
        app.click(item, "document.querySelector('.menu')")

    def type_in(where, text, end="change"):
        app.until(f"está {where}", f"const i = document.querySelector('{where}'); if (!i) return false; i.value = {json.dumps(text)}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); {'' if end is None else f'i.dispatchEvent(new Event({json.dumps(end)}, {{ bubbles: true }}));'} return true")

    def key(where, name):
        app.js(f"document.querySelector('{where}').dispatchEvent(new KeyboardEvent('keydown', {{ key: '{name}', bubbles: true }}))")

    def talk(text):
        app.click("Nueva conversación", SIDE)
        app.until("está vacía", FRAME + "return !!c && !!c.body && !c.body.innerText.includes('Listo')")
        app.write(text)
        app.shows("Listo, quedó hecho")

    app.open()
    app.until("arranca en los proyectos", "return document.querySelectorAll('.choices button').length === 2")
    app.click("Chat", "document.querySelector('.tabs')")
    talk("receta de ñoquis")
    talk("ideas para el cumpleaños")
    app.until("las dos están en la lista", f"return {names('.talks')}.length === 2")

    app.menu("back")
    app.shows("receta de ñoquis")
    app.menu("forward")
    app.shows("ideas para el cumpleaños")
    app.until("no hay más adelante", "return document.querySelector('.top button[title=Adelante]').disabled && !document.querySelector('.top button[title=\"Atrás\"]').disabled")
    app.menu("side")
    app.until("la lista se oculta y quedan los botones", "return !!document.querySelector('.app.closed') && !!document.querySelector('.bar .steps')")
    app.photo("s1-sin-lista")
    app.menu("side")
    app.until("la lista vuelve", "return !document.querySelector('.app.closed')")
    step("atrás, adelante y ocultar la lista")

    menu("ñoquis", "Fijar")
    app.until("pasa a las fijadas", f"return {names('nav > .project')}.join() === 'receta de ñoquis' && {names('.talks')}.length === 1")
    wait("queda guardado", lambda: len(prefs()["pins"]) == 1)
    menu("ñoquis", "Cambiar nombre")
    type_in("#naming", "Ñoquis del 29", None)
    key("#naming", "Enter")
    app.until("cambia en la lista y arriba", f"return {names('nav > .project')}.join() === 'Ñoquis del 29'")
    menu("cumpleaños", "Cambiar nombre")
    type_in("#naming", "otra cosa", None)
    app.js("dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))")
    app.until("Escape lo deja igual", f"return {names('.talks')}.join() === 'ideas para el cumpleaños'")
    app.until("se abre el menú", "const r = document.querySelector('.talks .row'); r.querySelector('.dots').style.display = 'grid'; r.querySelector('.dots').click(); return !!document.querySelector('.menu')")
    app.until("sale junto al botón", "const [m, b] = ['.menu', '.talks .row'].map(s => document.querySelector(s).getBoundingClientRect()); return Math.abs(m.top - b.bottom) < 12 && m.left > 150")
    app.photo("s2-menu")
    app.js("document.querySelector('.away').click()")
    step("fijar y cambiar el nombre")

    app.menu("search")
    app.until("muestra las últimas", "return document.querySelectorAll('.found button').length === 2")
    type_in("#search", "NOQUIS", None)
    app.until("encuentra sin acentos", "const f = [...document.querySelectorAll('.found button')]; return f.length === 1 && f[0].innerText.includes('Ñoquis del 29')")
    type_in("#search", "quedó hecho", None)
    app.until("encuentra lo que se dijo", "return document.querySelectorAll('.found .said').length === 2")
    app.photo("s3-buscar")
    type_in("#search", "ñoquis", None)
    app.until("queda una", "return document.querySelectorAll('.found button').length === 1")
    key("#search", "Enter")
    app.shows("receta de ñoquis")
    app.until("se cierra", "return !document.querySelector('.search')")
    step("buscar por título y por lo que se dijo")

    app.click("Proyectos", "document.querySelector('.items')")
    app.click("Nuevo proyecto", "document.querySelector('.page')")
    type_in("#topic-name", "Cocina")
    type_in("#topic-instructions", "Todo sin sal.")
    app.click("Crear proyecto", "document.querySelector('.page')")
    app.until("aparece en la lista", "return document.querySelector('.talks .fold').textContent.includes('Cocina') && !!document.querySelector('.papers')")
    topic = app.data / "topics" / prefs()["topics"][0]["id"]
    (topic / ".kravn/files").mkdir()
    (topic / ".kravn/files/alacena.txt").write_text("arroz")
    type_in("#topic-instructions", "Todo sin sal ni azúcar.")
    app.until("se guarda y muestra el archivo", "return document.querySelector('.papers').textContent.includes('alacena.txt') && document.querySelector('.topic').textContent.includes('Guardado')")
    app.photo("s4-proyecto")
    rule = (topic / ".kravn/rules/project.md").read_text()
    assert "sin sal ni azúcar" in rule and "alacena.txt" in rule and "Bash" in (topic / ".claude/settings.json").read_text(), rule
    app.click("Nueva conversación", "document.querySelector('.page')")
    app.write("qué cocino hoy?")
    app.shows("Listo, quedó hecho")
    app.until("queda en el proyecto", "return document.querySelector('.where').innerText === 'Cocina' && document.querySelector('.talks .project').textContent.includes('qué cocino')")
    step("un proyecto de Chat, con instrucciones y archivos")

    menu("cumpleaños", "Mover a un proyecto")
    app.click("Cocina", "document.querySelector('.menu')")
    app.until("se mueve", "return document.querySelector('.talks .project').textContent.includes('cumpleaños')")
    app.click("ideas para el cumpleaños", "document.querySelector('.talks')")
    app.shows("Listo, quedó hecho")
    app.write("seguimos?")
    app.until("y sigue desde ahí", FRAME + "return (c.body.innerText.match(/Listo, quedó/g) || []).length === 2")
    app.photo("s5-lista")
    step("mover una conversación")

    menu("qué cocino", "Archivar")
    app.until("sale de la lista", "return !document.querySelector('nav').textContent.includes('qué cocino')")
    app.menu("search")
    type_in("#search", "qué cocino", None)
    app.until("se la encuentra igual", "return document.querySelector('.found button')?.innerText.includes('Archivada')")
    app.js("dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))")
    saved = lambda: len(list((app.data / "chats").rglob("*.jsonl")))
    before = saved()
    menu("Ñoquis del 29", "Borrar")
    assert saved() == before, "con un toque solo pregunta"
    app.click("¿Borrar?", "document.querySelector('.menu')")
    wait("se borra", lambda: saved() == before - 1 and prefs()["pins"] == [])
    app.until("no queda en la lista", "return !document.querySelector('nav').textContent.includes('Ñoquis')")
    step("archivar y borrar")

    app.click("Instrucciones y archivos", "document.querySelector('.talks .project')")
    app.click("Quitar", "document.querySelector('.papers')")
    wait("se quita el archivo", lambda: "alacena" not in (topic / ".kravn/rules/project.md").read_text())
    app.click("Borrar proyecto", "document.querySelector('.page')")
    app.click("¿Borrarlo?", "document.querySelector('.page')")
    wait("se borra la carpeta", lambda: not topic.exists())
    app.until("sus conversaciones quedan sueltas", f"return {names('.talks')}.join() === 'ideas para el cumpleaños'")
    assert saved() == before - 1, "no se perdió ninguna"
    step("borrar un proyecto no borra sus conversaciones")

    app.click("Code", "document.querySelector('.tabs')")
    app.until("muestra las carpetas", "return document.querySelector('.page h1')?.innerText.includes('En qué proyecto')")
    app.photo("s6-code")
    app.js("const s = document.querySelectorAll('.choices button')[0]; s.click()")
    app.write("arreglá el título")
    app.shows("Listo, quedó hecho")
    app.until("no se ofrece mover código", "document.querySelector('.codes .dots').click(); const m = document.querySelector('.menu'); return !!m && !m.innerText.includes('Mover')")
    app.js("document.querySelector('.away').click()")
    app.menu("back")
    app.until("atrás vuelve a los proyectos", "return !!document.querySelector('.page h1')")
    time.sleep(0.3)
    step("Code tiene la misma lista")


if __name__ == "__main__":
    main(run)
