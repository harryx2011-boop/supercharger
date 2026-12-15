import { Button } from "@/ui/Button"

type ComposerProps = {
  draft: string
  onDraft: (v: string) => void
  onSend: () => void
  onStop: () => void
  busy: boolean
  /** Why the box is off, or null when Harry can type. */
  offReason: string | null
  canSend: boolean
  /** The line under the box: which credential is live and the plan use last seen. */
  usage: string
}

/** The message box with Send (the one yellow button) or Stop. Enter sends, Shift+Enter starts a new line. */
export function Composer({ draft, onDraft, onSend, onStop, busy, offReason, canSend, usage }: ComposerProps) {
  return (
    <form
      className="mt-3 flex flex-col gap-2"
      onSubmit={(e) => {
        e.preventDefault()
        onSend()
      }}
    >
      <div className="flex items-end gap-2">
        <textarea
          aria-label="Message"
          rows={1}
          value={draft}
          disabled={offReason !== null}
          placeholder={offReason ?? "Ask about your PC"}
          onChange={(e) => onDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault()
              onSend()
            }
          }}
          className="focus-ring scroll-thin max-h-40 min-h-9 flex-1 resize-none rounded-sm border border-line-ctl bg-transparent px-3 py-1.5 text-16 text-foreground [field-sizing:content] placeholder:text-muted-foreground disabled:opacity-50"
        />
        {busy ? (
          <Button onClick={onStop}>Stop</Button>
        ) : (
          <Button type="submit" variant="action" disabled={!canSend}>
            Send
          </Button>
        )}
      </div>
      <p className="text-14 text-muted-foreground">{usage}</p>
    </form>
  )
}
