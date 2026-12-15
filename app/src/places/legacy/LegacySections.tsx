import { useState, type ComponentType } from "react"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import type { Live } from "../registry"

export type LegacySection = {
  /** The old tab id this screen used to live under. */
  id: string
  label: string
  screen: ComponentType<{ live: Live }>
}

type LegacySectionsProps = { sections: LegacySection[]; live: Live; section?: string }

/** Mounts the old screens inside a new place until the place is rebuilt; two or more screens get a tab each. */
export function LegacySections({ sections, live, section }: LegacySectionsProps) {
  const [open, setOpen] = useState(sections.some((s) => s.id === section) ? section! : sections[0].id)
  const body = "mx-auto flex max-w-7xl flex-col gap-6 px-(--gutter) pt-2 pb-8"
  if (sections.length === 1) {
    const Screen = sections[0].screen
    return (
      <div className={body}>
        <Screen live={live} />
      </div>
    )
  }
  return (
    <Tabs value={open} onValueChange={setOpen} className={body}>
      <TabsList variant="line" className="self-start">
        {sections.map((s) => (
          <TabsTrigger key={s.id} value={s.id}>
            {s.label}
          </TabsTrigger>
        ))}
      </TabsList>
      {sections.map((s) => (
        <TabsContent key={s.id} value={s.id}>
          <s.screen live={live} />
        </TabsContent>
      ))}
    </Tabs>
  )
}
