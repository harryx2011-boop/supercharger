// The chat: streams the answer, shows each tool call with its result, asks inline before a Tune tool,
// and stops on demand. It acts only on what Harry sends. The conversation lives in chatStore so a
// place switch does not lose it.
import { CaretDown } from "@phosphor-icons/react"
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { PROVIDERS, type Provider } from "@/features/ai/api"
import { Button } from "@/ui/Button"
import { RiskFilter } from "@/ui/RiskFilter"
import { ChatLog } from "./ChatLog"
import { Composer } from "./Composer"
import { useChat } from "./useChat"

const PROVIDER_OPTIONS = PROVIDERS.map((p) => ({ id: p.id, label: p.label }))

export function Chat({ providers }: { providers: Provider[] | null }) {
  const {
    provider, models, model, modelLabel, chooseModel, items, busy, signedIn, offReason, usage,
    draft, setDraft, scroller, onScroll, send, stop, answer, pick, reset,
  } = useChat(providers)

  return (
    <div className="flex h-[min(70vh,720px)] min-h-96 flex-col">
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <RiskFilter label="AI provider" options={PROVIDER_OPTIONS} value={provider} onChange={pick} />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button disabled={!models.length}>
              {modelLabel || "Model"} <CaretDown />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuRadioGroup value={model} onValueChange={chooseModel}>
              {models.map((m) => (
                <DropdownMenuRadioItem key={m.id} value={m.id}>
                  {m.label}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>
        <Button variant="text" className="ml-auto" disabled={busy || !items.length} onClick={reset}>
          New chat
        </Button>
      </div>
      <div
        ref={scroller}
        aria-live="polite"
        onScroll={onScroll}
        className="scroll-thin min-h-0 flex-1 overflow-y-auto border-t border-border pt-3"
      >
        {items.length === 0 ? (
          <p className="max-w-[52ch] text-16 text-fg-2">
            {signedIn ? "Ask why your PC is slow, what to clean, or to free some RAM. The AI only acts on what you ask here." : "Sign in with your Claude or ChatGPT plan, or add an API key, in Accounts."}
          </p>
        ) : (
          <ChatLog items={items} onAnswer={answer} />
        )}
      </div>
      <Composer
        draft={draft}
        onDraft={setDraft}
        onSend={() => void send()}
        onStop={stop}
        busy={busy}
        offReason={offReason}
        canSend={signedIn && !!draft.trim() && !!model}
        usage={usage}
      />
    </div>
  )
}
