// Hace de editor para el panel: le da lo que `boot.js` espera y pasa sus mensajes a la app.
const id = new URLSearchParams(location.search).get('pane')
const app = window.parent
const { preferences, theme } = app.kravnPanes[id]

document.documentElement.style.colorScheme = theme || ''
document.body.dataset.preferences = JSON.stringify(preferences)
globalThis.acquireVsCodeApi = () => ({ postMessage: (json) => app.kravnSay(id, json), getState: () => ({}), setState: () => {} })

// Un enlace se abre en el navegador: acá reemplazaría al chat.
document.addEventListener('click', (e) => {
  const link = e.target.closest?.('a[href]')
  if (!link) return
  e.preventDefault()
  app.kravnOpen(link.href)
}, true)

await import('./boot.js')
