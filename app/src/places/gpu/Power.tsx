import { Dial } from "@/components/dial/dial"
import type { Res } from "@/lib/api/call"
import type { Gpu } from "@/lib/live"
import { appliedSummary, type Applied } from "@/features/gpu/tools"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { RowSkeleton } from "@/ui/RowSkeleton"

type AppliedRowProps = { res: Res<Applied> | null; busy: boolean; onReset: () => void }

/** What the card runs now: every difference from stock in one line, with Reset to stock at the right. */
export function AppliedRow({ res, busy, onReset }: AppliedRowProps) {
  if (!res) return <RowSkeleton count={1} />
  if (res.kind === "error") return null
  const s = res.kind === "unbuilt" ? null : appliedSummary(res.data)
  return (
    <Row
      title="On the card now"
      sentence={!s ? "Reading what is applied to the card arrives with the next update." : s.stock ? "Stock settings: nothing changed on the card." : `Applied: ${s.parts.join(", ")}.`}
      control={
        s && (
          <Button disabled={busy || s.stock} onClick={onReset}>
            Reset to stock
          </Button>
        )
      }
    />
  )
}

type PowerDialProps = { gpu: Gpu; power: number | null; onPower: (v: number | null) => void }

/** The power-limit dial with the card's name, what it draws now and its range. */
export function PowerDial({ gpu, power, onPower }: PowerDialProps) {
  const hasLimits = gpu.limitMaxW > gpu.limitMinW
  const now = gpu.limitW ?? gpu.limitDefaultW
  const limit = power ?? now
  return (
    <div className="flex flex-wrap items-center gap-8 border-b border-border px-3 py-6">
      {hasLimits ? (
        <Dial value={limit} onValueChange={(v) => onPower(v === now ? null : v)} min={gpu.limitMinW} max={gpu.limitMaxW} step={5} size={220} label="Power limit" valueText={`${limit} watts`}>
          <div className="flex flex-col items-center">
            <span className="font-mono tabular text-36 font-semibold">{limit} W</span>
            <span className="text-14 text-muted-foreground">Power limit</span>
          </div>
        </Dial>
      ) : (
        <p className="max-w-56 text-14 text-muted-foreground">This GPU does not report a power limit range.</p>
      )}
      <div className="flex min-w-0 flex-col gap-1">
        <p className="text-20 font-semibold [overflow-wrap:anywhere]">{gpu.name}</p>
        <p className="font-mono tabular text-14">
          {Math.round(gpu.tempC)} °C, {Math.round(gpu.watts)} W now
        </p>
        {hasLimits && (
          <p className="font-mono tabular text-14 text-muted-foreground">
            Stock {gpu.limitDefaultW} W, range {gpu.limitMinW} to {gpu.limitMaxW} W
          </p>
        )}
      </div>
    </div>
  )
}

/** The result of the last Apply, as a ruled status line; a failure is an alert. */
export function ApplyResult({ result }: { result: { ok: boolean; text: string } | null }) {
  return result ? <Notice kind={result.ok ? "empty" : "error"} message={result.text} /> : null
}
