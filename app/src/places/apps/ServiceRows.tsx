import { CaretDown } from "@phosphor-icons/react"
import { DropdownMenu, DropdownMenuContent, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { START, TAG, type Change, type Service, type StartType } from "@/features/taskmgr/services"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"

const TYPES = Object.keys(START) as StartType[]
const TONE = { safe: "text-status-ok", caution: "text-status-warn", leave_on: "text-muted-foreground" } as const
const STATE = { running: "Running", stopped: "Stopped", other: "Changing" } as const

type Props = { services: Service[]; busy: string | null; onChange: (s: Service, c: Change) => void }

/** Every service as a ruled row: what it is for, its Safe, Caution or Leave on word, its state, how it starts, and Stop or Start at the right edge. A critical service shows no controls. */
export function ServiceRows({ services, busy, onChange }: Props) {
  return (
    <>
      {services.map((s) => (
        <Row
          key={s.name}
          title={s.display}
          sentence={s.why ?? s.source ?? s.name}
          pending={busy === s.name}
          columns={[
            { width: 80, children: s.tag ? <span className={cn("text-14 font-medium", TONE[s.tag])}>{TAG[s.tag]}</span> : <span className="text-14 text-muted-foreground">Untagged</span> },
            { width: 72, children: <span className="text-14">{STATE[s.state]}</span> },
            {
              width: 156,
              children: s.critical ? (
                <span className="text-14 text-muted-foreground">{START[s.startType]}</span>
              ) : (
                <DropdownMenu>
                  <DropdownMenuTrigger
                    data-service-action="start-type"
                    disabled={busy === s.name}
                    aria-label={`Startup type of ${s.display}: ${START[s.startType]}`}
                    className="focus-ring inline-flex items-center gap-1 rounded-sm text-left text-14 hover:text-foreground disabled:opacity-50"
                  >
                    {START[s.startType]} <CaretDown aria-hidden className="size-3 shrink-0" />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start" className="w-48">
                    <DropdownMenuLabel className="truncate">{s.display} starts</DropdownMenuLabel>
                    <DropdownMenuRadioGroup value={s.startType} onValueChange={(v) => v !== s.startType && onChange(s, { startType: v as StartType })}>
                      {TYPES.map((t) => (
                        <DropdownMenuRadioItem key={t} value={t}>
                          {START[t]}
                        </DropdownMenuRadioItem>
                      ))}
                    </DropdownMenuRadioGroup>
                  </DropdownMenuContent>
                </DropdownMenu>
              ),
            },
          ]}
          control={
            s.critical ? (
              <span className="text-14 text-muted-foreground">Windows needs it</span>
            ) : s.state === "running" ? (
              <Button data-service-action="stop" disabled={busy === s.name} onClick={() => onChange(s, { state: "stopped" })}>
                Stop
              </Button>
            ) : (
              <Button data-service-action="start" disabled={busy === s.name || s.startType === "disabled"} onClick={() => onChange(s, { state: "running" })}>
                Start
              </Button>
            )
          }
        />
      ))}
    </>
  )
}
