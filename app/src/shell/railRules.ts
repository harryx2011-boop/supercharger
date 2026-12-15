export const RAIL_KEY = "sc.sidebar"

const TYPING_TAGS = new Set(["INPUT", "TEXTAREA", "SELECT"])

/** A saved choice from Ctrl+B; null means follow the window width. */
export function readPref(stored: string | null): boolean | null {
  return stored === "expanded" ? true : stored === "collapsed" ? false : null
}

type KeyLike = { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }

export function isToggleKey(e: KeyLike, targetTag: string | undefined, editable: boolean): boolean {
  if (editable || (targetTag && TYPING_TAGS.has(targetTag))) return false
  return (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "b"
}

export function loadPref(): boolean | null {
  try {
    return readPref(globalThis.localStorage?.getItem(RAIL_KEY) ?? null)
  } catch {
    return null
  }
}

export function savePref(expanded: boolean) {
  try {
    globalThis.localStorage?.setItem(RAIL_KEY, expanded ? "expanded" : "collapsed")
  } catch {
    return
  }
}
