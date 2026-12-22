// @registry/search-field: a search input with an icon, a clear button and an optional shortcut hint.
// Built on shadcn input-group + kbd.
import * as React from "react"
import { MagnifyingGlass as SearchIcon, X as XIcon } from "@phosphor-icons/react"

import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { Kbd } from "@/components/ui/kbd"
import { cn } from "@/lib/utils"

type SearchFieldProps = Omit<React.ComponentProps<typeof InputGroupInput>, "value" | "onChange" | "type"> & {
  value: string
  onValueChange: (value: string) => void
  /** Shown while empty, e.g. "Ctrl K". */
  shortcut?: string
}

// forwardRef so a caller's ref reaches the input on React 18 as well as 19.
const SearchField = React.forwardRef<HTMLInputElement, SearchFieldProps>(function SearchField(
  { value, onValueChange, shortcut, placeholder = "Search", className, onKeyDown, ...props },
  outerRef,
) {
  const ref = React.useRef<HTMLInputElement>(null)
  // Share the input with a caller's ref as well as our own (the clear button refocuses through ours).
  React.useImperativeHandle(outerRef, () => ref.current as HTMLInputElement, [])
  return (
    <InputGroup data-slot="search-field" className={cn("rounded-full", className)}>
      <InputGroupAddon>
        <SearchIcon aria-hidden />
      </InputGroupAddon>
      <InputGroupInput
        ref={ref}
        type="search"
        value={value}
        onChange={e => onValueChange(e.target.value)}
        onKeyDown={e => {
          onKeyDown?.(e)
          if (!e.defaultPrevented && e.key === "Escape" && value) {
            e.preventDefault()
            onValueChange("")
          }
        }}
        placeholder={placeholder}
        aria-label={placeholder}
        className="[&::-webkit-search-cancel-button]:hidden"
        {...props}
      />
      <InputGroupAddon align="inline-end">
        {value ? (
          <InputGroupButton
            size="icon-xs"
            aria-label="Clear search"
            className="rounded-full"
            onClick={() => {
              onValueChange("")
              ref.current?.focus()
            }}
          >
            <XIcon />
          </InputGroupButton>
        ) : (
          shortcut && <Kbd>{shortcut}</Kbd>
        )}
      </InputGroupAddon>
    </InputGroup>
  )
})

export { SearchField }
