/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => ({}) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => {} }))

const { default: Place } = await import("./Place")
const { StutterList, StutterDetailView } = await import("./Stutters")
const { BootRows } = await import("./Boot")
const { HeatRows } = await import("./Heat")
const { LeakRows } = await import("./Leaks")
const { ReportRows, EarlierRows } = await import("./Checkup")
const { checkupTarget } = await import("./sectionScroll")
const diag = await import("@/features/diagnose/diag")
const checkup = await import("@/features/checkup/checkup")

const here = fileURLToPath(new URL(".", import.meta.url))
const count = (html: string, text: string) => html.split(text).length - 1
const live = {} as never

describe("Diagnose place", () => {
  it("the sections are Stutters, Slow boot, Heat, Memory leaks and Weekly checkup", () => {
    const html = renderToStaticMarkup(<Place live={live} />)
    expect([...html.matchAll(/<h2[^>]*>([^<]*)<\/h2>/g)].map((m) => m[1])).toEqual(["Stutters", "Slow boot", "Heat", "Memory leaks", "Weekly checkup"])
  })

  it("the place pads itself with the gutter and draws no title, Sample data marker, backdrop or sparkle", () => {
    const html = renderToStaticMarkup(<Place live={live} />)
    expect(html).toContain("px-(--gutter)")
    expect(html).not.toMatch(/<h1|Sample data|backdrop|sparkle/i)
  })

  it("every list shows ruled skeleton rows while it loads", () => {
    expect(count(renderToStaticMarkup(<Place live={live} />), 'aria-label="Loading"')).toBeGreaterThanOrEqual(4)
  })

  it("the old checkup id opens the Weekly checkup section; the others open nothing special", () => {
    expect(checkupTarget("checkup")).toBe("checkup")
    expect(checkupTarget("diagnose")).toBeNull()
    expect(checkupTarget(undefined)).toBeNull()
    expect(renderToStaticMarkup(<Place live={live} section="checkup" />)).toContain('id="checkup"')
  })

  it("no file of the place imports the old SampleMark, StatusPill or the Task Manager's BootBars", () => {
    for (const f of readdirSync(here).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f))) {
      expect(readFileSync(join(here, f), "utf8"), f).not.toMatch(/SampleMark|StatusPill|taskmgr|res-state/)
    }
  })
})

describe("Stutters", () => {
  const rows = diag.sampleStutters()

  it("each stutter is a dated row with its app and kind; the open one is expanded and the others are not", () => {
    const html = renderToStaticMarkup(<StutterList rows={rows} openId={rows[0].id} onOpen={() => {}} />)
    expect(count(html, "<li")).toBe(3)
    expect(html).toContain("Fortnite")
    expect(html).toContain("Frame spike")
    expect(count(html, 'aria-expanded="true"')).toBe(1)
    expect(count(html, 'aria-expanded="false"')).toBe(2)
  })

  it("nothing is open when no id matches", () => {
    expect(count(renderToStaticMarkup(<StutterList rows={rows} openId={null} onOpen={() => {}} />), 'aria-expanded="true"')).toBe(0)
  })

  it("an empty list says Supercharger keeps watching", () => {
    expect(renderToStaticMarkup(<StutterList rows={[]} openId={null} onOpen={() => {}} />)).toContain("No stutters saved.")
  })

  it("the opened stutter reads What happened at HH:MM, lists suspects with their evidence and draws five series", () => {
    const d = diag.sampleStutter("s3")
    const html = renderToStaticMarkup(<StutterDetailView d={d} />)
    expect(html).toContain(diag.whatHappened(d.t))
    expect(html).toContain("MsMpEng (Windows Defender)")
    expect(html).toContain("CPU jumped from 2% to 41% two seconds before")
    expect(html).toContain("Top suspect")
    for (const l of ["CPU %", "Interrupt time %", "Hard faults", "GPU clock MHz", "GPU °C"]) expect(html).toContain(l)
  })

  it("a stutter with no suspects says nothing stood out", () => {
    expect(renderToStaticMarkup(<StutterDetailView d={{ ...diag.sampleStutter("s3"), suspects: [] }} />)).toContain("Nothing stood out in those seconds.")
  })
})

