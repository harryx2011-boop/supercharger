/** The row to focus for an arrow, Home or End key in the rail; null when the key is not the rail's (Enter stays with the button). */
export function railTarget(key: string, index: number, count: number): number | null {
  if (count <= 0) return null
  switch (key) {
    case "ArrowDown":
      return index < 0 ? 0 : (index + 1) % count
    case "ArrowUp":
      return index < 0 ? count - 1 : (index - 1 + count) % count
    case "Home":
      return 0
    case "End":
      return count - 1
    default:
      return null
  }
}
