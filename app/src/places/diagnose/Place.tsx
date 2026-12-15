import type { PlaceProps } from "../registry"
import { Boot } from "./Boot"
import { Checkup } from "./Checkup"
import { Heat } from "./Heat"
import { Leaks } from "./Leaks"
import { checkupTarget, useSectionScroll } from "./sectionScroll"
import { Stutters } from "./Stutters"

/** Diagnose: why the PC stuttered, started slowly, got hot or leaked memory, then the weekly checkup. The old Checkup tab id opens the last section. */
export default function Place({ live, section }: PlaceProps) {
  useSectionScroll(checkupTarget(section))
  return (
    <div className="flex flex-col gap-10 px-(--gutter) pt-2 pb-8">
      <Stutters />
      <Boot />
      <Heat />
      <Leaks />
      <div id="checkup" className="scroll-mt-4">
        <Checkup live={live} />
      </div>
    </div>
  )
}
