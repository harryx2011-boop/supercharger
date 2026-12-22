// Checkup tab (plan 2026-11-09-v0.3, goals 6-7): the weekly report (what got worse since last
// week, each with a one-click fix), the earlier reports, Run now, and the GPU driver check.
import { useState, type ReactNode } from "react"
import { ArrowRight, Lightning, Play } from "@phosphor-icons/react"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { hasData, useCall, type Res } from "@/lib/api/call"
import { freedLabel } from "@/lib/live"
import { goTo, useNav } from "@/lib/nav"
import type { useLive } from "@/lib/use-live"
import { cn } from "@/lib/utils"
import { TABS } from "@/app/tabs"
import { toDate } from "@/features/dashboard/levels"
import { changeWord, fixTab, reportFocus, runCheckup, sampleReport, sampleReports, type Change, type Fix, type Report, type ReportRow } from "./checkup"
import { DriverCard } from "./DriverCard"

const TONE: Record<Change, "warn" | "ok" | "idle" | "busy"> = { worse: "warn", better: "ok", same: "idle", new: "busy" }
const FIX_LABEL: Record<Fix["kind"], string> = { tab: "Open", optimize: "Optimize", clean: "Clean up", tweaks: "See tweaks", startup: "Startup apps" }
const day = (t: number) => toDate(t).toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" })

type PanelProps = { res: Res<Report> | null; run: ReactNode; note: string | null; onFix: (f: Fix) => void }

export function CheckupScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const list = useCall<ReportRow[]>("checkup_list", {}, sampleReports)
  const nav = useNav()
  const [picked, setPicked] = useState<{ id: string; seq: number } | null>(null)
  const [fresh, setFresh] = useState<Report | null>(null)
  const [running, setRunning] = useState(false)
  const [note, setNote] = useState<string | null>(null)

  async function runNow() {
    setRunning(true)
    const r = await runCheckup()
    setRunning(false)
    if (r.kind === "unbuilt") return setNote("Running a checkup is not available yet.")
    if (r.kind === "error") return setNote(r.message)
    setFresh(r.data)
    setPicked({ id: r.data.id, seq: nav.seq })
    list.reload()
  }

  async function fix(f: Fix) {
    const tab = fixTab(f)
    if (tab) return goTo(tab)
    const r = await live.optimize()
    setNote(r.ok ? freedLabel(r.freedMb) : r.message)
  }

  const run = (
    <Button size="sm" className="rounded-full" disabled={running} onClick={runNow}>
      <Play /> {running ? "Checking…" : "Run now"}
    </Button>
  )

  const rows = hasData(list.res) ? list.res.data : []
  const want = reportFocus(nav.focus)
  const sel = (picked?.seq === nav.seq ? picked.id : null) ?? (want && rows.some((r) => r.id === want) ? want : (rows[0]?.id ?? null))

  return (
    <div className="grid items-start gap-6 xl:grid-cols-[2fr_1fr]">
      {!hasData(list.res) ? (
        <Resolved res={list.res} what="checkups">{() => null}</Resolved>
      ) : sel ? (
        <Focusable id={`report:${sel}`}>
          {fresh?.id === sel ? (
            <ReportPanel res={{ kind: list.res.kind, data: fresh }} run={run} note={note} onFix={fix} />
          ) : (
            <Saved id={sel} run={run} note={note} onFix={fix} />
          )}
        </Focusable>
      ) : (
        <Panel title="Weekly checkup" action={run}>
          <p className="py-6 text-sm text-muted-foreground">No checkup yet. The first one runs on Sunday at 10:00, or the next time the PC starts after that.</p>
          {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
        </Panel>
      )}
      <div className="flex flex-col gap-6">
        <DriverCard />
        {hasData(list.res) && <History rows={rows} sel={sel} onPick={(id) => setPicked({ id, seq: nav.seq })} />}
      </div>
    </div>
  )
}

function Saved({ id, ...rest }: { id: string } & Omit<PanelProps, "res">) {
  const r = useCall<Report>("checkup_get", { id }, () => sampleReport(id))
  return <ReportPanel res={r.res} {...rest} />
}

function ReportPanel({ res, run, note, onFix }: PanelProps) {
  const r = hasData(res) ? res.data : null
  const worse = r ? r.items.filter((i) => i.change === "worse").length : 0
  return (
    <Panel
      title={r ? `Checkup of ${day(r.t)}` : "Weekly checkup"}
      description={r ? (worse ? `${worse} thing${worse === 1 ? "" : "s"} got worse since last week.` : "Nothing got worse since last week.") : undefined}
      action={<span className="flex items-center gap-2"><SampleMark res={res} />{run}</span>}
      flush
    >
      <Resolved res={res} what="this checkup" compact>
        {(rep) => (
          <ol className="divide-y">
            {[...rep.items].sort((a, b) => Number(b.change === "worse") - Number(a.change === "worse")).map((i) => (
              <li key={i.id} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-1 px-6 py-4">
                <span className="flex min-w-0 flex-col gap-1">
                  <span className="flex flex-wrap items-baseline gap-x-3">
                    <span className="font-medium">{i.title}</span>
                    <span className="tabular text-sm">
                      {i.now}
                      {i.before && <span className="text-muted-foreground">, was {i.before}</span>}
                    </span>
                  </span>
                  <span className="text-sm text-muted-foreground">{i.detail}</span>
                  <StatusPill tone={TONE[i.change]} live={false} className="mt-1 self-start">{changeWord(i.change)}</StatusPill>
                </span>
                {i.fix && (
                  <Button variant={i.fix.kind === "optimize" ? "default" : "outline"} size="sm" className="rounded-full" onClick={() => onFix(i.fix!)}>
                    {i.fix.kind === "optimize" && <Lightning />}
                    {i.fix.kind === "tab" ? `Open ${TABS.find((t) => t.value === i.fix!.target)?.label ?? "it"}` : FIX_LABEL[i.fix.kind]}
                    {i.fix.kind !== "optimize" && <ArrowRight />}
                  </Button>
                )}
              </li>
            ))}
          </ol>
        )}
      </Resolved>
      {note && <p className="border-t px-6 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
    </Panel>
  )
}

function History({ rows, sel, onPick }: { rows: ReportRow[]; sel: string | null; onPick: (id: string) => void }) {
  return (
    <Panel title="Earlier checkups" description="Pick a week to see its report." flush>
      {rows.length === 0 ? (
        <p className="px-5 py-6 text-sm text-muted-foreground">None yet.</p>
      ) : (
        <ol className="flex flex-col">
          {rows.map((r) => (
            <li key={r.id}>
              <button
                type="button"
                onClick={() => onPick(r.id)}
                aria-current={r.id === sel || undefined}
                className={cn("flex w-full items-center justify-between gap-3 border-b px-5 py-3 text-left text-sm transition-colors last:border-b-0 hover:bg-muted/50", r.id === sel && "bg-muted")}
              >
                {day(r.t)}
                <span className="tabular text-xs text-muted-foreground">{r.worse ? `${r.worse} got worse` : "Nothing got worse"}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
    </Panel>
  )
}
