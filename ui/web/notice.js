// El aviso de que Kravn está usando la computadora, con el botón para frenarlo.
const { core, event } = window.__TAURI__
const text = document.getElementById('text')
const stop = document.getElementById('stop')

event.listen('doing', (e) => { text.textContent = e.payload })
const [doing, label] = await core.invoke('computer_doing')
text.textContent = doing
stop.textContent = `${label} ⌥⌘.`
stop.addEventListener('click', () => core.invoke('computer_stop'))
