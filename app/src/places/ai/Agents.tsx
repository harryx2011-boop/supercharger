// Connect your agents: adds the Supercharger tools to Claude Code, Codex or Gemini. Every other
// entry in their settings stays, and the old file is backed up first.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { call, useCall } from "@/lib/api/call"
import { CLIENTS, connectAsk, sampleAgents, type AgentSetup, type Client, type Ok } from "@/features/ai/api"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { ConfirmAsk } from "../safety/Confirm"
import { Loaded } from "../safety/Loaded"

type Written = Ok & { configPath?: string; backupPath?: string }
type Notes = Partial<Record<Client, { ok: boolean; text: string }>>

type AgentRowsProps = { rows: AgentSetup[]; busy: Client | null; notes: Notes; onAsk: (r: AgentSetup) => void }

export function AgentRows({ rows, busy, notes, onAsk }: AgentRowsProps) {
  return (
    <>
      {rows.map((r) => {
        const c = CLIENTS[r.client]
        const note = notes[r.client]
        const extra = note?.text ?? r.message
        return (
          <Row
            key={r.client}
            title={
              <span className="flex items-center gap-2">
                <img src={c.mark} alt="" className="size-5 shrink-0" />
                {c.label}
              </span>
            }
            sentence={
              <>
                <span className="block">{r.configured ? "Connected." : r.found ? "Found, not connected." : "Not installed."}</span>
                {r.found && (
                  <span className="block truncate font-mono text-12" title={r.configPath}>
                    {r.configPath}
                  </span>
                )}
                {extra && <span className={cn("block", note && !note.ok && "text-destructive")}>{extra}</span>}
              </>
            }
            control={
              r.found && !r.configured ? (
                <Button disabled={busy !== null} onClick={() => onAsk(r)}>
                  {busy === r.client ? "Connecting…" : "Connect"}
                </Button>
              ) : undefined
            }
          />
        )
      })}
    </>
  )
}

export function Agents() {
  const st = useCall<AgentSetup[]>("agents_setup_status", {}, sampleAgents)
  const [busy, setBusy] = useState<Client | null>(null)
  const [notes, setNotes] = useState<Notes>({})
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
    <Focusable id="setup" className="rounded-lg">
      <Section title="Connect Your Agents">
        <Loaded res={st.res} what="your agents" reload={st.reload} rows={3}>
          {(rows) => <AgentRows rows={rows} busy={busy} notes={notes} onAsk={setAsking} />}
        </Loaded>
        <p className="mt-3 text-14 text-muted-foreground">Your coding agents get Supercharger's tools, within the same levels.</p>
      </Section>
      <ConfirmAsk
        ask={asking && connectAsk(asking)}
        onCancel={() => setAsking(null)}
        onConfirm={() => {
          const r = asking
          setAsking(null)
          if (r) void connect(r.client)
        }}
      />
    </Focusable>
  )
}
