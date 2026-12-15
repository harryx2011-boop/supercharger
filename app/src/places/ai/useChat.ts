import { useEffect, useRef, useState, useSyncExternalStore, type UIEvent } from "react"
import { call, hasData, inBrowser, useCall } from "@/lib/api/call"
import { sampleModels, sampleTurn, usageLine, type Model, type Provider, type ProviderId } from "@/features/ai/api"
import { chatStore } from "@/features/ai/chatStore"

export function useChat(providers: Provider[] | null) {
  const ready = providers?.filter((p) => p.signedIn) ?? []
  const [picked, setPickedState] = useState<ProviderId | null>(chatStore.provider)
  const setPicked = (id: ProviderId) => setPickedState((chatStore.provider = id))
  const provider = picked ?? ready[0]?.id ?? "claude"
  const current = providers?.find((p) => p.id === provider)
  const models = useCall<Model[]>("ai_models", { provider }, sampleModels)
  const list = hasData(models.res) ? models.res.data : []
  const [chosen, setChosen] = useState<Record<string, string>>({})
  const model = chosen[provider] ?? list[0]?.id ?? ""
  const chat = useSyncExternalStore(chatStore.subscribe, chatStore.get, chatStore.get)
  const dispatch = chatStore.dispatch
  const [draft, setDraft] = useState("")
  const scroller = useRef<HTMLDivElement>(null)
  const stick = useRef(true)
  const busy = chat.jobId !== null
  const signedIn = !!current?.signedIn

  // Follow the newest line, unless Harry scrolled up to read.
  useEffect(() => {
    const el = scroller.current
    if (el && stick.current) el.scrollTop = el.scrollHeight
  }, [chat.items])

  async function send() {
    const t = draft.trim()
    if (!t || busy) return
    dispatch({ type: "send", text: t })
    setDraft("")
    stick.current = true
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

  function pick(id: string) {
    if (id === provider || busy) return
    setPicked(id as ProviderId)
    dispatch({ type: "reset" })
  }

  function onScroll(e: UIEvent<HTMLDivElement>) {
    const el = e.currentTarget
    stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80
  }

  return {
    provider,
    models: list,
    model,
    modelLabel: list.find((m) => m.id === model)?.label ?? model,
    chooseModel: (v: string) => setChosen((c) => ({ ...c, [provider]: v })),
    items: chat.items,
    busy,
    signedIn,
    offReason: signedIn ? null : providers ? "Sign in first" : "Reading your accounts",
    usage: usageLine(current) ?? "Not signed in",
    draft,
    setDraft,
    scroller,
    onScroll,
    send,
    stop,
    answer,
    pick,
    reset: () => dispatch({ type: "reset" }),
  }
}
