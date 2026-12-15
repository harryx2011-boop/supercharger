import { Row } from "@/ui/Row"
import { Range } from "./Range"

const signed = (v: number) => (v > 0 ? `+${v}` : `${v}`)

type OffsetProps = { title: string; sentence: string; value: number | null; min: number; max: number; onChange: (v: number) => void }

function Offset({ title, sentence, value, min, max, onChange }: OffsetProps) {
  return (
    <Row
      title={title}
      sentence={sentence}
      pending={value !== null}
      columns={[{ width: 110, children: <span className="font-mono tabular text-14">{value === null ? "Unchanged" : `${signed(value)} MHz`}</span> }]}
      control={<Range className="w-56" label={`${title} offset`} value={value ?? 0} min={min} max={max} step={15} onChange={onChange} />}
    />
  )
}

type ClocksRowsProps = { core: number | null; mem: number | null; onCore: (v: number) => void; onMem: (v: number) => void }

/** Core and memory clock offsets; ranges sit on the 15 MHz grid through 0. Untouched is not sent. */
export function ClocksRows({ core, mem, onCore, onMem }: ClocksRowsProps) {
  return (
    <>
      <Offset title="Core clock" sentence="Raises or lowers the core clock in 15 MHz steps, from -990 to +990 MHz." value={core} min={-990} max={990} onChange={onCore} />
      <Offset title="Memory clock" sentence="Raises or lowers the memory clock in 15 MHz steps, from -1995 to +6000 MHz." value={mem} min={-1995} max={6000} onChange={onMem} />
    </>
  )
}
