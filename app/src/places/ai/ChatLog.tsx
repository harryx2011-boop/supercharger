import type { Item, ToolItem } from "@/features/ai/chat"
import { cn } from "@/lib/utils"
import { ToolRow } from "./ToolRow"

type ChatLogProps = { items: Item[]; onAnswer: (callId: string, allow: boolean) => void }

const WRAP = "whitespace-pre-wrap [overflow-wrap:anywhere]"

/** The conversation: Harry's lines in a quiet block, the answer as plain text, each tool call as a ruled row. */
export function ChatLog({ items, onAnswer }: ChatLogProps) {
  // Consecutive tool calls form one ruled list, so the rules are not doubled.
  const blocks: (Item | ToolItem[])[] = []
  for (const it of items) {
    const last = blocks[blocks.length - 1]
    if (it.kind === "tool" && Array.isArray(last)) last.push(it)
    else blocks.push(it.kind === "tool" ? [it] : it)
  }
  return (
    <div className="flex flex-col gap-4 py-1">
      {blocks.map((it, i) =>
        Array.isArray(it) ? (
          <div key={i} className="border-t border-border">
            {it.map((t) => (
              <ToolRow key={t.callId} t={t} onAnswer={(allow) => onAnswer(t.callId, allow)} />
            ))}
          </div>
        ) : it.kind === "user" ? (
          <p key={i} className={cn("max-w-[80%] self-end rounded-lg bg-card px-3 py-2 text-16 leading-relaxed", WRAP)}>
            {it.text}
          </p>
        ) : it.kind === "assistant" ? (
          <p key={i} className={cn("max-w-[92%] text-16 leading-relaxed", WRAP)}>
            {it.text.trim()}
          </p>
        ) : it.kind === "tool" ? null : (
          <p key={i} className={cn("text-14", it.error ? "text-destructive" : "text-muted-foreground", WRAP)}>
            {it.text}
          </p>
        ),
      )}
    </div>
  )
}
