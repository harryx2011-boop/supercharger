import type * as React from "react"

import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item"
import { cn } from "@/lib/utils"

type ListRowProps = Omit<React.ComponentProps<typeof Item>, "title"> & {
  media?: React.ReactNode
  title: React.ReactNode
  description?: React.ReactNode
  /** Right-aligned quiet text: size, time, count. */
  meta?: React.ReactNode
  actions?: React.ReactNode
  selected?: boolean
}

function ListRow({ media, title, description, meta, actions, selected, className, children, ...props }: ListRowProps) {
  return (
    <Item
      size="sm"
      data-slot="list-row"
      data-selected={selected || undefined}
      className={cn("data-selected:bg-accent data-selected:text-accent-foreground", className)}
      {...props}
    >
      {media && <ItemMedia variant="icon">{media}</ItemMedia>}
      <ItemContent className="min-w-0">
        <ItemTitle className="w-full truncate">{title}</ItemTitle>
        {description && <ItemDescription className="truncate">{description}</ItemDescription>}
        {children}
      </ItemContent>
      {meta && <span className="shrink-0 text-xs text-muted-foreground tabular-nums">{meta}</span>}
      {actions && <ItemActions>{actions}</ItemActions>}
    </Item>
  )
}

export { ListRow }