describe("Slow boot", () => {
  it("shows the last boot, the trend in words and each cost with a Turn off for those that have a fix", () => {
    const html = renderToStaticMarkup(<BootRows data={diag.sampleBoot()} onTurnOff={() => {}} />)
    expect(html).toContain("Boots are getting slower.")
    expect(html).toContain("55 s")
    expect(html).toContain("+6.2 s")
    expect(count(html, ">Turn off<")).toBe(4)
    expect(html).toContain("Windows Update")
  })

  it("the boot bars are one labelled figure, not twenty buttons", () => {
    const html = renderToStaticMarkup(<BootRows data={diag.sampleBoot()} onTurnOff={() => {}} />)
    expect(html).toContain('role="img"')
    expect(html).toContain("Boot times")
  })

  it("no boots recorded yet says so", () => {
    expect(renderToStaticMarkup(<BootRows data={{ boots: [], trend: null, items: [] }} onTurnOff={() => {}} />)).toContain("No boots recorded yet.")
  })
})

describe("Heat", () => {
  it("CPU and GPU are rows with the temperature and a state word; the cause and the way to the GPU place follow", () => {
    const html = renderToStaticMarkup(<HeatRows heat={diag.sampleHeat()} onGpu={() => {}} />)
    expect(html).toContain("78 °C")
    expect(html).toContain("83 °C")
    expect(html).toContain("Slowed 42 s")
    expect(html).toContain("Full speed")
    expect(html).toContain("It got too hot")
    expect(html).toContain("Fan curve and power limit")
  })

  it("with no cause there is no advice row and no button", () => {
    const h = { cpu: { pctOfMax: 50, tempC: 40, slowS: 0 }, gpu: { tempC: 45, reasons: [], slowS: 0 } }
    const html = renderToStaticMarkup(<HeatRows heat={h} onGpu={() => {}} />)
    expect(html).not.toContain("Fan curve and power limit")
    expect(html).toContain("Nothing holding it back")
  })
})

describe("Memory leaks", () => {
  it("a leaking app is a row with Restart it; none says no app is leaking", () => {
    const html = renderToStaticMarkup(<LeakRows list={diag.sampleLeaks()} onRestart={() => {}} />)
    expect(html).toContain("Discord has grown")
    expect(html).toContain("Restart it")
    expect(renderToStaticMarkup(<LeakRows list={[]} onRestart={() => {}} />)).toContain("No app is leaking memory.")
  })
})

describe("Weekly checkup", () => {
  const report = checkup.sampleReport("r8")

  it("the report lists the worse items first, each with its change as a word and its fix", () => {
    const html = renderToStaticMarkup(<ReportRows report={report} onFix={() => {}} />)
    expect(html.indexOf("Boot time")).toBeLessThan(html.indexOf("Memory in use when idle"))
    expect(html).toContain("Worse than last week")
    expect(html).toContain("Better than last week")
    expect(html).toContain("55 s")
    expect(html).toContain("was 44 s")
    expect(html).toContain("Open Diagnose")
    expect(html).toContain("Clean up")
    expect(html).toContain("Startup apps")
  })

  it("no fix button is yellow (Run now is the one yellow action of the screen)", () => {
    expect(renderToStaticMarkup(<ReportRows report={report} onFix={() => {}} />)).not.toContain("bg-primary")
  })

  it("earlier checkups are rows with how many got worse and which one is shown", () => {
    const rows = checkup.sampleReports()
    const html = renderToStaticMarkup(<EarlierRows rows={rows} sel={rows[0].id} onPick={() => {}} />)
    expect(html).toContain("4 got worse")
    expect(html).toContain("Nothing got worse")
    expect(html).toContain("Shown above")
  })
})
