// Sign-in per provider (AI plan 11c, 11d): the plan's own sign-in in the browser, or an API key,
// which keeps working if a vendor blocks the borrowed sign-in. The window only ever learns who is
// signed in, never a token.
import { useState } from "react"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { call, type Res } from "@/lib/api/call"
import { PROVIDERS, type Ok, type Provider, type Status } from "./api"

export function Accounts({ res, onChange }: { res: Res<Status> | null; onChange: () => void }) {
  return (
    <Panel title="Accounts" description="Sign in with your plan, or add an API key." action={<SampleMark res={res} />}>
      <Resolved res={res} what="your AI sign-ins" compact>
        {(s) => (
          <div className="flex flex-col divide-y">
            {PROVIDERS.map((meta) => (
              <Account key={meta.id} meta={meta} p={s.providers.find((x) => x.id === meta.id)} onChange={onChange} />
            ))}
          </div>
        )}
      </Resolved>
    </Panel>
  )
}

const cap = (s: string) => s[0].toUpperCase() + s.slice(1)

function Account({ meta, p, onChange }: { meta: (typeof PROVIDERS)[number]; p?: Provider; onChange: () => void }) {
  const [busy, setBusy] = useState<"in" | "out" | "key" | null>(null)
  const [keyOpen, setKeyOpen] = useState(false)
  const [key, setKey] = useState("")
  const [msg, setMsg] = useState<string | null>(null)
  const free = meta.id === "chatgpt" && p?.via === "subscription" && (p.plan === "free" || p.plan === "unknown")

  async function run(kind: "in" | "out" | "key", name: string, params: Record<string, unknown>) {
    setBusy(kind)
    setMsg(null)
    const r = await call<Ok>(name, params, () => ({ ok: true }))
    setBusy(null)
    if (r.kind === "live" || r.kind === "sample") {
      if (!r.data.ok) setMsg(r.data.message ?? "That did not work.")
      else if (kind === "key") {
        setKey("")
        setKeyOpen(false)
      }
    } else setMsg(r.kind === "error" ? r.message : "Sign-in arrives with the next Supercharger update.")
    onChange()
  }

  const pill = !p?.signedIn ? (
    <StatusPill tone="idle">Not signed in</StatusPill>
  ) : free ? (
    <StatusPill tone="warn">Free plan</StatusPill>
  ) : (
    <StatusPill tone="ok">{p.via === "api_key" ? "API key" : "Signed in"}</StatusPill>
  )

  return (
    <div className="flex flex-col gap-3 py-4 first:pt-0 last:pb-0">
      <div className="flex items-center gap-2">
        <img src={meta.mark} alt="" className="size-5" />
        <span className="text-sm font-medium">{meta.label}</span>
        <span className="ml-auto">{pill}</span>
      </div>
      {p?.signedIn && p.via === "subscription" && (
        <p className="text-xs text-muted-foreground">
          {p.email ?? "Signed in"}
          {p.plan && ` · ${cap(p.plan)} plan`}
        </p>
      )}
      {free && <p className="text-xs text-muted-foreground">A free ChatGPT plan signs in but cannot answer. Use Plus or Pro, or add an API key.</p>}
      <div className="flex flex-wrap gap-2">
        {p?.signedIn ? (
          <Button size="sm" variant="outline" className="rounded-full" disabled={busy !== null} onClick={() => run("out", "ai_sign_out", { provider: meta.id })}>
            {busy === "out" ? "Signing out…" : "Sign out"}
          </Button>
        ) : (
          <Button size="sm" className="rounded-full" disabled={busy !== null} onClick={() => run("in", "ai_sign_in", { provider: meta.id })}>
            {busy === "in" ? "Finish in your browser…" : `Sign in with ${meta.label} (unofficial)`}
          </Button>
        )}
        {p?.via !== "api_key" && !keyOpen && (
          <Button size="sm" variant="ghost" className="rounded-full" onClick={() => setKeyOpen(true)}>
            Use an API key
          </Button>
        )}
      </div>
      {!p?.signedIn && <p className="text-xs text-muted-foreground">Uses your {meta.plans} plan through an unofficial sign-in. An API key always works.</p>}
      {keyOpen && (
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            if (key.trim()) void run("key", "ai_set_key", { provider: meta.id, key })
          }}
        >
          <Input type="password" autoComplete="off" spellCheck={false} aria-label={`${meta.label} API key`} placeholder={meta.keyHint} value={key} onChange={(e) => setKey(e.target.value)} />
          <Button type="submit" size="sm" className="h-8 rounded-full" disabled={!key.trim() || busy !== null}>
            {busy === "key" ? "Checking…" : "Save"}
          </Button>
        </form>
      )}
      {msg && <p className="text-xs text-destructive">{msg}</p>}
    </div>
  )
}
