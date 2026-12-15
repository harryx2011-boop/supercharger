//! optimizerDuck's release optimization keys (v2.29.0): the values a History record's `OptimizationKey` can hold.
//! Abstract bases (`DebugOptimization`, `GpuRegistryOptimization`) and debug-build-only classes are not record keys.

pub const RELEASE_KEYS: &[&str] = &[
    "DisableRecall", "DisableClickToDo",
    "DisablePreinstalledApps", "ConfigureServices",
    "AmdDisableUlps", "AmdDisablePowerGating", "AmdDisableVideoClockGating", "AmdDisableAspm",
    "NvidiaDisableDynamicPstate", "NvidiaDisableAsyncPstates", "IntelDisableAsyncFlips", "IntelDisableAdaptiveVsync",
    "DisableBackgroundApps", "ConsolidateServiceHosts", "ProcessPriority", "OptimizeMultimediaScheduler",
    "KeyboardLatencyOptimization", "DisableAccessibilityKeyboardHotkeys", "LiftWebDavFileSizeLimit",
    "DisableHibernateAndFastStartup", "DisableUSBPowerSaving", "InstallOptimizerDuckPowerPlan", "DisablePowerSaving",
    "DisableTelemetry", "DisableErrorReporting", "DisableAdvertisingAndSuggestions", "DisableNewsAndInterests",
    "HideMeetNowButton", "DisableActivityHistory", "DisableLocationAndSensors", "DisableAutoLogger", "DisableCortana",
    "DisableCopilot", "DisableContentDeliveryManager", "DisableFindMyDevice", "DisableDeliveryOptimization",
    "SpeedUpExplorerAndMenus", "DisableVisualEffects", "DisableStartMenuWebSearch", "DisableStartRecommended",
    "DisableSettings365Ads", "MaximizeUpdatePauseLimit",
];

pub fn is_release_key(k: &str) -> bool {
    RELEASE_KEYS.contains(&k)
}
