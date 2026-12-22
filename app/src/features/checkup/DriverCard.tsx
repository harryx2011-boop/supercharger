// NVIDIA driver check (plan 2026-11-09-v0.3, goal 7): installed versus latest, the release notes,
// "skip this version". Supercharger never installs a driver; the button opens NVIDIA's page.
import { useState } from "react"
import { ArrowClockwise, ArrowSquareOut, FileText } from "@phosphor-icons/react"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { hasData, useCall } from "@/lib/api/call"
import { toDate } from "@/features/dashboard/levels"
import { checkDriver, driverLine, nvidiaUrl, openLink, sampleDriver, skipDriver, type Driver } from "./checkup"

const PILL = { current: ["ok", "Up to date"], update: ["warn", "Update out"], skipped: ["idle", "Skipped"], unknown: ["idle", "Not checked"] } as const

export function DriverCard() {
  const drv = useCall<Driver>("driver_check", { force: false }, sampleDriver)
  const [shown, setShown] = useState<Driver | null>(null)
  const [busy, setBusy] = useState(false)
  const res = shown ? { kind: drv.res?.kind === "sample" ? ("sample" as const) : ("live" as const), data: shown } : drv.res

  async function again() {
    setBusy(true)
    const r = await checkDriver(true)
    setBusy(false)
    if (hasData(r)) setShown(r.data)
  }

  async function skip(d: Driver) {
    if (!d.latest) return
    const r = await skipDriver(d.latest)
    if (hasData(r) && r.data.ok) setShown({ ...d, status: "skipped" })
  }

  return (
    <Focusable id="driver">
      <Panel title="GPU driver" description="Checked once a day against NVIDIA's site." action={<SampleMark res={res} />}>
        <Resolved res={res} what="the driver check" compact>
          {(d) => {
            const [tone, word] = PILL[d.status]
            return (
              <div className="flex flex-col gap-4">
                <div className="flex items-start justify-between gap-3">
                  <p className="tabular text-3xl font-semibold tracking-tight">{d.installed}</p>
                  <StatusPill tone={tone} live={false}>{word}</StatusPill>
                </div>
                <p className="text-sm text-muted-foreground">
                  {driverLine(d)}
                  {d.latestDate && d.status !== "current" ? ` Released ${toDate(d.latestDate).toLocaleDateString("en-GB", { day: "numeric", month: "short" })}.` : ""}
                </p>
                <div className="flex flex-wrap gap-2">
                  {d.status === "update" && nvidiaUrl(d.pageUrl) && (
                    <Button size="sm" className="rounded-full" onClick={() => openLink(d.pageUrl)}>
                      <ArrowSquareOut /> Open NVIDIA's page
                    </Button>
                  )}
                  {nvidiaUrl(d.notesUrl) && (
                    <Button variant="outline" size="sm" className="rounded-full" onClick={() => openLink(d.notesUrl!)}>
                      <FileText /> Release notes
                    </Button>
                  )}
                  {d.status === "update" && d.latest && (
                    <Button variant="ghost" size="sm" className="rounded-full" onClick={() => skip(d)}>
                      Skip {d.latest}
                    </Button>
                  )}
                  <Button variant="ghost" size="sm" className="ml-auto rounded-full" disabled={busy} onClick={again}>
                    <ArrowClockwise /> Check now
                  </Button>
                </div>
                <p className="text-xs text-muted-foreground">Supercharger never installs drivers. NVIDIA's page has the download.</p>
              </div>
            )
          }}
        </Resolved>
      </Panel>
    </Focusable>
  )
}
