// The Customize screen's body: search, one panel per group, the Restart Explorer bar.
import { Panel } from "@/components/ui/panel"
import { SearchField } from "@/components/ui/search-field"
import { sections, type Listing, type Setting, type Ui } from "./customize"
import { RestartBar } from "./RestartBar"
import { SettingRow } from "./SettingRow"

type Props = {
  listing: Listing
  ui: Ui
  q: string
  onQ: (q: string) => void
  onChange: (s: Setting, state: string) => void
  restart: { busy: boolean; error?: string; onRestart: () => void }
}

export function CustomizeView({ listing, ui, q, onQ, onChange, restart }: Props) {
  const shown = sections(listing, q)
  return (
    <div className="flex flex-col gap-6">
      <SearchField value={q} onValueChange={onQ} placeholder="Search settings" className="w-64" />
      {shown.length === 0 && <p className="py-8 text-center text-sm text-muted-foreground">No setting matches. Try another word.</p>}
      {shown.map(({ group, rows }) => (
        <Panel key={group} title={group} flush>
          <div className="divide-y">
            {rows.map((s) => (
              <SettingRow key={s.id} s={s} shown={ui.asked[s.id] ?? s.state} busy={s.id in ui.asked} error={ui.errors[s.id]} onChange={(state) => onChange(s, state)} />
            ))}
          </div>
        </Panel>
      ))}
      {ui.pending.length > 0 && <RestartBar count={ui.pending.length} busy={restart.busy} error={restart.error} onRestart={restart.onRestart} />}
    </div>
  )
}
