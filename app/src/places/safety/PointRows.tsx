import type { Entry } from "@/features/safety/safety"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { when } from "./when"

/** The Windows restore points Supercharger made before bigger changes, newest first (the caller sorts). */
export function PointRows({ points }: { points: Entry[] }) {
  if (!points.length) return <Notice kind="empty" message="No restore points yet." />
  return (
    <ol>
      {points.map((p) => (
        <li key={p.id}>
          <Row
            title={<span className="block truncate">{p.title}</span>}
            sentence={<span className="block truncate">{p.detail}</span>}
            columns={[{ width: 160, children: <time className="font-mono tabular text-14 text-muted-foreground">{when(p.t)}</time> }]}
            control={<div className="w-20" />}
          />
        </li>
      ))}
    </ol>
  )
}
