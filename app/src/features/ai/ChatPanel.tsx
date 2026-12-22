// The AI tab's chat (AI plan 11e, Q45): streams the answer, shows each tool call with its
// result, asks inline before a Tune tool, and stops on demand. It acts only on what the user sends.
import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { ArrowUp, CaretDown, NotePencil, Stop } from "@phosphor-icons/react"
import { DotBolt } from "@/components/brand/dot-bolt"
import { Button } from "@/components/ui/button"
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { IconButton } from "@/components/ui/icon-button"
import { Panel } from "@/components/ui/panel"
import { Segmented } from "@/components/ui/segmented"
import { Textarea } from "@/components/ui/textarea"
import { call, hasData, inBrowser, useCall } from "@/lib/api/call"
import { cn } from "@/lib/utils"
import { PROVIDERS, sampleModels, sampleTurn, usageLine, type Model, type Provider, type ProviderId } from "./api"
import { chatStore } from "./chatStore"
import { ToolRow } from "./ToolRow"

const ASK = "Why is my PC slow?"

export function ChatPanel({ providers }: { providers: Provider[] | null }) {
  const ready = providers?.filter((p) => p.signedIn) ?? []
  const [picked, setPickedState] = useState<ProviderId | null>(chatStore.provider)
  const setPicked = (id: ProviderId) => setPickedState((chatStore.provider = id))
  const provider = picked ?? ready[0]?.id ?? "claude"
  const current = providers?.find((p) => p.id === provider)
  const models = useCall<Model[]>("ai_models", { provider }, sampleModels)
  const list = hasData(models.res) ? models.res.data : []
  const [chosen, setChosen] = useState<Record<string, string>>({})
  const model = chosen[provider] ?? list[0]?.id ?? ""
  const chat = useSyncExternalStore(chatStore.subscribe, chatStore.get)
  const dispatch = chatStore.dispatch
  const [draft, setDraft] = useState("")
  const end = useRef<HTMLDivElement>(null)
  const busy = chat.jobId !== null
  const signedIn = !!current?.signedIn

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" })
  }, [chat.items])

  async function send(text: string) {
    const t = text.trim()
    if (!t || busy) return
    dispatch({ type: "send", text: t })
    setDraft("")
    if (inBrowser()) {
      const jobId = `sample-${Date.now()}`
      dispatch({ type: "started", jobId, conversationId: "sample" })
      chatStore.setTimers(sampleTurn(jobId).map((event, i) => setTimeout(() => dispatch({ type: "event", event }), 400 * (i + 1))))
      return
    }
    const r = await call<{ jobId: string; conversationId: string }>("ai_send", { provider, model, conversationId: chat.conversationId, text: t })
    if (r.kind === "live") dispatch({ type: "started", ...r.data })
    else dispatch({ type: "failed", message: r.kind === "error" ? r.message.replace(/^Error: /, "") : "The built-in AI is not available yet." })
  }

  function stop() {
    if (!chat.jobId) return
    if (inBrowser()) {
      chatStore.clearTimers()
      return dispatch({ type: "event", event: { jobId: chat.jobId, kind: "done", message: "Stopped." } })
    }
    void call("ai_stop", { jobId: chat.jobId })
  }

  function answer(callId: string, allow: boolean) {
    dispatch({ type: "answered", callId })
    if (chat.jobId && !inBrowser()) void call("ai_tool_answer", { jobId: chat.jobId, callId, allow })
  }

  function pick(id: ProviderId) {
    if (id === provider || busy) return
    setPicked(id)
    dispatch({ type: "reset" })
  }

  const modelLabel = list.find((m) => m.id === model)?.label ?? model

  return (
    <Panel title="Ask Supercharger" className="min-w-0">
      <div className="flex h-[min(68vh,680px)] flex-col">
        <div className="mb-3 flex flex-wrap items-center gap-1">
          <Segmented
            size="sm"
            aria-label="AI provider"
            value={provider}
            onValueChange={(v) => pick(v as ProviderId)}
            options={PROVIDERS.map((p) => ({ value: p.id, label: <><img src={p.mark} alt="" className="size-3.5" />{p.label}</> }))}
          />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="sm" variant="ghost" className="rounded-full" disabled={!list.length}>
                {modelLabel || "Model"} <CaretDown data-icon="inline-end" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuRadioGroup value={model} onValueChange={(v) => setChosen((c) => ({ ...c, [provider]: v }))}>
                {list.map((m) => (
                  <DropdownMenuRadioItem key={m.id} value={m.id}>
                    {m.label}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuContent>
          </DropdownMenu>
          <IconButton label="New chat" icon={<NotePencil />} size="sm" className="ml-auto" disabled={busy || !chat.items.length} onClick={() => dispatch({ type: "reset" })} />
        </div>
        <div className="-mx-2 flex-1 overflow-y-auto px-2" aria-live="polite">
          {chat.items.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-4 text-center">
              <DotBolt size={48} />
              <p className="max-w-sm text-sm text-muted-foreground">
                {signedIn ? "Ask why your PC is slow, what to clean, or to free some RAM. The AI only acts on what you ask here." : "Sign in with your Claude or ChatGPT plan, or add an API key, in Accounts."}
              </p>
              {signedIn && (
                <Button variant="outline" className="rounded-full" disabled={!model} onClick={() => send(ASK)}>
                  {ASK}
                </Button>
              )}
            </div>
          ) : (
            <div className="flex flex-col gap-3 py-1">
              {chat.items.map((it, i) =>
                it.kind === "user" ? (
                  <p key={i} className="max-w-[80%] self-end rounded-2xl bg-muted px-3 py-2 text-sm leading-relaxed whitespace-pre-wrap">
                    {it.text}
                  </p>
                ) : it.kind === "assistant" ? (
                  <p key={i} className="max-w-[92%] text-sm leading-relaxed whitespace-pre-wrap">
                    {it.text.trim()}
                  </p>
                ) : it.kind === "tool" ? (
                  <ToolRow key={it.callId} t={it} onAnswer={(allow) => answer(it.callId, allow)} />
                ) : (
                  <p key={i} className={cn("text-center text-xs", it.error ? "text-destructive" : "text-muted-foreground")}>
                    {it.text}
                  </p>
                ),
              )}
              <div ref={end} />
            </div>
          )}
        </div>
        <form
          className="mt-3 flex flex-col gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            void send(draft)
          }}
        >
          <div className="flex items-end gap-2 rounded-2xl border bg-background/40 p-2 focus-within:ring-2 focus-within:ring-ring/50">
            <Textarea
              aria-label="Message"
              value={draft}
              disabled={!signedIn}
              placeholder={signedIn ? "Ask about your PC" : "Sign in first"}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault()
                  void send(draft)
                }
              }}
              className="max-h-40 min-h-9 flex-1 resize-none border-0 bg-transparent px-1 py-1.5 shadow-none focus-visible:ring-0 dark:bg-transparent"
              rows={1}
            />
            {busy ? (
              <IconButton type="button" label="Stop" icon={<Stop weight="fill" />} variant="secondary" onClick={stop} />
            ) : (
              <IconButton type="submit" label="Send" icon={<ArrowUp />} variant="default" disabled={!signedIn || !draft.trim() || !model} />
            )}
          </div>
          <p className="px-1 text-xs text-muted-foreground">{usageLine(current) ?? "Not signed in"}</p>
        </form>
      </div>
    </Panel>
  )
}
