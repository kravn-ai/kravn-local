#!/bin/bash
# Arma Kravn.app y su instalador. Usa lo que ya compilaron ../kravn-core y ../kravn-extension.
# Con `test` arma la de desarrollo, que es la que usa test/app.py. Con `update`, también una más nueva para test/update.py.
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

if [ "${1:-}" = test ] || [ "${1:-}" = update ]; then
  cargo tauri build --debug --bundles app
  [ "$1" = update ] || exit 0
  # Dos versiones, para que test/update.py pase de una a la otra.
  rm -rf target/update
  mkdir -p target/update/{old,new}
  cp -cR target/debug/bundle/macos/Kravn.app target/update/old/
  CARGO_TARGET_DIR="$PWD/target/newer" cargo tauri build --debug --bundles app --config '{"version":"9.9.9"}'
  cp -cR target/newer/debug/bundle/macos/Kravn.app target/update/new/
  exit
fi
# Con el certificado del desarrollador, si lo hay: macOS ata los permisos a la firma.
SIGN="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
[ -z "$SIGN" ] || export APPLE_SIGNING_IDENTITY="$SIGN"
# Con la clave de las actualizaciones, si está, arma también el paquete con el que se actualiza sola.
if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ] && [ -f ~/.tauri/kravn-updater.key ]; then
  export TAURI_SIGNING_PRIVATE_KEY=~/.tauri/kravn-updater.key
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -a kravn -s kravn-updater -w)"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
fi
rm -f target/release/bundle/macos/Kravn.app.tar.gz*
# Sin CI, armar el instalador abre y acomoda una ventana del Finder.
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  CI=true cargo tauri build --config src-tauri/tauri.updater.conf.json
else
  CI=true cargo tauri build
fi
echo "Listo: target/release/bundle"
