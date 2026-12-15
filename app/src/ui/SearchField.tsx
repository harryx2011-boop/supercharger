import { useRef } from "react"
import { MagnifyingGlass, X } from "@phosphor-icons/react"

type SearchFieldProps = {
  value: string
  onChange: (next: string) => void
  placeholder: string
  "aria-label": string
}

/** What a key does to the text: Escape on a filled field clears it (returns ""); every other key returns null. */
export function searchKey(key: string, value: string): string | null {
  return key === "Escape" && value ? "" : null
}

/** The 280 px search input: a magnifier, a clear button while it holds text, Escape clears. */
export function SearchField({ value, onChange, placeholder, "aria-label": ariaLabel }: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null)
  return (
    <div className="relative w-70 max-w-full shrink-0">
      <MagnifyingGlass aria-hidden className="pointer-events-none absolute top-2.5 left-3 size-4 text-muted-foreground" />
      <input
        ref={input}
        type="search"
        value={value}
        placeholder={placeholder}
        aria-label={ariaLabel}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          const next = searchKey(e.key, value)
          if (next === null) return
          e.preventDefault()
          onChange(next)
        }}
        className="focus-ring h-9 w-full rounded-sm border border-input bg-card pr-9 pl-9 text-14 transition-colors duration-(--dur-fast) ease-(--ease-out) placeholder:text-muted-foreground hover:border-line-hi [&::-webkit-search-cancel-button]:hidden"
      />
      {value && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => {
            onChange("")
            input.current?.focus()
          }}
          className="press focus-ring hit-area absolute top-1.5 right-1.5 flex size-6 items-center justify-center rounded-sm text-muted-foreground hover:text-foreground"
        >
          <X aria-hidden className="size-4" />
        </button>
      )}
    </div>
  )
}
