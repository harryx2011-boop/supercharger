// AI tab (plan Q41-Q47, plan 2026-11-09-v0.3): the chat, signed in with Claude or ChatGPT or an
// API key; beside it the sign-ins, the per-area levels (Watch / Clean / Tune) and the coding
// agents that share Supercharger's tools. The AI acts only when the user asks.
import { hasData, useCall } from "@/lib/api/call"
import { Accounts } from "./Accounts"
import { AgentsSetup } from "./AgentsSetup"
import { sampleStatus, type Status } from "./api"
import { ChatPanel } from "./ChatPanel"
import { LevelsEditor } from "./LevelsEditor"

export function AiScreen() {
  const status = useCall<Status>("ai_status", {}, sampleStatus)
  return (
    <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
      <ChatPanel providers={hasData(status.res) ? status.res.data.providers : null} />
      <div className="flex flex-col gap-4">
        <Accounts res={status.res} onChange={() => void status.reload()} />
        <LevelsEditor />
        <AgentsSetup />
      </div>
    </div>
  )
}
