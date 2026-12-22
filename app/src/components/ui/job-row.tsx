// @registry/job-row: one running or finished job (convert, download, render) with progress, status and actions.
// Built on @registry/list-row + @registry/status-pill + shadcn progress.
import type * as React from "react"

import { ListRow } from "@/components/ui/list-row"
import { Progress } from "@/components/ui/progress"
import { StatusPill } from "@/components/ui/status-pill"

type JobState = "queued" | "running" | "done" | "failed" | "paused"

const TONE = { queued: "idle", running: "busy", done: "ok", failed: "error", paused: "warn" } as const
const WORD: Record<JobState, string> = { queued: "Queued", running: "Running", done: "Done", failed: "Failed", paused: "Paused" }

type JobRowProps = Omit<React.ComponentProps<typeof ListRow>, "meta" | "description"> & {
  state: JobState
  /** 0-100 while running. */
  progress?: number
  /** Status text override ("Converting 3 of 8", "ETA 2 min"). */
  detail?: React.ReactNode
  /** Screen-reader name of the progress bar. Required when `title` is not plain text. */
  progressLabel?: string
}

function JobRow({ state, progress, detail, progressLabel, title, actions, ...props }: JobRowProps) {
  const running = state === "running" && progress !== undefined
  return (
    <ListRow
      data-slot="job-row"
      data-state={state}
      title={title}
      meta={<StatusPill tone={TONE[state]}>{detail ?? (running ? `${Math.round(progress)}%` : WORD[state])}</StatusPill>}
      actions={actions}
      {...props}
    >
      {running && <Progress value={progress} aria-label={progressLabel ?? (typeof title === "string" ? `${title} progress` : "Progress")} className="mt-1.5 h-1" />}
    </ListRow>
  )
}

export { JobRow, type JobState }
