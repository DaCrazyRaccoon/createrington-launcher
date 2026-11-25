use serde::Serialize;

const STEP_MB: u64 = 1024;
const MIN_MB: u64 = 2 * STEP_MB;
const DEFAULT_FLOOR_MB: u64 = 4 * STEP_MB;
const DEFAULT_CEILING_MB: u64 = 8 * STEP_MB;

/// The memory the game may use, in megabytes: the launcher's setting, the instance's own when it has one, and the range the player can choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct MemorySettings {
    pub launcher_mb: u64,
    pub custom_mb: Option<u64>,
    pub min_mb: u64,
    pub max_mb: u64,
    pub step_mb: u64,
}

impl MemorySettings {
    /// What the game of this instance starts with: its own setting, else the launcher's.
    pub(crate) fn in_effect_mb(&self) -> u64 {
        self.custom_mb.unwrap_or(self.launcher_mb)
    }
}

/// `launcher` and `custom` are what the player set, `total_mb` the memory of the machine. Without a choice the launcher's setting is half of the machine, at least 4 GB and at most 8 GB.
pub(crate) fn settings(
    launcher: Option<u64>,
    custom: Option<u64>,
    total_mb: Option<u64>,
) -> MemorySettings {
    let whole = |mb: u64| mb / STEP_MB * STEP_MB;
    let max_mb = total_mb.map_or(DEFAULT_CEILING_MB, whole).max(MIN_MB);
    let default_mb = total_mb
        .map_or(DEFAULT_FLOOR_MB, |total| whole(total / 2))
        .clamp(DEFAULT_FLOOR_MB, DEFAULT_CEILING_MB);
    let within = |mb: u64| whole(mb).clamp(MIN_MB, max_mb);
    MemorySettings {
        launcher_mb: within(launcher.unwrap_or(default_mb)),
        custom_mb: custom.map(within),
        min_mb: MIN_MB,
        max_mb,
        step_mb: STEP_MB,
    }
}

#[cfg(windows)]
pub(crate) async fn total_memory_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    // SAFETY: MEMORYSTATUSEX is plain data, all zeroes is a valid value for it.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: the pointer is to a live MEMORYSTATUSEX whose dwLength is set, as the call requires.
    let answered = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    answered.then_some(status.ullTotalPhys / (1024 * 1024))
}

#[cfg(not(windows))]
pub(crate) async fn total_memory_mb() -> Option<u64> {
    let info = tokio::fs::read_to_string("/proc/meminfo").await.ok()?;
    let line = info.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes / 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024;

    #[test]
    fn default_is_half_of_the_machine_between_4_and_8_gb() {
        let launcher = |total| settings(None, None, total).launcher_mb;
        assert_eq!(launcher(Some(16 * GB)), 8 * GB);
        assert_eq!(launcher(Some(64 * GB)), 8 * GB);
        assert_eq!(launcher(Some(12 * GB)), 6 * GB);
        assert_eq!(launcher(Some(8 * GB)), 4 * GB);
        assert_eq!(launcher(Some(16 * GB - 300)), 7 * GB);
        assert_eq!(launcher(None), 4 * GB);
    }

    #[test]
    fn small_machine_never_gets_more_than_it_has() {
        let small = settings(None, Some(8 * GB), Some(3 * GB));
        assert_eq!(small.max_mb, 3 * GB);
        assert_eq!(small.launcher_mb, 3 * GB);
        assert_eq!(small.custom_mb, Some(3 * GB));
    }

    #[test]
    fn choice_of_the_player_is_kept_within_the_machine_in_whole_gigabytes() {
        let machine = Some(16 * GB);
        let launcher = |chosen| settings(Some(chosen), None, machine).launcher_mb;
        let custom = |chosen| settings(None, Some(chosen), machine).custom_mb;
        assert_eq!(launcher(12 * GB), 12 * GB);
        assert_eq!(launcher(6 * GB + 500), 6 * GB);
        assert_eq!(launcher(64 * GB), 16 * GB);
        assert_eq!(launcher(100), 2 * GB);
        assert_eq!(custom(6 * GB + 500), Some(6 * GB));
        assert_eq!(custom(64 * GB), Some(16 * GB));
        assert_eq!(
            settings(Some(12 * GB), Some(4 * GB), machine),
            MemorySettings {
                launcher_mb: 12 * GB,
                custom_mb: Some(4 * GB),
                min_mb: 2 * GB,
                max_mb: 16 * GB,
                step_mb: GB
            }
        );
    }

    #[test]
    fn own_setting_of_an_instance_wins_over_the_launchers() {
        let machine = Some(16 * GB);
        assert_eq!(settings(Some(6 * GB), None, machine).in_effect_mb(), 6 * GB);
        assert_eq!(
            settings(Some(6 * GB), Some(10 * GB), machine).in_effect_mb(),
            10 * GB
        );
    }

    #[tokio::test]
    async fn this_machine_reports_its_memory() {
        assert!(total_memory_mb().await.is_some_and(|total| total > 256));
    }

    #[test]
    fn settings_serialise_for_the_ui() {
        let json = serde_json::to_string(&settings(Some(4 * GB), None, Some(8 * GB))).unwrap();
        assert_eq!(
            json,
            r#"{"launcherMb":4096,"customMb":null,"minMb":2048,"maxMb":8192,"stepMb":1024}"#
        );
    }
}
