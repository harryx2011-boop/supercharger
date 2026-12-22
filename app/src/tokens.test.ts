/// <reference types="node" />
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const css = readFileSync(fileURLToPath(new URL("./index.css", import.meta.url)), "utf8");
const rootBlock = css.slice(css.indexOf(":root {"), css.indexOf("}", css.indexOf(":root {")));

function token(name: string): string | undefined {
  const m = rootBlock.match(new RegExp(`${name}:\\s*([^;]+);`));
  return m?.[1].trim();
}

describe("Faceplate tokens (v0.5 B3)", () => {
  it("keeps the brand accents", () => {
    expect(token("--primary")).toBe("oklch(0.88 0.18 95)");
    expect(token("--surge")).toBe("oklch(0.62 0.22 293)");
  });

  it("defines the LED, rack and motion tokens", () => {
    for (const name of [
      "--led-off", "--led-dim", "--led-on", "--led-sm", "--led-md", "--led-lg",
      "--rack-rule", "--ease-out", "--ease-in-out", "--ease-drawer",
      "--dur-press", "--dur-fast", "--dur-drawer", "--dur-enter", "--stagger",
    ]) {
      expect(token(name), name).toBeDefined();
    }
  });

  it("keeps every motion duration at 300 ms or less", () => {
    const durations = [...rootBlock.matchAll(/--(?:dur-[a-z]+|stagger):\s*(\d+)ms/g)].map((m) => Number(m[1]));
    expect(durations.length).toBeGreaterThanOrEqual(5);
    for (const d of durations) expect(d).toBeLessThanOrEqual(300);
  });

  it("maps Geist Mono into the theme", () => {
    expect(css).toMatch(/--font-mono:\s*'Geist Mono Variable'/);
    expect(css).toContain('@import "@fontsource-variable/geist-mono"');
  });

  it("stops movement under reduced motion", () => {
    expect(css).toMatch(/prefers-reduced-motion:\s*reduce/);
  });
});
