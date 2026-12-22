// The services table: state, startup type and the Safe / Caution / Leave on tag with its reason
// in words. Critical services show no controls. shadcn table + dropdown-menu.
import { CaretDown, Play, Stop } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { DropdownMenu, DropdownMenuContent, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { StatusPill } from "@/components/ui/status-pill"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { START, TAG, type Change, type Service, type StartType, type Tag } from "./services"

const TONE: Record<Tag, "ok" | "warn" | "idle"> = { safe: "ok", caution: "warn", leave_on: "idle" }
const TYPES = Object.keys(START) as StartType[]

type Props = { services: Service[]; busy: string | null; onChange: (s: Service, c: Change) => void }

export function ServicesTable({ services, busy, onChange }: Props) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>Service</TableHead>
          <TableHead>Tag</TableHead>
          <TableHead>State</TableHead>
          <TableHead>Starts</TableHead>
          <TableHead className="w-24" />
        </TableRow>
      </TableHeader>
      <TableBody>
        {services.map((s) => (
          <TableRow key={s.name}>
            <TableCell className="max-w-96 whitespace-normal">
              <span className="block truncate font-medium">{s.display}</span>
              <span className="block truncate text-xs text-muted-foreground">{s.why ?? s.name}</span>
            </TableCell>
            <TableCell>{s.tag ? <StatusPill tone={TONE[s.tag]} live={false}>{TAG[s.tag]}</StatusPill> : <span className="text-muted-foreground">—</span>}</TableCell>
            <TableCell className="text-sm">{s.state === "running" ? "Running" : s.state === "stopped" ? "Stopped" : "Changing"}</TableCell>
            <TableCell>
              {s.critical ? (
                <span className="text-sm text-muted-foreground">{START[s.startType]}</span>
              ) : (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="ghost" size="sm" className="rounded-full" data-service-action="start-type" disabled={busy === s.name}>
                      {START[s.startType]} <CaretDown />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start" className="w-48">
                    <DropdownMenuLabel className="truncate">{s.display} starts</DropdownMenuLabel>
                    <DropdownMenuRadioGroup value={s.startType} onValueChange={(v) => v !== s.startType && onChange(s, { startType: v as StartType })}>
                      {TYPES.map((t) => (
                        <DropdownMenuRadioItem key={t} value={t}>{START[t]}</DropdownMenuRadioItem>
                      ))}
                    </DropdownMenuRadioGroup>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            </TableCell>
            <TableCell className="text-right">
              {s.critical ? (
                <span className="text-xs text-muted-foreground">Windows needs it</span>
              ) : s.state === "running" ? (
                <Button variant="outline" size="sm" className="rounded-full" data-service-action="stop" disabled={busy === s.name} onClick={() => onChange(s, { state: "stopped" })}>
                  <Stop /> Stop
                </Button>
              ) : (
                <Button variant="outline" size="sm" className="rounded-full" data-service-action="start" disabled={busy === s.name || s.startType === "disabled"} onClick={() => onChange(s, { state: "running" })}>
                  <Play /> Start
                </Button>
              )}
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
