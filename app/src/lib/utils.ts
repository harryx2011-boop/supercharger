import { clsx, type ClassValue } from "clsx"
import { extendTailwindMerge } from "tailwind-merge"

/** The type rungs of `index.css` (`--text-12` to `--text-72`): sizes, so a text colour must not replace them. */
const TYPE_RUNGS = ["12", "14", "16", "20", "28", "36", "44", "56", "72"]

const twMerge = extendTailwindMerge({
  extend: { classGroups: { "font-size": [{ text: TYPE_RUNGS }] } },
})

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
