type Boot = { t: number; ms: number }

/** The last boots as bars, oldest first; the newest is the bright one. One labelled figure, not a row of buttons. */
export function BootBars({ boots }: { boots: Boot[] }) {
  const max = Math.max(...boots.map((b) => b.ms))
  const last = boots[boots.length - 1]
  return (
    <div role="img" aria-label={`Boot times, the last ${boots.length} starts, oldest first. The latest took ${(last.ms / 1000).toFixed(0)} seconds.`} className="flex h-20 items-end gap-1">
      {boots.map((b, i) => (
        <div
          key={b.t}
          title={`${new Date(b.t * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short" })}, ${(b.ms / 1000).toFixed(1)} s`}
          className={i === boots.length - 1 ? "min-w-0 flex-1 rounded-t-sm bg-foreground" : "min-w-0 flex-1 rounded-t-sm bg-line-ctl"}
          style={{ height: `${(b.ms / max) * 100}%` }}
        />
      ))}
    </div>
  )
}
