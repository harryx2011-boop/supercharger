import { Row } from "@/ui/Row"
import { Switch } from "@/ui/Switch"

type AutostartRowProps = { on: boolean; busy: boolean; onChange: (on: boolean) => void }

/** One On/Off row; the word stays beside the switch. */
export function AutostartRow({ on, busy, onChange }: AutostartRowProps) {
  return (
    <Row
      title="Open in the tray at sign-in"
      sentence="Supercharger starts when you sign in, so alerts and profiles keep working."
      control={
        <>
          <span className="w-7 text-right text-14">{on ? "On" : "Off"}</span>
          <Switch checked={on} disabled={busy} onCheckedChange={onChange} label="Start with Windows" />
        </>
      }
    />
  )
}
