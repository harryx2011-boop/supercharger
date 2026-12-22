// Diagnose tab (plan 2026-11-09-v0.3, goals 2-5): why the PC was slow when the user was not looking.
// Stutters first with "What happened at HH:MM", then slow boot beside heat, then leaks.
import { BootPanel } from "./BootPanel"
import { HeatPanel } from "./HeatPanel"
import { LeaksPanel } from "./LeaksPanel"
import { StutterPanel } from "./StutterPanel"

export function DiagnoseScreen() {
  return (
    <div className="flex flex-col gap-6">
      <StutterPanel />
      <div className="grid items-start gap-6 xl:grid-cols-[3fr_2fr]">
        <BootPanel />
        <div className="flex flex-col gap-6">
          <HeatPanel />
          <LeaksPanel />
        </div>
      </div>
    </div>
  )
}
