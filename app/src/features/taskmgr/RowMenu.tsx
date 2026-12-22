// A Task Manager row's actions (plan Q77): end task, priority, CPU cores, trim memory, open the
// file location. A group's action runs on each of its processes. shadcn dropdown-menu.
import { useState, type ReactNode } from "react"
import { Broom, Cpu, FolderOpen, Gauge, XCircle } from "@phosphor-icons/react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { CoresDialog } from "./CoresDialog"
import type { Priority, Proc } from "./procs"

export type Target = { label: string; pids: Proc[] }
export type MenuAction = { action: "end" | "trim" | "open_location" } | { action: "priority"; priority: Priority } | { action: "affinity"; affinity: number }

const PRIORITIES: { value: Priority; label: string }[] = [
  { value: "high", label: "High" },
  { value: "above_normal", label: "Above normal" },
  { value: "normal", label: "Normal" },
  { value: "below_normal", label: "Below normal" },
  { value: "idle", label: "Low" },
]

export function RowMenu({ target, cores, onAction, children }: { target: Target; cores: number; onAction: (t: Target, a: MenuAction) => void; children: ReactNode }) {
  const [coresOpen, setCoresOpen] = useState(false)
  const first = target.pids[0]
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>{children}</DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-52">
          <DropdownMenuLabel className="truncate">{target.label}</DropdownMenuLabel>
          <DropdownMenuItem onSelect={() => onAction(target, { action: "trim" })}>
            <Broom /> Trim its memory
          </DropdownMenuItem>
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Gauge /> Priority
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              <DropdownMenuRadioGroup value={first?.priority} onValueChange={(v) => onAction(target, { action: "priority", priority: v as Priority })}>
                {PRIORITIES.map((p) => (
                  <DropdownMenuRadioItem key={p.value} value={p.value}>
                    {p.label}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuItem onSelect={() => setCoresOpen(true)}>
            <Cpu /> CPU cores…
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => onAction(target, { action: "open_location" })}>
            <FolderOpen /> Open file location
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" onSelect={() => onAction(target, { action: "end" })}>
            <XCircle /> End task
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <CoresDialog
        open={coresOpen}
        onOpenChange={setCoresOpen}
        label={target.label}
        cores={cores}
        mask={first?.affinityMask ?? 0}
        onApply={(affinity) => onAction(target, { action: "affinity", affinity })}
      />
    </>
  )
}
