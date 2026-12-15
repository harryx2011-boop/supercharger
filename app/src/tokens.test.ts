/// <reference types="node" />
import { existsSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"

const read = (p: string) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), "utf8")
const css = read("./index.css")
const fonts = read("./fonts.css")
const rootBlock = css.slice(css.indexOf(":root {"), css.indexOf("}", css.indexOf(":root {")))

function token(name: string): string | undefined {
  return rootBlock.match(new RegExp(`${name}:\s*([^;]+);`))?.[1].trim()
}

describe("Ledger tokens", () => {
  it("keeps the brand accents", () => {
    expect(token("--primary")).toBe("oklch(0.88 0.18 95)")
    expect(token("--surge")).toBe("oklch(0.62 0.22 293)")
  })

  it("S19: the ground steps, text, lines and status colours are the Ledger set", () => {
    expect(token("--background")).toBe("oklch(0.155 0.004 286)")
    expect(token("--sidebar")).toBe("oklch(0.175 0.004 286)")
    expect(token("--card")).toBe("oklch(0.195 0.005 286)")
    expect(token("--popover")).toBe("oklch(0.21 0.005 286)")
    expect(token("--accent")).toBe("oklch(0.27 0.006 286)")
    expect(token("--foreground")).toBe("oklch(0.95 0.003 286)")
    expect(token("--muted-foreground")).toBe("oklch(0.66 0.01 286)")
    expect(token("--border")).toBe("oklch(1 0 0 / 8%)")
    expect(token("--input")).toBe("oklch(1 0 0 / 12%)")
    expect(token("--status-ok")).toBe("oklch(0.74 0.15 155)")
    expect(token("--status-warn")).toBe("oklch(0.82 0.15 75)")
    expect(token("--destructive")).toBe("oklch(0.68 0.2 25)")
  })

  it("S19: three radii, 4, 10 and 999 px", () => {
    expect(token("--radius-s")).toBe("4px")
    expect(token("--radius-m")).toBe("10px")
    expect(token("--radius-dot")).toBe("999px")
    expect(css).not.toMatch(/calc\(var\(--radius\)\s*\*/)
  })

  it("critic 21: the five extra tokens the comps used, and the layout tokens the shell reads", () => {
    expect(token("--fg-2")).toBe("oklch(0.82 0.005 286)")
    expect(token("--yellow-hi")).toBe("oklch(0.92 0.17 95)")
    expect(token("--hover-hi")).toBe("oklch(0.31 0.007 286)")
    expect(token("--line-hi")).toBe("oklch(1 0 0 / 20%)")
    expect(token("--line-ctl")).toBe("oklch(1 0 0 / 28%)")
    expect(token("--rail-w")).toBe("208px")
    expect(token("--rail-w-icons")).toBe("56px")
    expect(token("--gutter")).toBe("40px")
  })

  it("critic 14: a 40 x 32 hit-area utility exists for small controls", () => {
    expect(css).toMatch(/@utility hit-area/)
  })

  it("S19: one easing curve", () => {
    expect(token("--ease-out")).toBe("cubic-bezier(0.23, 1, 0.32, 1)")
    expect(css).not.toMatch(/--ease-in-out|--ease-drawer/)
    expect([...css.matchAll(/cubic-bezier\(/g)]).toHaveLength(1)
  })

  it("S19: three durations, none above 300 ms (the loading bolt loop is the one exception)", () => {
    expect(token("--dur-press")).toBe("140ms")
    expect(token("--dur-fast")).toBe("180ms")
    expect(token("--dur-enter")).toBe("220ms")
    expect(css).not.toMatch(/--dur-drawer|--stagger/)
    const ui = css.replace(/@media \(prefers-reduced-motion:\s*no-preference\)\s*\{[\s\S]*?\n\}/, "")
    const all = [...ui.matchAll(/(\d+(?:\.\d+)?)(m?s)\b/g)].map((m) => (m[2] === "s" ? Number(m[1]) * 1000 : Number(m[1])))
    for (const d of all.filter((n) => n > 0)) expect(d).toBeLessThanOrEqual(300)
  })

  it("S19: the type rungs 12 to 72", () => {
    for (const n of [12, 14, 16, 20, 28, 36, 44, 56, 72]) expect(css, `--text-${n}`).toMatch(new RegExp(`--text-${n}:\\s*${n}px`))
  })

  it("S19: faces are Archivo and Azeret Mono, bundled from assets/fonts, nothing from the network", () => {
    expect(css).toMatch(/--font-sans:\s*'Archivo'/)
    expect(css).toMatch(/--font-mono:\s*'Azeret Mono'/)
    expect(css).toContain('@import "./fonts.css"')
    expect(fonts).not.toMatch(/url\(\s*["']?http/)
    expect(fonts).not.toMatch(/Switzer|Commit Mono|Supercharger Dot/)
    const urls = [...fonts.matchAll(/url\("\.\/assets\/fonts\/([^"]+)"\)/g)].map((m) => m[1])
    expect(urls.sort()).toEqual(["archivo.woff2", "azeret-mono.woff2"])
    for (const u of urls) expect(existsSync(fileURLToPath(new URL(`./assets/fonts/${u}`, import.meta.url))), u).toBe(true)
    expect(fonts.match(/font-display:\s*swap/g)).toHaveLength(2)
    expect(fonts).toMatch(/font-stretch:\s*75% 125%/)
  })

  it("S19: the licence texts sit next to the fonts", () => {
    for (const f of ["Archivo-OFL.txt", "AzeretMono-OFL.txt"]) {
      expect(existsSync(fileURLToPath(new URL(`./assets/fonts/${f}`, import.meta.url))), f).toBe(true)
    }
  })

  it("S20: under reduced motion the Apply bar slide and the press scale are off", () => {
    const blocks = [...css.matchAll(/@media \(prefers-reduced-motion:\s*reduce\)\s*\{([\s\S]*?)\n\}/g)].map((m) => m[1]).join("\n")
    expect(blocks).toMatch(/\.apply-bar/)
    expect(blocks).toMatch(/\.press:active/)
  })

  it("S22: no backdrop filter and no transition on 'all' or ease-in anywhere in the CSS", () => {
    expect(css).not.toMatch(/backdrop-filter/)
    expect(css).not.toMatch(/transition:\s*all/)
    expect(css).not.toMatch(/ease-in\b(?!-out)/)
  })
})
