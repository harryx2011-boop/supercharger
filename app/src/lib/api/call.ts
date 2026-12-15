// One way to reach a contract command (plan 2026-11-07-lively, Contract). In a plain browser
// every call answers with sample data, marked "sample"; in the app window a command the
// backend has not built yet answers "unbuilt", so screens show a calm "not available yet".
import { useCallback, useEffect, useState } from "react"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { appHidden } from "../visibility"

export type Res<T> =
  | { kind: "live"; data: T }
  | { kind: "sample"; data: T }
  | { kind: "unbuilt"; name: string }
  | { kind: "error"; message: string }

export const isUnbuilt = (e: unknown) => /not built yet/i.test(String(e))
export const hasData = <T,>(r: Res<T> | null): r is { kind: "live" | "sample"; data: T } => !!r && (r.kind === "live" || r.kind === "sample")
export const inBrowser = () => !isTauri()

/** Calls `name` with `params`. The stubs take one `args` value and the typed bodies take named
 *  parameters, so the params go both ways; Tauri ignores keys a command does not name. */
export async function call<T>(name: string, params: Record<string, unknown> = {}, sample?: () => T): Promise<Res<T>> {
  if (!isTauri()) return sample ? { kind: "sample", data: sample() } : { kind: "error", message: "Works in the Supercharger window." }
  try {
    return { kind: "live", data: await invoke<T>(name, { ...params, args: params }) }
  } catch (e) {
    return isUnbuilt(e) ? { kind: "unbuilt", name } : { kind: "error", message: String(e) }
  }
}

/** A command's reply as state, re-read every `pollMs` when given. `reload` reads it again now. */
export function useCall<T>(name: string, params: Record<string, unknown>, sample: () => T, pollMs?: number) {
  const [res, setRes] = useState<Res<T> | null>(null)
  const key = JSON.stringify(params)
  const reload = useCallback(async () => {
    const r = await call<T>(name, JSON.parse(key), sample)
    setRes(r)
    return r
    // `sample` is a module-level function per caller; the key covers the params.
  }, [name, key]) // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    let alive = true
    let id: ReturnType<typeof setInterval> | undefined
    const run = () =>
      void call<T>(name, JSON.parse(key), sample).then((r) => {
        if (!alive) return
        setRes(r)
        // An unbuilt command will not change this session: stop polling it.
        if (r.kind === "unbuilt") clearInterval(id)
      })
    run()
    if (pollMs) id = setInterval(() => !appHidden() && run(), pollMs)
    return () => {
      alive = false
      clearInterval(id)
    }
  }, [name, key, pollMs]) // eslint-disable-line react-hooks/exhaustive-deps
  return { res, reload }
}

export type JobEvent = { jobId: string; done?: boolean }
export type JobStart = { ok: true; jobId: string; sample: boolean; stop: () => void } | { ok: false; res: Res<never> }

/** Starts a long job (`{jobId}` reply) and streams its events to `onEvent` until one says done.
 *  In a browser it plays `sampleFrames` instead, one every `ms`. `stop` ends the stream. */
export async function runJob<E extends JobEvent>(
  name: string,
  params: Record<string, unknown>,
  event: string,
  onEvent: (e: E) => void,
  sampleFrames: (jobId: string) => E[],
  ms = 350,
): Promise<JobStart> {
  if (!isTauri()) {
    const jobId = `sample-${Date.now()}`
    const frames = sampleFrames(jobId)
    let i = 0
    const id = setInterval(() => (i < frames.length ? onEvent(frames[i++]) : clearInterval(id)), ms)
    return { ok: true, jobId, sample: true, stop: () => clearInterval(id) }
  }
  // Listen before starting so no early event is missed; filter by job id once it is known.
  let jobId = ""
  const early: E[] = []
  const un = await listen<E>(event, (ev) => {
    if (!jobId) return void early.push(ev.payload)
    if (ev.payload.jobId !== jobId) return
    onEvent(ev.payload)
    if (ev.payload.done) un()
  })
  const r = await call<{ jobId: string }>(name, params)
  if (r.kind !== "live") {
    un()
    return { ok: false, res: r as Res<never> }
  }
  jobId = r.data.jobId
  early.filter((e) => e.jobId === jobId).forEach(onEvent)
  return { ok: true, jobId, sample: false, stop: un }
}
