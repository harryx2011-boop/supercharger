// Optimize: the tweaks as ruled rows that show their exact change, the Windows settings and the
// tweak history as two more tabs, and one Apply bar for everything that waits. The title, its
// sentence and the "Sample data" marker belong to the shell.
import { review } from "@/features/tweaks/queue"
import { TabsWithCount } from "@/ui/TabsWithCount"
import type { PlaceProps } from "../registry"
import { ALL_TAB, HISTORY_TAB, SETTINGS_TAB } from "./filter"
import { BeforeAfterRows } from "./BeforeAfterRows"
import { HistoryPane } from "./HistoryPane"
import { OptimizeBar } from "./OptimizeBar"
import { ReviewDialog } from "./ReviewDialog"
import { SettingsPane } from "./SettingsPane"
import { Tools } from "./Tools"
import { TweaksPane } from "./TweaksPane"
import { usePlace } from "./usePlace"

export default function Place({ section }: PlaceProps) {
  const {
    list, history, settings, od, apply, tab, tabs, pick, q, setQ, setRiskPick, risk, expert, flipExpert, measure, flipMeasure,
    openId, setOpenId, tweaks, settingList, filters, names, label, seeHistory,
  } = usePlace(section)

  return (
    <div className="px-(--gutter)">
      <TabsWithCount tabs={tabs} value={tab} onChange={pick} label="Optimize" className="flex-wrap gap-y-0" />
      <div className="mt-5 mb-4">
        {tab !== HISTORY_TAB && (
          <Tools
            scope={tab === SETTINGS_TAB ? "Windows settings" : tab === ALL_TAB ? "tweaks" : `${label} tweaks`}
            q={q}
            onQ={setQ}
            tweaks={tab !== SETTINGS_TAB}
            risk={risk}
            onRisk={setRiskPick}
            expert={expert}
            onExpert={flipExpert}
          />
        )}
      </div>
      {tab !== HISTORY_TAB && <BeforeAfterRows state={apply.beforeAfter.state} onClose={apply.beforeAfter.clear} />}

      {tab === HISTORY_TAB ? (
        <HistoryPane
          res={history.res}
          reload={() => void history.reload()}
          names={names}
          busy={apply.busy}
          onUndo={apply.undoOne}
          onUndoAll={() => void apply.undoAll()}
          note={apply.note}
        />
      ) : tab === SETTINGS_TAB ? (
        <SettingsPane
          res={settings.res}
          reload={() => void settings.reload()}
          q={q}
          queue={apply.pending.settings}
          busy={apply.busy}
          onChange={(id, state) => {
            const s = settingList.find((x) => x.id === id)
            if (s) apply.switchSetting(s, state)
          }}
          onClearSearch={() => setQ("")}
          explorerPending={apply.explorerPending}
          explorerBusy={apply.restarting}
          explorerError={apply.explorerFailure}
          onRestartExplorer={() => void apply.restartExplorer()}
        />
      ) : (
        <>
          {apply.note && (
            <p role="status" className="mb-3 text-14 text-fg-2">
              {apply.note}
            </p>
          )}
          <TweaksPane
            res={list.res}
            reload={() => void list.reload()}
            filters={filters}
            tabLabel={label}
            queue={apply.pending.tweaks}
            openId={openId}
            onOpen={setOpenId}
            onSwitch={apply.switchTweak}
            busy={apply.busy}
            od={od}
            onClearSearch={() => setQ("")}
            onClearRisk={() => setRiskPick("any")}
          />
        </>
      )}

      <OptimizeBar
        pending={apply.pending}
        tweaks={tweaks}
        phase={apply.phase}
        measure={measure}
        onMeasure={flipMeasure}
        onDiscard={apply.discard}
        onApply={apply.apply}
        onUndo={apply.undo}
        onHistory={seeHistory}
        onDismiss={apply.dismiss}
        onRestartExplorer={() => void apply.restartExplorer()}
      />
      <ReviewDialog
        open={!!apply.reviewing}
        onOpenChange={(v) => !v && apply.cancelReview()}
        summary={review(apply.reviewing?.tweaks ?? new Map(), tweaks)}
        settings={apply.reviewing?.settings.size ?? 0}
        onConfirm={apply.confirmReview}
      />
    </div>
  )
}
