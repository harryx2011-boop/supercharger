// Storage (spec "Storage"): the drive card on top, three lists under it. One scan of the drive
// feeds the card and the biggest folders; it starts when the place opens and is kept (scanStore),
// so coming back does not walk the drive again. The title, sentence and sample marker are the shell's.
import { useEffect, useState, useSyncExternalStore, type ReactNode } from "react"
import { sampleOverview, type Overview } from "@/features/storage/api"
import { scanStore } from "@/features/storage/scanStore"
import { fallbackCategories } from "@/features/storage/storageCard"
import { useCall } from "@/lib/api/call"
import { useNav } from "@/lib/nav"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { TabsWithCount } from "@/ui/TabsWithCount"
import type { PlaceProps } from "../registry"
import { DupesTab } from "./DupesTab"
import { FoldersTab } from "./FoldersTab"
import { MoveTab } from "./MoveTab"
import { StorageCard } from "./StorageCard"

const TABS = [
  { id: "folders", label: "Biggest folders" },
  { id: "dupes", label: "Duplicates" },
  { id: "move", label: "Move to another drive" },
]

const Page = ({ children }: { children: ReactNode }) => <div className="flex flex-col gap-6 px-(--gutter) pt-2 pb-8">{children}</div>

export default function Place(_props: PlaceProps) {
  const ov = useCall<Overview>("storage_overview", {}, sampleOverview)
  const nav = useNav()
  const [mount, setMount] = useState<string | null>(null)
  const [tab, setTab] = useState(nav.focus === "big" ? "move" : "folders")
  const drives = ov.res && (ov.res.kind === "live" || ov.res.kind === "sample") ? ov.res.data.drives.filter((d) => d.totalBytes > 0) : []
  const drive = drives.find((d) => d.mount === mount) ?? drives[0]
  const scan = useSyncExternalStore(scanStore.subscribe, () => scanStore.get(drive?.mount ?? ""))

  useEffect(() => {
    if (drive && scan.phase === "idle") void scanStore.start(drive.mount)
  }, [drive?.mount, scan.phase]) // eslint-disable-line react-hooks/exhaustive-deps

  // A finished scan changes what is free and what the junk list holds: read both again.
  useEffect(() => {
    if (scan.phase === "done") void ov.reload()
  }, [scan.result]) // eslint-disable-line react-hooks/exhaustive-deps

  if (!ov.res)
    return (
      <Page>
        <RowSkeleton count={4} />
      </Page>
    )
  if (ov.res.kind === "error" || ov.res.kind === "unbuilt")
    return (
      <Page>
        <Notice kind="error" message={ov.res.kind === "error" ? ov.res.message : "Storage is not available yet."} action={{ label: "Retry", onClick: () => void ov.reload() }} />
      </Page>
    )
  if (!drive)
    return (
      <Page>
        <Notice kind="empty" message="No drives found." />
      </Page>
    )

  const scanning = scan.phase === "scanning"
  const junk = ov.res.data.junk
  const categories = scanning ? (scan.progress?.partial?.categories ?? []) : (scan.result?.categories ?? fallbackCategories(drive, junk))
  const rescan = () => void scanStore.start(drive.mount)

  return (
    <Page>
      {drives.length > 1 && (
        <div>
          <RiskFilter label="Drive" options={drives.map((d) => ({ id: d.mount, label: d.mount }))} value={drive.mount} onChange={setMount} />
        </div>
      )}
      <StorageCard
        key={drive.mount}
        drive={drive}
        junk={junk}
        categories={categories}
        scanning={scanning}
        path={scan.progress?.path ?? ""}
        scanError={scan.phase === "error" ? (scan.message ?? "The scan could not run.") : null}
        resetKey={scan.result}
        onRescan={rescan}
        onCancel={() => void scanStore.cancel(drive.mount)}
      />
      <div className="flex flex-col gap-4">
        <TabsWithCount tabs={TABS} value={tab} onChange={setTab} label="Storage tools" />
        <div role="tabpanel" aria-label={TABS.find((t) => t.id === tab)?.label}>
          {tab === "folders" && <FoldersTab scan={scan} onRescan={rescan} />}
          {tab === "dupes" && <DupesTab root={drive.mount} />}
          {tab === "move" && <MoveTab drives={drives} />}
        </div>
      </div>
    </Page>
  )
}
