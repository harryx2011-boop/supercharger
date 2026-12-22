// One setting: label, a one-line hint, a lock badge when it needs admin, the live state as a
// switch or a select, and the reason when the last change did not take.
import { LockSimple } from "@phosphor-icons/react"
import { Badge } from "@/components/ui/badge"
import { ListRow } from "@/components/ui/list-row"
import { Switch } from "@/components/ui/switch"
import type { Setting } from "./customize"
import { SettingSelect } from "./SettingSelect"

/** `shown` is the in-flight request, else the live state. */
type Props = { s: Setting; shown: string | null; busy: boolean; error?: string; onChange: (state: string) => void }

export function SettingRow({ s, shown, busy, error, onChange }: Props) {
  const failed = error ?? s.error
  const locked = busy || !!s.error
  const control =
    s.kind === "toggle" ? (
      <Switch checked={shown === "on"} disabled={locked} onCheckedChange={(on) => onChange(on ? "on" : "off")} aria-label={`${s.label}: ${shown ?? "unknown"}`} />
    ) : (
      <SettingSelect s={s} value={shown} disabled={locked} onChange={onChange} />
    )
  return (
    <ListRow
      data-setting={s.id}
      title={s.label}
      description={s.hint}
      meta={
        <span className="flex items-center justify-end gap-1.5">
          {shown === null && !s.error && <span>State unknown</span>}
          {s.needsAdmin && (
            <Badge variant="outline" className="rounded-full">
              <LockSimple aria-hidden /> Needs admin
            </Badge>
          )}
        </span>
      }
      actions={control}
    >
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {failed}
        </p>
      )}
    </ListRow>
  )
}
