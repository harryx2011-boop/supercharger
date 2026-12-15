import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => ({}) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { ApprovalHost } = await import("./ApprovalHost")

describe("ApprovalHost", () => {
  it("draws nothing while no request waits, and never a blur or sparkle", () => {
    const html = renderToStaticMarkup(<ApprovalHost />)
    expect(html).toBe("")
  })
})
