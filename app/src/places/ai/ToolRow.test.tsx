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

describe("ToolRow state words", () => {
  const html = (state: "running" | "ask" | "uac" | "done" | "failed") =>
    renderToStaticMarkup(<ToolRow t={{ kind: "tool", callId: "a", tool: "culprits", args: {}, state }} onAnswer={() => {}} />)

  it("the state is a word first, never colour alone", () => {
    expect(html("running")).toContain("Running")
    expect(html("ask")).toContain("Needs your answer")
    expect(html("uac")).toContain("Waiting for Windows")
    expect(html("done")).toContain("Done")
    expect(html("failed")).toContain("Failed")
  })

  it("only an inline ask has Allow; a Windows wait has Deny alone", () => {
    expect(html("ask")).toContain(">Allow<")
    expect(html("uac")).not.toContain(">Allow<")
    expect(html("uac")).toContain(">Deny<")
    expect(html("done")).not.toContain(">Deny<")
  })
})
