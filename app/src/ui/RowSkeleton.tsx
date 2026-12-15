type RowSkeletonProps = {
  /** How many ruled rows to draw; five by default. */
  count?: number
}

/** Loading state for a ruled list: row-height rows with two grey bars each, no text. The pulse only runs when motion is allowed. */
export function RowSkeleton({ count = 5 }: RowSkeletonProps) {
  return (
    <div role="status" aria-label="Loading" aria-busy="true">
      {Array.from({ length: count }, (_, i) => (
        <div
          key={i}
          data-skeleton-row
          className="flex min-h-18 flex-col justify-center gap-2 border-b border-border px-3 py-2.5 motion-safe:animate-pulse"
        >
          <div className="h-4 w-48 rounded-sm bg-muted" />
          <div className="h-3.5 w-80 max-w-full rounded-sm bg-muted" />
        </div>
      ))}
    </div>
  )
}
