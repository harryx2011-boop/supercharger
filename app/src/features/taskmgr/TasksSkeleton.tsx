// Placeholder rows while the task list is read: a full listing takes several seconds.
export function TasksSkeleton() {
  return (
    <div aria-busy="true" aria-label="Reading scheduled tasks" className="flex flex-col gap-3 px-5 py-4">
      {Array.from({ length: 6 }, (_, i) => (
        <div key={i} className="h-8 animate-pulse rounded-lg bg-muted motion-reduce:animate-none" />
      ))}
    </div>
  )
}
