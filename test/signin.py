#!/usr/bin/env python3
"""Renovar la sesión desde el cartel: se abre, se repite si el pedido se pierde y avisa si no aparece ninguna página."""
import time

from app import FRAME, App

CARD = FRAME + "return (q('.signin')?.innerText ?? '')"


def run(app):
    logins = app.home / "logins"
    times = lambda: len(logins.read_text().split()) if logins.exists() else 0
    renew = lambda: app.js(FRAME + "q('.expiring .link').click()")

    def cancel():
        app.js(FRAME + "[...c.querySelectorAll('.signin button')].find(b => ['Cancelar', 'Cerrar'].includes(b.innerText)).click()")
        app.until("el cartel se va", FRAME + "return !q('.signin') && !!q('.expiring .link')")

    (app.home / "vence").touch()
    app.open()
    app.until("la bienvenida muestra los proyectos", "return document.querySelectorAll('.choices button').length === 2")
    app.click("tienda", "document.querySelector('.choices')")
    app.until("ofrece renovar", FRAME + "return !!c && !!q('.expiring .link')", 30)
    renew()
    app.until("da la página", CARD + ".includes('Abrir la página de nuevo')")
    assert times() == 1
    cancel()
    print("ok renovar abre la página", flush=True)

    app.js(FRAME + "const w = f.contentWindow, post = w.kravnPost; w.kravnPost = (m) => { if (m.includes('\"sign_in\"')) w.kravnPost = post; else post(m) }")
    renew()
    assert "Abriendo el navegador" in app.js(CARD), "no dice que ya se abrió"
    time.sleep(1)
    assert times() == 1, "el pedido se perdió"
    app.until("lo pide de nuevo", CARD + ".includes('Abrir la página de nuevo')", 8)
    assert times() == 2
    cancel()
    print("ok si el pedido se pierde, lo repite solo", flush=True)

    (app.home / "mudo").touch()
    renew()
    app.until("avisa", CARD + ".includes('No se pudo abrir la página para iniciar sesión')", 20)
    assert "Probar de nuevo" in app.js(CARD) and times() == 3
    print("ok si no aparece ninguna página, avisa y deja probar de nuevo", flush=True)


if __name__ == "__main__":
    app, good = App(), False
    try:
        run(app)
        good = True
    finally:
        app.end(keep=not good)
    print("todo bien")
