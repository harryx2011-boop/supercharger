// Customize tab: live two-way Windows settings. Each switch or select shows what Windows holds
// now; a change shows at once and reverts with the reason if Windows does not keep it.
import { useReducer, useState } from "react"
import { WarningCircle } from "@phosphor-icons/react"
import { SampleMark, Unavailable } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { EmptyState } from "@/components/ui/empty-state"
import { useCall, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import { idle, reduce, restartExplorer, sampleListing, setSetting, type Listing, type Reply, type Setting } from "./customize"
import { CustomizeView } from "./CustomizeView"

function replyOf(r: Res<Reply>): Reply {
  if (r.kind === "live" || r.kind === "sample") return { ...r.data, message: r.data.ok ? r.data.message : failText(r.data.message, "Windows refused the change.") }
  return { ok: false, message: r.kind === "error" ? failText(r.message, "Windows refused the change.") : "Changing settings is not available yet." }
}

function Skeleton() {
  return (
    <div className="flex flex-col gap-3" aria-busy="true" aria-label="Reading your settings">
      {[0, 1, 2].map((i) => (
        <div key={i} className="h-28 animate-pulse rounded-xl bg-muted motion-reduce:animate-none" />
      ))}
    </div>
  )
}

export function CustomizeScreen() {
  const list = useCall<Listing>("settings_list", {}, sampleListing)
  const [ui, dispatch] = useReducer(reduce, idle)
  const [q, setQ] = useState("")
  const [restarting, setRestarting] = useState(false)
  const [restartError, setRestartError] = useState<string>()

  async function change(setting: Setting, state: string) {
    dispatch({ type: "ask", id: setting.id, state })
    const reply = replyOf(await setSetting(setting.id, state))
    await list.reload()
    dispatch({ type: "answer", setting, reply })
  }

  async function restart() {
    setRestarting(true)
    setRestartError(undefined)
    const r = replyOf(await restartExplorer())
    if (r.ok) dispatch({ type: "restarted" })
    else setRestartError(r.message)
    setRestarting(false)
  }

  const res = list.res
  if (!res) return <Skeleton />
  if (res.kind === "unbuilt") return <Unavailable what="the Customize page" />
  if (res.kind === "error")
    return (
      <EmptyState
        icon={<WarningCircle />}
        title="Could not read your settings"
        description={res.message}
        action={<Button variant="outline" className="rounded-full" onClick={() => void list.reload()}>Try again</Button>}
      />
    )
  return (
    <div className="flex flex-col gap-3">
      {res.kind === "sample" && <div><SampleMark res={res} /></div>}
      <CustomizeView listing={res.data} ui={ui} q={q} onQ={setQ} onChange={change} restart={{ busy: restarting, error: restartError, onRestart: restart }} />
    </div>
  )
}
