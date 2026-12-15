// What the one action would delete, in place of the legend: each item with what it is, its size
// and a check box. Nothing runs until the yellow button in the advice row is pressed.
import type { Junk } from "@/features/storage/api"
import { bytes } from "@/lib/format"

type Props = { items: Junk[]; ticked: Set<string>; onToggle: (id: string) => void }

export function ClearPreview({ items, ticked, onToggle }: Props) {
  return (
    <ul aria-label="What would be cleared" className="border-t border-border">
      {items.map((j) => (
        <li key={j.id} className="border-b border-border">
          <label className="-mx-3 flex min-h-14 cursor-pointer items-center gap-4 px-3 py-2 transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-accent">
            <input type="checkbox" checked={ticked.has(j.id)} onChange={() => onToggle(j.id)} className="focus-ring size-4 shrink-0 accent-foreground" />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-14 font-semibold">{j.name}</span>
              <span className="block truncate text-14 text-muted-foreground">{j.detail}</span>
            </span>
            <span className="font-mono text-12 tabular-nums text-muted-foreground">{bytes(j.bytes)}</span>
          </label>
        </li>
      ))}
    </ul>
  )
}
