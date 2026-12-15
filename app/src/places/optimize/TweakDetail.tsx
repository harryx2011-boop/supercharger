import { openUrl } from "@tauri-apps/plugin-opener"
import { inBrowser } from "@/lib/api/call"
import type { Tweak } from "@/features/tweaks/queue"
import { sourceLabel, stepLines, undoSentence } from "./detail"

type TweakDetailProps = {
  t: Tweak
  /** optimizerDuck set this tweak. */
  odSet: boolean
}

const open = (url: string) => (inBrowser() ? void window.open(url, "_blank", "noopener") : void openUrl(url))

/** What an open row shows: every value it changes, what turning it off does, and where it comes from. */
export function TweakDetail({ t, odSet }: TweakDetailProps) {
  const lines = stepLines(t.steps)
  return (
    <div className="flex max-w-2xl flex-col gap-3">
      {lines.length > 0 ? (
        <div className="scroll-thin overflow-x-auto rounded-lg border border-border bg-background px-4 py-3 font-mono text-14 leading-relaxed" data-steps>
          {lines.map((l, i) =>
            l.type === "target" ? (
              <div key={i} className="break-all text-muted-foreground">
                {l.text}
              </div>
            ) : (
              <div key={i} className="break-all">
                <span className="text-foreground">{l.name}</span> <span className="text-muted-foreground tabular-nums">{l.from}</span>
                <span aria-label="becomes"> → </span>
                <span className="text-foreground tabular-nums">{l.to}</span>
              </div>
            ),
          )}
        </div>
      ) : (
        <p className="text-14 text-muted-foreground">This build did not send the steps for this tweak.</p>
      )}
      <p className="text-14 text-fg-2">{undoSentence(t)}</p>
      <p className="text-14 text-muted-foreground">
        {t.evidence === "proven" ? "Proven" : "Unproven"}
        {odSet && ", set by optimizerDuck"}
        {t.source && (
          <>
            {". From "}
            <a
              href={t.source}
              onClick={(e) => {
                e.preventDefault()
                open(t.source)
              }}
              className="focus-ring text-foreground underline underline-offset-2 hover:text-primary"
            >
              {sourceLabel(t.source)}
            </a>
          </>
        )}
        .
      </p>
    </div>
  )
}
