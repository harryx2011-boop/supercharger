import { useId, type ReactNode } from "react"

type SectionProps = {
  title: string
  /** The ruled rows. */
  children: ReactNode
}

/** A section heading with its ruled list under it; the heading stands alone, nothing above, beside or below it. */
export function Section({ title, children }: SectionProps) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="flex flex-col gap-3">
      <h2 id={id} className="text-20 font-semibold">
        {title}
      </h2>
      <div className="border-t border-border">{children}</div>
    </section>
  )
}
