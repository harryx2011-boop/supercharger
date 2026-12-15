// Sign-in per provider: the plan's own sign-in in the browser, or an API key, which keeps working
// if a vendor blocks the borrowed sign-in. The window only ever learns who is signed in, never a token.
import { useReducer, useRef, useState } from "react"
import { call, type Res } from "@/lib/api/call"
import { PROVIDERS, type Ok, type Provider, type Status } from "@/features/ai/api"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Loaded } from "../safety/Loaded"
import { cancelSignIn, initialSignIn, signInReducer, signInView, startSignIn, type SignInState } from "./signIn"

type Meta = (typeof PROVIDERS)[number]
const cap = (s: string) => s[0].toUpperCase() + s.slice(1)

/** The sentence under a provider name: its state as a word first, then who and which plan. */
export function accountLine(meta: Meta, p: Provider | undefined) {
  if (!p?.signedIn) return `Not signed in. Use an API key, or sign in with your ${meta.plans} plan (unofficial sign-in).`
  if (p.via === "api_key") return "Using your API key."
  const free = meta.id === "chatgpt" && (p.plan === "free" || p.plan === "unknown")
  const who = `${p.email ?? "your account"}${p.plan ? `, ${cap(p.plan)} plan` : ""}`
  return free ? `Free plan, ${who}. A free ChatGPT plan signs in but cannot answer. Use Plus or Pro, or add an API key.` : `Signed in as ${who} with the unofficial sign-in. An API key always works.`
}

/** `start` is the sign-in state the row opens in (a row mounted while a sign-in is already waiting). */
export function AccountRow({ meta, p, onChange, start = initialSignIn }: { meta: Meta; p?: Provider; onChange: () => void; start?: SignInState }) {
  const [si, dispatch] = useReducer(signInReducer, start)
  const latest = useRef(si)
  latest.current = si
  const [busy, setBusy] = useState<"out" | "key" | null>(null)
  const [keyOpen, setKeyOpen] = useState(false)
  const [key, setKey] = useState("")
  const [msg, setMsg] = useState<string | null>(null)
  const view = signInView(si)

  async function signIn() {
    const seq = latest.current.seq + 1
    setMsg(null)
    dispatch({ type: "start", seq })
    const r = await startSignIn(meta.id)
    if (r.kind === "live" || r.kind === "sample") dispatch({ type: "reply", seq, ok: r.data.ok, message: r.data.message })
    else dispatch({ type: "reply", seq, ok: false, message: r.kind === "error" ? r.message : "Sign-in arrives with the next Supercharger update." })
    onChange()
  }

  async function cancel() {
    dispatch({ type: "cancel" })
    await cancelSignIn(meta.id)
  }

  async function run(kind: "out" | "key", name: string, params: Record<string, unknown>) {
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

  const error = view.error ?? msg
  // The API key is the default path; subscription sign-in borrows Claude Code's client, so it is
  // marked unofficial (audit supercharge-security-9).
  const control = p?.signedIn ? (
    <Button disabled={busy !== null} onClick={() => run("out", "ai_sign_out", { provider: meta.id })}>
      {busy === "out" ? "Signing out…" : "Sign out"}
    </Button>
  ) : view.showCancel ? (
    <Button onClick={cancel}>Cancel</Button>
  ) : (
    <Button variant="text" disabled={busy !== null} onClick={signIn}>
      Sign in (unofficial)
    </Button>
  )

  return (
    <Row
      title={
        <span className="flex items-center gap-2">
          <img src={meta.mark} alt="" className="size-5 shrink-0" />
          {meta.label}
        </span>
      }
      sentence={
        <>
          <span className="block [overflow-wrap:anywhere]">{view.status ?? accountLine(meta, p)}</span>
          {error && (
            <span role="alert" className="mt-1 block text-destructive [overflow-wrap:anywhere]">
              {error}
            </span>
          )}
          <span className="mt-2 flex flex-wrap items-center gap-2">
            {control}
            {p?.via !== "api_key" && !keyOpen && !view.showCancel && (
              <Button onClick={() => setKeyOpen(true)}>
                Use an API key
              </Button>
            )}
          </span>
          {keyOpen && (
            <form
              className="mt-2 flex gap-2"
              onSubmit={(e) => {
                e.preventDefault()
                if (key.trim()) void run("key", "ai_set_key", { provider: meta.id, key })
              }}
            >
              <input
                type="password"
                autoComplete="off"
                spellCheck={false}
                aria-label={`${meta.label} API key`}
                placeholder={meta.keyHint}
                value={key}
                onChange={(e) => setKey(e.target.value)}
                className="focus-ring h-9 min-w-0 flex-1 rounded-sm border border-line-ctl bg-transparent px-3 text-14 text-foreground placeholder:text-muted-foreground"
              />
              <Button type="submit" disabled={!key.trim() || busy !== null}>
                {busy === "key" ? "Checking…" : "Save"}
              </Button>
            </form>
          )}
        </>
      }
    />
  )
}

export function AccountRows({ res, reload }: { res: Res<Status> | null; reload: () => void }) {
  return (
    <Loaded res={res} what="your AI sign-ins" reload={reload} rows={2}>
      {(s) => (
        <>
          {PROVIDERS.map((meta) => (
            <AccountRow key={meta.id} meta={meta} p={s.providers.find((x) => x.id === meta.id)} onChange={reload} />
          ))}
        </>
      )}
    </Loaded>
  )
}
