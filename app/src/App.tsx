// Supercharger app root: icon weight, tooltips provider + the direction A shell (plan Q60).
import { IconContext } from "@phosphor-icons/react"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ApprovalHost } from "@/features/ai/ApprovalHost"
import { Shell } from "./app/Shell"

export default function App() {
  return (
    // Phosphor duotone everywhere (plan Q65); one provider instead of a weight on every icon.
    <IconContext.Provider value={{ weight: "duotone" }}>
      <TooltipProvider>
        <Shell />
        <ApprovalHost />
      </TooltipProvider>
    </IconContext.Provider>
  )
}
