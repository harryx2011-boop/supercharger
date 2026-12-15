import { useEffect } from "react"

/** The element id of the part of Diagnose an old tab id opens: only the old Checkup tab names one. */
export const checkupTarget = (section: string | undefined) => (section === "checkup" ? "checkup" : null)

/** Scrolls the element with `id` into view once the sections above it have drawn their first rows. Does nothing for null. */
export function useSectionScroll(id: string | null) {
  useEffect(() => {
    if (!id) return
    const t = setTimeout(() => document.getElementById(id)?.scrollIntoView({ block: "start" }), 300)
    return () => clearTimeout(t)
  }, [id])
}
