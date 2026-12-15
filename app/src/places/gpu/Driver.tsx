// NVIDIA driver check: installed versus latest, the release notes, "skip this version". Supercharger
// never installs a driver; the button opens NVIDIA's page.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { hasData, useCall } from "@/lib/api/call"
import { cn } from "@/lib/utils"
import { toDate } from "@/features/dashboard/levels"
import { checkDriver, driverLine, nvidiaUrl, openLink, sampleDriver, skipDriver, type Driver as DriverData } from "@/features/checkup/checkup"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { Loaded } from "../safety/Loaded"

const STATE = { current: ["Up to date", "text-status-ok"], update: ["Update out", "text-status-warn"], skipped: ["Skipped", "text-muted-foreground"], unknown: ["Not checked", "text-muted-foreground"] } as const

type DriverRowsProps = { d: DriverData; busy: boolean; onAgain: () => void; onSkip: (d: DriverData) => void }

export function DriverRows({ d, busy, onAgain, onSkip }: DriverRowsProps) {
  const [word, tone] = STATE[d.status]
  const released = d.latestDate && d.status !== "current" ? ` Released ${toDate(d.latestDate).toLocaleDateString("en-GB", { day: "numeric", month: "short" })}.` : ""
  return (
    <>
      <Row
        title={<span className="font-mono tabular">{d.installed}</span>}
        sentence={
          <>
            <span className="block">
              {driverLine(d)}
              {released}
            </span>
            <span className="mt-1 -ml-3 flex flex-wrap">
              {nvidiaUrl(d.notesUrl) && (
                <Button variant="text" onClick={() => void openLink(d.notesUrl!)}>
                  Release notes
                </Button>
              )}
              {d.status === "update" && d.latest && (
                <Button variant="text" onClick={() => onSkip(d)}>
                  Skip {d.latest}
                </Button>
              )}
              <Button variant="text" disabled={busy} onClick={onAgain}>
                Check now
              </Button>
            </span>
          </>
        }
        control={
          <>
            <span className={cn("text-14 font-medium", tone)}>{word}</span>
            {d.status === "update" && nvidiaUrl(d.pageUrl) && <Button onClick={() => void openLink(d.pageUrl)}>Open NVIDIA's page</Button>}
          </>
        }
      />
      <p className="mt-3 text-14 text-muted-foreground">Supercharger never installs drivers. NVIDIA's page has the download.</p>
    </>
  )
}

export function Driver() {
  const drv = useCall<DriverData>("driver_check", { force: false }, sampleDriver)
  const [shown, setShown] = useState<DriverData | null>(null)
  const [busy, setBusy] = useState(false)
  const res = shown ? { kind: drv.res?.kind === "sample" ? ("sample" as const) : ("live" as const), data: shown } : drv.res

  async function again() {
    setBusy(true)
    const r = await checkDriver(true)
    setBusy(false)
    if (hasData(r)) setShown(r.data)
  }

  async function skip(d: DriverData) {
    if (!d.latest) return
    const r = await skipDriver(d.latest)
    if (hasData(r) && r.data.ok) setShown({ ...d, status: "skipped" })
  }

  return (
    <Focusable id="driver" className="rounded-lg">
      <Section title="Driver">
        <Loaded res={res} what="the driver check" reload={drv.reload} rows={1}>
          {(d) => <DriverRows d={d} busy={busy} onAgain={() => void again()} onSkip={(x) => void skip(x)} />}
        </Loaded>
      </Section>
    </Focusable>
  )
}
