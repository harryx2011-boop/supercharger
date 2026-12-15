// Weekly checkup: the report (what got worse since last week, each with a fix), Run now, and the
// earlier reports. The GPU driver check lives in the GPU place.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { hasData, useCall } from "@/lib/api/call"
import { freedLabel } from "@/lib/live"
import { goTo, useNav } from "@/lib/nav"
import { cn } from "@/lib/utils"
import { toDate } from "@/features/dashboard/levels"
import { changeWord, fixTab, reportFocus, runCheckup, sampleReport, sampleReports, type Change, type Fix, type Report, type ReportRow } from "@/features/checkup/checkup"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { LEGACY_TABS, type Live } from "../registry"
import { Loaded } from "../safety/Loaded"

const TONE: Record<Change, string> = { worse: "text-status-warn", better: "text-status-ok", same: "text-muted-foreground", new: "text-foreground" }
const FIX_LABEL: Record<Fix["kind"], string> = { tab: "Open", optimize: "Optimize", clean: "Clean up", tweaks: "See tweaks", startup: "Startup apps" }
const day = (t: number) => toDate(t).toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" })
const worseLine = (n: number) => (n ? `${n} thing${n === 1 ? "" : "s"} got worse since last week.` : "Nothing got worse since last week.")
const fixLabel = (f: Fix) => (f.kind === "tab" ? `Open ${LEGACY_TABS[f.target ?? "dashboard"]?.label ?? "it"}` : FIX_LABEL[f.kind])

export function ReportRows({ report, onFix }: { report: Report; onFix: (f: Fix) => void }) {
  return (
    <ol>
      {[...report.items]
        .sort((a, b) => Number(b.change === "worse") - Number(a.change === "worse"))
        .map((i) => (
          <li key={i.id}>
            <Row
              title={i.title}
              sentence={i.detail}
              columns={[
                {
                  width: 210,
                  children: (
                    <span className="font-mono tabular text-14">
                      {i.now}
                      {i.before && <span className="text-muted-foreground">, was {i.before}</span>}
                    </span>
                  ),
                },
                { width: 160, children: <span className={cn("text-14 font-medium", TONE[i.change])}>{changeWord(i.change)}</span> },
              ]}
              control={<div className="flex w-28 justify-end">{i.fix && <Button onClick={() => onFix(i.fix!)}>{fixLabel(i.fix)}</Button>}</div>}
            />
          </li>
        ))}
    </ol>
  )
}

const SHOWN = 6

export function EarlierRows({ rows, sel, onPick }: { rows: ReportRow[]; sel: string | null; onPick: (id: string) => void }) {
  const [all, setAll] = useState(false)
  if (rows.length === 0) return <Notice kind="empty" message="No earlier checkups yet." />
  return (
    <>
      <ol>
        {(all ? rows : rows.slice(0, SHOWN)).map((r) => (
          <li key={r.id}>
            <Row
              title={day(r.t)}
              sentence={r.worse ? `${r.worse} got worse` : "Nothing got worse"}
              control={<div className="flex w-24 justify-end">{r.id === sel ? <span className="text-14 text-muted-foreground">Shown above</span> : <Button onClick={() => onPick(r.id)}>Show</Button>}</div>}
            />
          </li>
        ))}
      </ol>
      {rows.length > SHOWN && !all && (
        <Button variant="text" className="mt-2 -ml-3" onClick={() => setAll(true)}>
          Show all {rows.length}
        </Button>
      )}
    </>
  )
}

function SavedReport({ id, onFix }: { id: string; onFix: (f: Fix) => void }) {
  const r = useCall<Report>("checkup_get", { id }, () => sampleReport(id))
  return (
    <Loaded res={r.res} what="this checkup" reload={r.reload} rows={4}>
      {(rep) => <ReportRows report={rep} onFix={onFix} />}
    </Loaded>
  )
}

export function Checkup({ live }: { live: Live }) {
  const list = useCall<ReportRow[]>("checkup_list", {}, sampleReports)
  const nav = useNav()
  const [picked, setPicked] = useState<{ id: string; seq: number } | null>(null)
  const [fresh, setFresh] = useState<Report | null>(null)
  const [running, setRunning] = useState(false)
  const [note, setNote] = useState<string | null>(null)

  async function runNow() {
    setRunning(true)
    setNote(null)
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
    <Button variant="action" disabled={running} onClick={() => void runNow()}>
      {running ? "Checking…" : "Run now"}
    </Button>
  )
  const rows = hasData(list.res) ? list.res.data : []
  const want = reportFocus(nav.focus)
  const sel = (picked?.seq === nav.seq ? picked.id : null) ?? (want && rows.some((r) => r.id === want) ? want : (rows[0]?.id ?? null))
  const current = rows.find((r) => r.id === sel)

  return (
    <Section title="Weekly checkup">
      <Loaded res={list.res} what="your checkups" reload={list.reload} rows={4}>
        {() =>
          sel && current ? (
            <>
              <Row title={`Checkup of ${day(current.t)}`} sentence={worseLine(current.worse)} control={run} />
              <Focusable id={`report:${sel}`} className="rounded-none">
                {fresh?.id === sel ? <ReportRows report={fresh} onFix={fix} /> : <SavedReport id={sel} onFix={fix} />}
              </Focusable>
              <h3 className="mt-8 mb-2 text-16 font-semibold">Earlier checkups</h3>
              <div className="border-t border-border">
                <EarlierRows rows={rows} sel={sel} onPick={(id) => setPicked({ id, seq: nav.seq })} />
              </div>
            </>
          ) : (
            <Row title="No checkup yet" sentence="The first one runs on Sunday at 10:00, or the next time the PC starts after that." control={run} />
          )
        }
      </Loaded>
      {note && <Notice kind="empty" message={note} />}
    </Section>
  )
}
