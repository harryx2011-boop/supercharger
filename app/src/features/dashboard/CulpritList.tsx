// The first thing on the Dashboard (plan 2026-11-09-v0.3, goal 1, Q98, Q102): the apps working
// the PC hardest, worst first, each with its reason in words and one fix that says what it does
// first. Re-read every 2 s while the window is on screen. LED dots show each app's share.
import { useEffect, useState } from "react"
import { ArrowClockwise, ArrowSquareOut, Broom, CheckCircle, Gauge, TrendUp, XCircle } from "@phosphor-icons/react"
import { DotMeter } from "@/components/brand/dot-bolt"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { useCall } from "@/lib/api/call"
import { bytes, rate } from "@/lib/format"
import { fixPreview, runFix, sampleCulprits, type Culprit, type FixKind } from "./culprits"

const ICON: Record<FixKind, typeof XCircle> = { end: XCircle, restart: ArrowClockwise, trim: Broom, priority: Gauge, taskmgr: ArrowSquareOut }
const COLS = ["CPU", "RAM", "Disk", "GPU", "VRAM"]

function useOnScreen() {
  const [on, setOn] = useState(() => typeof document === "undefined" || document.visibilityState === "visible")
  useEffect(() => {
    const f = () => setOn(document.visibilityState === "visible")
    document.addEventListener("visibilitychange", f)
    return () => document.removeEventListener("visibilitychange", f)
  }, [])
  return on
}

export function CulpritList() {
  const onScreen = useOnScreen()
  const list = useCall<Culprit[]>("culprits", {}, sampleCulprits, onScreen ? 2000 : undefined)
  const [asking, setAsking] = useState<Culprit | null>(null)
  const [note, setNote] = useState<{ text: string; c?: Culprit; retry?: number[] } | null>(null)
  const preview = asking && fixPreview(asking)

  async function fix(c: Culprit, retry?: number[]) {
    setAsking(null)
    setNote(null)
    const o = await runFix(c, retry)
    setNote(o.text ? { text: o.text, c, retry: o.retry } : null)
    list.reload()
  }

  return (
    <Focusable id="culprits">
      <section aria-labelledby="culprits-title" className="flex flex-col rounded-3xl border bg-card">
        <header className="flex flex-wrap items-center gap-3 px-7 pt-6 pb-4">
          <h2 id="culprits-title" className="text-lg font-semibold tracking-tight">Working your PC hardest</h2>
          <span className="ml-auto flex items-center gap-3 text-xs text-muted-foreground">
            <SampleMark res={list.res} />
            Updates every 2 s
          </span>
        </header>
        <Resolved res={list.res} what="the apps slowing your PC" compact>
          {(rows) =>
            rows.length === 0 ? (
              <p className="flex items-center gap-2 px-7 pb-7 text-sm text-muted-foreground">
                <CheckCircle className="size-5 text-[var(--status-ok)]" /> Nothing is working your PC hard right now.
              </p>
            ) : (
              <div role="table" aria-label="Apps working your PC hardest" className="flex flex-col pb-2">
                <div role="row" className="hidden grid-cols-[5rem_minmax(0,1fr)_repeat(5,5.5rem)_11rem] gap-x-4 border-b px-7 pb-2 text-xs text-muted-foreground lg:grid">
                  <span role="columnheader"><span className="sr-only">Share</span></span>
                  <span role="columnheader">App</span>
                  {COLS.map((c) => (
                    <span key={c} role="columnheader" className="text-right">{c}</span>
                  ))}
                  <span role="columnheader"><span className="sr-only">Fix</span></span>
                </div>
                {rows.map((c) => (
                  <Row key={c.app} c={c} max={rows[0].score || 1} onFix={() => (fixPreview(c) ? setAsking(c) : fix(c))} />
                ))}
              </div>
            )
          }
        </Resolved>
        {note && (
          <div className="flex flex-wrap items-center gap-3 border-t px-7 py-3 text-sm" role="status">
            <span className="text-muted-foreground">{note.text}</span>
            {note.retry && note.c && (
              <Button size="sm" className="ml-auto rounded-full" onClick={() => fix(note.c!, note.retry)}>
                Do it as admin
              </Button>
            )}
          </div>
        )}
      </section>

      <ConfirmDialog ask={preview} onCancel={() => setAsking(null)} onConfirm={() => asking && fix(asking)} />
    </Focusable>
  )
}

function Row({ c, max, onFix }: { c: Culprit; max: number; onFix: () => void }) {
  const Icon = ICON[c.fix.kind]
  const cells = [`${Math.round(c.cpu)}%`, bytes(c.memBytes), rate(c.diskBps), `${Math.round(c.gpuPct)}%`, bytes(c.vramBytes)]
  return (
    <div role="row" className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-1 px-7 py-3.5 lg:grid-cols-[5rem_minmax(0,1fr)_repeat(5,5.5rem)_11rem]">
      <span role="cell" className="hidden lg:block">
        <DotMeter value={c.score} max={max} dots={8} />
      </span>
      <span role="cell" className="min-w-0">
        <span className="flex items-baseline gap-2">
          <span className="truncate font-medium">{c.app}</span>
          {c.pids.length > 1 && <span className="tabular shrink-0 text-xs text-muted-foreground">{c.pids.length} processes</span>}
        </span>
        <span className="flex items-center gap-1.5 text-sm text-muted-foreground">
          {c.growing && <TrendUp className="size-4 shrink-0 text-[var(--status-warn)]" aria-label="Growing" />}
          <span className="truncate">{c.reasons.join(" · ")}</span>
        </span>
      </span>
      {cells.map((v, i) => (
        <span key={COLS[i]} role="cell" aria-label={COLS[i]} className="tabular hidden text-right text-sm lg:block">{v}</span>
      ))}
      <span role="cell" className="flex justify-end">
        <Button variant="outline" size="sm" className="rounded-full" onClick={onFix}>
          <Icon /> {c.fix.label}
        </Button>
      </span>
    </div>
  )
}
