#!/bin/bash
# Arma Kravn.app y su instalador. Usa lo que ya compilaron ../kravn-core y ../kravn-extension.
# Con `test` arma la de desarrollo, que es la que usa test/app.py.
set -euo pipefail
cd "$(dirname "$0")/.."
FROM=../kravn-core/dist
BROWSER=../kravn-extension/target/release/kravn-browser
[ -f "$FROM/web/panel/kravn_panel_bg.wasm" ] || { echo "Falta compilar lo compartido: ../kravn-core/scripts/build.sh"; exit 1; }
[ -f "$BROWSER" ] || { echo "Falta compilar el puente del navegador: ../kravn-extension/scripts/build.sh"; exit 1; }

cargo build --release -p kravn-ui --target wasm32-unknown-unknown

# Se arma aparte: si algo falla, queda lo anterior.
rm -rf dist.new
mkdir -p dist.new/web
cp -cR "$FROM/bin" "$FROM/locales" dist.new/
cp -c "$BROWSER" dist.new/bin/
cp -R "$FROM"/web/* ui/web/* dist.new/web/
wasm-bindgen --target web --no-typescript --out-dir dist.new/web/ui target/wasm32-unknown-unknown/release/kravn_ui.wasm
rm -rf dist
mv dist.new dist

if [ "${1:-}" = test ]; then
  cargo tauri build --debug --bundles app
  exit
fi
# Con el certificado del desarrollador, si lo hay: macOS ata los permisos a la firma.
SIGN="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
[ -z "$SIGN" ] || export APPLE_SIGNING_IDENTITY="$SIGN"
# Sin CI, armar el instalador abre y acomoda una ventana del Finder.
CI=true cargo tauri build
echo "Listo: target/release/bundle"
