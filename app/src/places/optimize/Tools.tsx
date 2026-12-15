import { RiskFilter } from "@/ui/RiskFilter"
import { SearchField } from "@/ui/SearchField"
import { Switch } from "@/ui/Switch"
import { riskOptions, type RiskPick } from "./filter"

type ToolsProps = {
  /** "Latency tweaks", "tweaks" or "Windows settings": what the search looks through. */
  scope: string
  q: string
  onQ: (q: string) => void
  /** The Risk group and the Expert switch belong to tweaks; the settings tab hides them. */
  tweaks: boolean
  risk: RiskPick
  onRisk: (r: RiskPick) => void
  expert: boolean
  onExpert: (on: boolean) => void
}

/** Search, the Risk group and the Expert switch on one row. */
export function Tools({ scope, q, onQ, tweaks, risk, onRisk, expert, onExpert }: ToolsProps) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-3 pr-3">
      <SearchField value={q} onChange={onQ} placeholder={`Search ${scope}`} aria-label={`Search ${scope}`} />
      {tweaks && (
        <>
          <RiskFilter options={riskOptions(expert)} value={risk} onChange={(id) => onRisk(id as RiskPick)} />
          <div className="ml-auto flex items-center gap-3 text-14">
            <span>Expert tweaks</span>
            <span className={expert ? "w-7 text-foreground" : "w-7 text-muted-foreground"}>{expert ? "On" : "Off"}</span>
            <Switch checked={expert} onCheckedChange={onExpert} label="Expert tweaks" />
          </div>
        </>
      )}
    </div>
  )
}
