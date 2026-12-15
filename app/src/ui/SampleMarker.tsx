/** The one "Sample data" marker. Only the shell draws it; a place never does. */
export function SampleMarker() {
  return (
    <span className="inline-flex h-6 shrink-0 items-center gap-2 rounded-full border border-line-ctl px-3 text-12 whitespace-nowrap text-muted-foreground">
      <span aria-hidden className="size-2 rounded-full border-2 border-status-warn" />
      Sample data
    </span>
  )
}
