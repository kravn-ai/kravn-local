#!/usr/bin/env python3
"""Junta en out/ lo que se publica de una versión: el instalador y, si se pudo firmar, lo que necesita para actualizarse.

Correr después de scripts/build.sh. `latest.json` es lo que lee cada Kravn instalado: solo se escribe si el paquete está
firmado con la clave de las actualizaciones, para esta versión, y la app con el certificado de Apple. Sin él, macOS le
quitaría los permisos a quien se actualiza.
"""
import base64
import datetime
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = ROOT / "target/release/bundle"
OUT = ROOT / "out"
RELEASES = "https://github.com/kravn-ai/kravn-local/releases/download"


def signed(package, version, public):
    """El texto de la firma, si es de esa clave y de esa versión. La firma en sí la revisa la app."""
    text = package.with_name(package.name + ".sig").read_text().strip()
    lines = base64.b64decode(text).decode().splitlines()
    key = base64.b64decode(base64.b64decode(public).decode().splitlines()[1])
    if base64.b64decode(lines[1])[2:10] != key[2:10]:
        sys.exit("El paquete está firmado con otra clave: nadie se podría actualizar")
    if f"version:{version}" not in lines[2].split("trusted comment: ", 1)[1].split("\t"):
        sys.exit(f"La firma no es de la versión {version}")
    return text


def main():
    conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text())
    version = conf["version"]
    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir()
    # El nombre que pone Tauri depende de su propio programa, no de para qué procesador es la app.
    if subprocess.run(["lipo", "-archs", BUNDLE / "macos/Kravn.app/Contents/MacOS/kravn-local"], capture_output=True, text=True).stdout.split() != ["arm64"]:
        sys.exit("La app no es para Apple Silicon")
    [image] = BUNDLE.glob(f"dmg/Kravn_{version}_*.dmg")
    shutil.copy(image, OUT / f"Kravn_{version}_aarch64.dmg")
    package = BUNDLE / "macos/Kravn.app.tar.gz"
    seal = subprocess.run(["codesign", "-dv", "--verbose=2", BUNDLE / "macos/Kravn.app"], capture_output=True, text=True).stderr
    missing = [what for what, ok in (("la clave de las actualizaciones", package.exists()), ("el certificado de Apple", "Authority=Developer ID Application" in seal)) if not ok]
    if missing:
        return print(f"Sin {' ni '.join(missing)}: solo el instalador, sin actualización", file=sys.stderr)
    signature = signed(package, version, conf["plugins"]["updater"]["pubkey"])
    name = f"Kravn_{version}_aarch64.app.tar.gz"
    shutil.copy(package, OUT / name)
    latest = {
        "version": version,
        "notes": f"https://github.com/kravn-ai/kravn-local/releases/tag/v{version}",
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {"darwin-aarch64": {"url": f"{RELEASES}/v{version}/{name}", "signature": signature}},
    }
    (OUT / "latest.json").write_text(json.dumps(latest, indent=2) + "\n")
    print(f"Listo: {OUT}")


main()
