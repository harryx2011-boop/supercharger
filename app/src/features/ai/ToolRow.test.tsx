import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"
import { ToolRow } from "./ToolRow"

describe("ToolRow ask (UI review #9)", () => {
  it("shows the description, the target program and the full arguments before Allow", () => {
    const long = "x".repeat(120)
    const html = renderToStaticMarkup(
      <ToolRow t={{ kind: "tool", callId: "a", tool: "proc_action", args: { pid: 4120, action: "end", note: long }, state: "ask", description: "End, trim or lower a process", target: "chrome.exe" }} onAnswer={() => {}} />,
    )
    expect(html).toContain("End, trim or lower a process")
    expect(html).toContain("chrome.exe")
    expect(html).toContain(long)
  })
})
