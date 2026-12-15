// The storage card's categories, in bar order: ids match storage/category_rules.rs.
// One table holds each category's name, icon, LED colour and fact line. No hue sits near the
// action yellow (95) or Surge purple (293): those stay reserved (index.css concept).
import type { Icon } from "@phosphor-icons/react"
import {
  AppWindow,
  Code,
  DotsThreeCircle,
  DownloadSimple,
  FileText,
  FilmStrip,
  GameController,
  Image,
  MusicNotes,
  Stack,
  Trash,
  WindowsLogo,
} from "@phosphor-icons/react"

export type Category = { id: string; label: string; icon: Icon; color: string; blurb: string }

export const CATEGORIES: Category[] = [
  { id: "apps", label: "Apps", icon: AppWindow, color: "oklch(0.7 0.14 255)", blurb: "Installed programs in Program Files." },
  { id: "games", label: "Games", icon: GameController, color: "oklch(0.72 0.15 12)", blurb: "Steam, Epic, Xbox and other game libraries." },
  { id: "documents", label: "Documents", icon: FileText, color: "oklch(0.78 0.11 190)", blurb: "PDFs, Office files, text and spreadsheets." },
  { id: "downloads", label: "Downloads", icon: DownloadSimple, color: "oklch(0.8 0.15 135)", blurb: "Everything in your Downloads folders." },
  { id: "videos", label: "Videos", icon: FilmStrip, color: "oklch(0.7 0.2 338)", blurb: "Video files anywhere on the drive." },
  { id: "photos", label: "Photos", icon: Image, color: "oklch(0.74 0.15 45)", blurb: "Pictures and RAW photos anywhere on the drive." },
  { id: "music", label: "Music", icon: MusicNotes, color: "oklch(0.75 0.15 160)", blurb: "Audio files anywhere on the drive." },
  { id: "developer", label: "Developer", icon: Code, color: "oklch(0.76 0.12 225)", blurb: "node_modules, .git, venvs and package caches." },
  { id: "system", label: "System", icon: WindowsLogo, color: "oklch(0.72 0.01 286)", blurb: "Windows, the page file and restore points." },
  { id: "caches", label: "Caches", icon: Stack, color: "oklch(0.72 0.13 68)", blurb: "Temp files and caches that apps rebuild." },
  { id: "recycleBin", label: "Recycle Bin", icon: Trash, color: "oklch(0.62 0.21 30)", blurb: "Deleted files, kept until the bin is emptied." },
  { id: "other", label: "Other", icon: DotsThreeCircle, color: "oklch(0.5 0.01 286)", blurb: "Files that fit no other category." },
]

export const categoryById = new Map(CATEGORIES.map((k) => [k.id, k]))
