// Shown from the first change that needs Explorer restarted until Explorer has restarted.
import { ArrowClockwise } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { CountPill } from "@/components/ui/count-pill"

type Props = { count: number; busy: boolean; error?: string; onRestart: () => void }

export function RestartBar({ count, busy, error, onRestart }: Props) {
  return (
    <div
      role="status"
      data-restart-bar
      className="sticky bottom-4 z-10 max-[760px]:bottom-[calc(68px+1rem+env(safe-area-inset-bottom,0px))] flex flex-wrap items-center gap-3 rounded-full border bg-popover/95 py-2 pr-2 pl-5 shadow-lg backdrop-blur animate-in fade-in slide-in-from-bottom-2 duration-200 motion-reduce:animate-none"
    >
      <CountPill count={count} variant="default" />
      <span className="text-sm">change{count === 1 ? "" : "s"} need Explorer to restart. The taskbar and open folders close for a moment.</span>
      {error && <span className="text-sm text-destructive">{error}</span>}
      <Button className="ml-auto rounded-full" disabled={busy} onClick={onRestart}>
        <ArrowClockwise /> {busy ? "Restarting…" : "Restart Explorer"}
      </Button>
    </div>
  )
}
