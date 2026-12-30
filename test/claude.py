#!/usr/bin/python3 -I
"""Un Claude simulado, para probar la app sin cuentas. Responde según lo que se le escribe."""
import json
import os
import subprocess
import sys
import time

if "--version" in sys.argv:
    print("9.9.9 (Claude Code)")
    sys.exit()
if sys.argv[1:3] == ["auth", "login"]:
    # Un inicio de sesión que espera al navegador: queda anotado que se pidió.
    with open(os.path.expanduser("~/logins"), "a") as f:
        f.write("uno\n")
    if not os.path.exists(os.path.expanduser("~/mudo")):
        print("If the browser didn't open, visit: https://claude.ai/oauth/prueba", flush=True)
    time.sleep(60)
    sys.exit(1)
if "--input-format" not in sys.argv:
    soon = {"loginExpiresAt": time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(time.time() + 86400))} if os.path.exists(os.path.expanduser("~/vence")) else {}
    print(json.dumps({"loggedIn": True, "email": "prueba@example.com", "subscriptionType": "max", **soon}))
    sys.exit()


def out(o):
    print(json.dumps(o), flush=True)


def say(text):
    for word in text.split(" "):
        out({"type": "stream_event", "session_id": "s1", "parent_tool_use_id": None, "event": {"delta": {"type": "text_delta", "text": word + " "}}})
        time.sleep(0.02)


def tool(i, name, args, result):
    out({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": i, "name": name, "input": args}]}})
    out({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": i, "content": result}]}})


# Kravn borra este archivo apenas arranca el programa.
SERVERS = json.load(open(sys.argv[sys.argv.index("--mcp-config") + 1]))["mcpServers"] if "--mcp-config" in sys.argv else {}
OURS = SERVERS.get("kravn_agents")


def workflow():
    """Llama a la herramienta de Kravn, como haría Claude Code."""
    server = subprocess.Popen([OURS["command"], *OURS["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    script = """export const meta = { name: 'revisar', description: 'Revisa dos archivos', phases: [{ title: 'Buscar' }, { title: 'Confirmar' }] }
const all = await parallel(['uno', 'dos'].map(f => () => agent('lento ' + f, { label: f, phase: 'Buscar' })))
return await agent('Confirmar ' + all.length, { label: 'final', phase: 'Confirmar' })"""
    call = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_workflow", "arguments": {"script": script}}}
    server.stdin.write(json.dumps(call) + "\n")
    server.stdin.flush()
    answer = json.loads(server.stdout.readline())["result"]["content"][0]["text"]
    server.terminate()
    return answer


for line in sys.stdin:
    d = json.loads(line)
    if d["type"] == "control_request":
        models = [{"value": "opus", "displayName": "Opus", "resolvedModel": "claude-opus-5-5", "supportedEffortLevels": ["low", "medium", "high", "xhigh"]}]
        out({"type": "control_response", "response": {"subtype": "success", "request_id": d["request_id"], "response": {"models": models, "commands": []}}})
    elif d["type"] == "user":
        # Al retomar, Kravn manda antes lo que ya se habló, y al final avisa qué otras sesiones hay: vale lo último sin ese aviso.
        text = d["message"]["content"][0]["text"].split("<aviso_de_kravn>")[0].strip().splitlines()[-1]
        if "computadora" in text:
            say("Con computadora" if "kravn_computer" in SERVERS else "Sin computadora")
            out({"type": "result", "session_id": "s1", "is_error": False})
            continue
        if "workflow" in text:
            say("Resultado: " + workflow().splitlines()[0])
            out({"type": "result", "session_id": "s1", "is_error": False})
            continue
        if "permiso" in text:
            say("Voy a crear el archivo de saludo.")
            out({"type": "control_request", "request_id": "r1", "session_id": "s1", "request": {"subtype": "can_use_tool", "tool_name": "Write", "input": {"file_path": "saludo.txt", "content": "hola\nchau\n"}}})
            continue
        if "lento" in text:
            say("Empiezo.")
            time.sleep(4)
        tool("b1", "Bash", {"command": "ls", "description": "Ver la carpeta"}, "saludo.txt\n")
        say("Listo, quedó **hecho**.")
        out({"type": "result", "session_id": "s1", "is_error": False})
    elif d["type"] == "control_response":
        say("Archivo creado.")
        out({"type": "result", "session_id": "s1", "is_error": False})
