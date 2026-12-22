// Connect your agents (plan 2026-11-09-v0.3 `agents_setup_status` / `agents_setup_write`): adds
// the Supercharger tools to Claude Code, Codex or Gemini. Every other entry in their settings
// stays, and the old file is backed up first.
import { useState } from "react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { call, useCall } from "@/lib/api/call"
import { CLIENTS, connectAsk, sampleAgents, type AgentSetup, type Client, type Ok } from "./api"

type Written = Ok & { configPath?: string; backupPath?: string }

export function AgentsSetup() {
  const st = useCall<AgentSetup[]>("agents_setup_status", {}, sampleAgents)
  const [busy, setBusy] = useState<Client | null>(null)
  const [notes, setNotes] = useState<Partial<Record<Client, { ok: boolean; text: string }>>>({})
  const [asking, setAsking] = useState<AgentSetup | null>(null)

  async function connect(client: Client) {
    setBusy(client)
    const r = await call<Written>("agents_setup_write", { client }, () => ({ ok: true, backupPath: "settings.json.bak" }))
    setBusy(null)
    const note =
      r.kind === "live" || r.kind === "sample"
        ? r.data.ok
          ? { ok: true, text: r.data.backupPath ? `Connected. The old settings are saved as ${r.data.backupPath}.` : "Connected." }
          : { ok: false, text: r.data.message ?? "Could not connect it." }
        : { ok: false, text: r.kind === "error" ? r.message : "Connecting agents arrives with the next Supercharger update." }
    setNotes((n) => ({ ...n, [client]: note }))
    void st.reload()
  }

  return (
    <Focusable id="setup">
      <Panel title="Connect Your Agents" description="Give your coding agents Supercharger's tools, within the same levels." action={<SampleMark res={st.res} />}>
        <Resolved res={st.res} what="your agents" compact>
          {(rows) => (
            <div className="flex flex-col divide-y">
              {rows.map((r) => {
                const c = CLIENTS[r.client]
                const note = notes[r.client]
                return (
                  <div key={r.client} className="flex flex-col gap-2 py-3 first:pt-0 last:pb-0">
                    <div className="flex items-center gap-2">
                      <img src={c.mark} alt="" className="size-5" />
                      <span className="text-sm font-medium">{c.label}</span>
                      <span className="ml-auto flex items-center gap-2">
                        {r.configured ? (
                          <StatusPill tone="ok">Connected</StatusPill>
                        ) : r.found ? (
                          <Button size="sm" variant="outline" className="rounded-full" disabled={busy !== null} onClick={() => setAsking(r)}>
                            {busy === r.client ? "Connecting…" : "Connect"}
                          </Button>
                        ) : (
                          <StatusPill tone="idle">Not installed</StatusPill>
                        )}
                      </span>
                    </div>
                    {r.found && (
                      <p className="truncate font-mono text-xs text-muted-foreground" title={r.configPath}>
                        {r.configPath}
                      </p>
                    )}
                    {(note || r.message) && <p className={note && !note.ok ? "text-xs text-destructive" : "text-xs text-muted-foreground"}>{note?.text ?? r.message}</p>}
                  </div>
                )
              })}
            </div>
          )}
        </Resolved>
        <ConfirmDialog
          ask={asking && connectAsk(asking)}
          onCancel={() => setAsking(null)}
          onConfirm={() => {
            const r = asking
            setAsking(null)
            if (r) void connect(r.client)
          }}
        />
      </Panel>
    </Focusable>
  )
}
