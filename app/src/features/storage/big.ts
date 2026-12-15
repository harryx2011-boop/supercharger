// Big-folder mover (plan 2026-11-09-v0.3, goal 8): game libraries and AI model folders, moved
// through each tool's own setting where one exists, a link otherwise, with a one-click move back.
import { runJob } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import type { Progress } from "./api"

export type BigKind = "steam" | "epic" | "ollama" | "hf" | "lmstudio"
export type BigFolder = { id: string; kind: BigKind; name: string; path: string; bytes: number; how: "setting" | "junction"; running: boolean; movedFrom?: string }
export type MoveProgress = Progress & { totalBytes?: number; ok?: boolean; message?: string }

export const KIND: Record<BigKind, string> = { steam: "Steam library", epic: "Epic Games library", ollama: "Ollama models", hf: "Hugging Face cache", lmstudio: "LM Studio models" }
export const TOOL: Record<BigKind, string> = { steam: "Steam", epic: "the Epic Games Launcher", ollama: "Ollama", hf: "Hugging Face tools", lmstudio: "LM Studio" }

/** A named folder on the other drive (never its root); characters Windows refuses become spaces. */
export const bigTarget = (drive: string, name: string) =>
  `${drive.replace(/\\+$/, "")}\\Supercharger moves\\${name.replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim()}`

export function moveAsk(f: BigFolder, target: string) {
  const how = f.how === "setting" ? `Supercharger moves the files, then points ${TOOL[f.kind]}'s own setting at the new place.` : `Supercharger moves the files and leaves a link at the old place, so ${TOOL[f.kind]} still finds them.`
  return { title: `Move ${f.name} (${bytes(f.bytes)}) to ${target}?`, body: `${how} Move back puts it where it was, and the move is listed on the Safety page.`, confirm: "Move" }
}

export const moveBackAsk = (f: BigFolder) => ({ title: `Move ${f.name} back to ${f.movedFrom}?`, body: `Supercharger moves the files back and puts ${TOOL[f.kind]} back the way it was.`, confirm: "Move back" })

const GB = 1024 ** 3
const frames = (total: number) => (jobId: string): MoveProgress[] =>
  Array.from({ length: 10 }, (_, i) => ({ jobId, kind: "move", files: (i + 1) * 340, bytes: ((i + 1) / 10) * total, totalBytes: total, path: "", done: i === 9, ok: i === 9 ? true : undefined, message: i === 9 ? "Sample: nothing moved on your PC." : undefined }))

export const bigMove = (id: string, target: string, on: (p: MoveProgress) => void, total = 40 * GB) => runJob<MoveProgress>("storage_big_move", { id, target }, "storage-progress", on, frames(total))
export const bigMoveBack = (id: string, on: (p: MoveProgress) => void, total = 40 * GB) => runJob<MoveProgress>("storage_big_move_back", { id }, "storage-progress", on, frames(total))

export const sampleBig = (): BigFolder[] => [
  { id: "steam-c", kind: "steam", name: "Steam library", path: "C:\\Program Files (x86)\\Steam\\steamapps", bytes: 412 * GB, how: "setting", running: false },
  { id: "ollama", kind: "ollama", name: "Ollama models", path: "D:\\Supercharger moves\\Ollama models", bytes: 61 * GB, how: "setting", running: false, movedFrom: "C:\\Users\\Harry\\.ollama\\models" },
  { id: "hf", kind: "hf", name: "Hugging Face cache", path: "C:\\Users\\Harry\\.cache\\huggingface", bytes: 38 * GB, how: "setting", running: false },
  { id: "lmstudio", kind: "lmstudio", name: "LM Studio models", path: "C:\\Users\\Harry\\.lmstudio\\models", bytes: 22 * GB, how: "junction", running: false },
  { id: "epic", kind: "epic", name: "Fortnite", path: "C:\\Program Files\\Epic Games\\Fortnite", bytes: 96 * GB, how: "setting", running: true },
]
