import { hasData, useCall } from "@/lib/api/call"
import { sampleStatus, type Status } from "@/features/ai/api"
import { Section } from "@/ui/Section"
import type { PlaceProps } from "../registry"
import { AccountRows } from "./Accounts"
import { Agents } from "./Agents"
import { Chat } from "./Chat"
import { Levels } from "./Levels"

/** AI: the chat on the left; accounts, levels and connected agents as ruled rows on the right. Approval popups live in App, outside any place. */
export default function Place(_: PlaceProps) {
  const status = useCall<Status>("ai_status", {}, sampleStatus)
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_320px] items-start gap-10 px-(--gutter) pt-2 pb-8">
      <Section title="Chat">
        <Chat providers={hasData(status.res) ? status.res.data.providers : null} />
      </Section>
      <div className="flex flex-col gap-10">
        <Section title="Accounts">
          <AccountRows res={status.res} reload={() => void status.reload()} />
        </Section>
        <Levels />
        <Agents />
      </div>
    </div>
  )
}
