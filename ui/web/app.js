// Carga la ventana (Rust compilado a WebAssembly) y la une con la parte nativa.
import init, { start } from './ui/kravn_ui.js'

const { core, event } = window.__TAURI__
globalThis.kravnPanes = {}
globalThis.kravnInvoke = (name, args) => core.invoke(name, JSON.parse(args))
globalThis.kravnSay = (id, line) => core.invoke('pane_say', { id, line })
globalThis.kravnOpen = (url) => core.invoke('open_url', { url })
await event.listen('line', ({ payload }) => document.getElementById(`pane-${payload.pane}`)?.contentWindow.postMessage(payload.line, '*'))
await init({ module_or_path: new URL('./ui/kravn_ui_bg.wasm', import.meta.url) })
const begin = JSON.stringify(await core.invoke('start'))
await event.listen('kravn', ({ payload }) => globalThis.kravnHeard?.(JSON.stringify(payload)))
start(begin)
