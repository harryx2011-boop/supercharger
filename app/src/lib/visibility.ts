// Whether the window is hidden in the tray. WebView2 keeps the page "visible" after hide(), so
// the backend's `app-visibility` event decides (notify.rs); polls skip their call while hidden.
import { isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

let hidden = false
let started = false

function watch() {
  if (started || !isTauri()) return
  started = true
  void listen<{ visible: boolean }>("app-visibility", (e) => {
    hidden = !e.payload.visible
  })
}

export function appHidden() {
  watch()
  return hidden || (typeof document !== "undefined" && document.hidden)
}
