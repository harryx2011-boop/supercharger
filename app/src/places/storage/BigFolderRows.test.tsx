import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { sampleOverview } from "@/features/storage/api"
import { sampleBig } from "@/features/storage/big"
import { BigFolderRows } from "./BigFolderRows"

const drives = sampleOverview().drives
const render = (folders = sampleBig(), jobs = {}) => renderToStaticMarkup(<BigFolderRows folders={folders} drives={drives} jobs={jobs} onMove={() => {}} onBack={() => {}} />)

describe("big folder rows", () => {
  it("U7: Storage lists big folders with move and move back", () => {
    const html = render()
    expect(html).toContain("Move back")
    expect(html).toMatch(/data-move-to="D:"/)
    expect(html).toContain("Steam library")
  })

  it("U7: a folder whose app is running cannot move until it closes", () => {
    const html = render(sampleBig().map((f) => ({ ...f, running: true, movedFrom: undefined })))
    const buttons = html.match(/<button[^>]*data-move-to="D:"[^>]*>/g) ?? []
    expect(buttons.length).toBeGreaterThan(0)
    expect(buttons.every((b) => b.includes("disabled"))).toBe(true)
    expect(html).toContain("to move this folder")
  })

  it("U7: a move that is running shows its progress and no move button", () => {
    const [steam] = sampleBig()
    const html = render([steam], { [steam.id]: { jobId: "j", kind: "move", files: 1, bytes: 50, totalBytes: 100, path: "", done: false } })
    expect(html).toContain("Moving, 50% done")
    expect(html).not.toContain("data-move-to")
  })

  it("U7: nothing found says so in one line", () => {
    expect(render([])).toContain("No game libraries or model folders found.")
  })
})
