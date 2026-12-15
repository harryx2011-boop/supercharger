import { useEffect, useRef, useState } from "react"
import { useMedia } from "@/lib/use-media"
import { isToggleKey, loadPref, savePref } from "./railRules"

/** Labels shown from 1100 px up; Ctrl+B flips it and the choice is remembered. */
export function useRailExpanded(): boolean {
  const wide = useMedia("(min-width: 1100px)")
  const [pref, setPref] = useState<boolean | null>(loadPref)
  const expanded = pref ?? wide
  const now = useRef(expanded)
  now.current = expanded

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      if (!isToggleKey(e, target?.tagName, !!target?.isContentEditable)) return
      e.preventDefault()
      setPref(!now.current)
      savePref(!now.current)
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

  return expanded
}
