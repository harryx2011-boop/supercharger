import type * as React from "react"

import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { cn } from "@/lib/utils"

type PanelProps = Omit<React.ComponentProps<typeof Card>, "title"> & {
  title?: React.ReactNode
  description?: React.ReactNode
  /** Controls in the header's right corner. */
  action?: React.ReactNode
  footer?: React.ReactNode
  /** Flush: no inner padding, for lists and tables that run edge to edge. */
  flush?: boolean
}

function Panel({ title, description, action, footer, flush, className, children, ...props }: PanelProps) {
  const header = title || description || action
  return (
    <Card data-slot="panel" className={cn("gap-0 py-0", className)} {...props}>
      {header && (
        <CardHeader className="border-b py-3 [.border-b]:pb-3">
          {title && <CardTitle className="text-sm">{title}</CardTitle>}
          {description && <CardDescription>{description}</CardDescription>}
          {action && <CardAction>{action}</CardAction>}
        </CardHeader>
      )}
      <CardContent className={cn(flush ? "p-0" : "py-4")}>{children}</CardContent>
      {footer && <CardFooter className="border-t py-3 [.border-t]:pt-3">{footer}</CardFooter>}
    </Card>
  )
}

export { Panel }
