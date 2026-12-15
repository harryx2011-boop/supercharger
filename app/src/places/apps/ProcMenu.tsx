import { useState } from "react"
import { DotsThree } from "@phosphor-icons/react"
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
import { PRIORITIES, type MenuAction, type Target } from "./proc-columns"

type Props = { target: Target; cores: number; onAction: (t: Target, a: MenuAction) => void }

/** The actions of one line, at its right edge: trim, priority, CPU cores, open the folder, end. A group's action runs on each of its processes. */
export function ProcMenu({ target, cores, onAction }: Props) {
  const [coresOpen, setCoresOpen] = useState(false)
  const first = target.pids[0]
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={`Actions for ${target.label}`}
          className="focus-ring press flex size-8 items-center justify-center rounded-sm text-muted-foreground transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-hover-hi hover:text-foreground"
        >
          <DotsThree aria-hidden weight="bold" className="size-5" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-52">
          <DropdownMenuLabel className="truncate">{target.label}</DropdownMenuLabel>
          <DropdownMenuItem onSelect={() => onAction(target, { action: "trim" })}>Trim its memory</DropdownMenuItem>
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>Priority</DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              <DropdownMenuRadioGroup value={first?.priority} onValueChange={(v) => onAction(target, { action: "priority", priority: v as (typeof PRIORITIES)[number]["value"] })}>
                {PRIORITIES.map((p) => (
                  <DropdownMenuRadioItem key={p.value} value={p.value}>
                    {p.label}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuItem onSelect={() => setCoresOpen(true)}>CPU cores…</DropdownMenuItem>
          <DropdownMenuItem onSelect={() => onAction(target, { action: "open_location" })}>Open file location</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" onSelect={() => onAction(target, { action: "end" })}>
            End task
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
