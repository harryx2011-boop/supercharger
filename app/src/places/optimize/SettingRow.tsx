import type { Setting } from "@/features/customize/customize"
import { Row } from "@/ui/Row"
import { settingView } from "./applyBar"
import { RowControl } from "./RowControl"
import { SettingSelect } from "./SettingSelect"

type SettingRowProps = {
  s: Setting
  /** The queued state, when this row waits for Apply. */
  queued: string | undefined
  busy: boolean
  onChange: (state: string) => void
}

/** What a setting costs, in words under its sentence column. */
function notes(s: Setting): string[] {
  return [s.error && `Can't read: ${s.error}`, s.needsAdmin && "Needs admin", s.restartExplorer && "Restarts Explorer"].filter((x): x is string => !!x)
}

/** One Windows setting as the same ruled row as a tweak: name, sentence, what it costs, and the switch or a menu. */
export function SettingRow({ s, queued, busy, onChange }: SettingRowProps) {
  const view = settingView(s, queued)
  const shown = queued ?? s.state
  return (
    <Row
      title={s.label}
      sentence={s.hint}
      columns={[
        {
          width: 270,
          children: notes(s).map((n) => (
            <p key={n} className="text-12 text-muted-foreground">
              {n}
            </p>
          )),
        },
        { width: 72, children: null },
      ]}
      control={
        <RowControl
          view={view}
          label={s.label}
          busy={busy}
          onChange={(on) => onChange(on ? "on" : "off")}
          custom={s.kind === "select" ? <SettingSelect s={s} value={shown} pending={view.pending} disabled={busy || view.locked} onChange={onChange} /> : undefined}
        />
      }
      disabled={view.locked}
      pending={view.pending}
    />
  )
}
