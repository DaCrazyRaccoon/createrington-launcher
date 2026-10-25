use serde::{Deserialize, Serialize};

use crate::java::JavaInfo;

const GC_FLAG_START: &str = "-XX:";
const GC_FLAG_END: &str = "GC";
/// Flags whose value is the word after them, so that word is no flag of its own.
const TAKES_A_VALUE: [&str; 9] = [
    "--add-opens",
    "--add-exports",
    "--add-modules",
    "--add-reads",
    "--enable-native-access",
    "--limit-modules",
    "--patch-module",
    "--module-path",
    "-p",
];

/// The garbage collector the game's Java runs with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum GarbageCollector {
    /// Java's own choice, G1 on every Java the game runs on.
    #[default]
    Default,
    /// Generational ZGC, Java 21 and newer.
    Zgc,
    /// Shenandoah, where the Java build ships it.
    Shenandoah,
}

impl GarbageCollector {
    pub const ALL: [Self; 3] = [Self::Default, Self::Zgc, Self::Shenandoah];

    pub(crate) fn flags(self, java: &JavaInfo) -> Vec<String> {
        match self {
            Self::Default => Vec::new(),
            Self::Zgc => {
                let mut flags = vec!["-XX:+UseZGC".to_owned()];
                if java.has_generational_flag() {
                    flags.push("-XX:+ZGenerational".to_owned());
                }
                flags
            }
            Self::Shenandoah => vec!["-XX:+UseShenandoahGC".to_owned()],
        }
    }
}

/// A known set of flags for a modded client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum FlagPreset {
    /// Brucethemoose's client flags: the shared set plus the ones for the collector in use.
    Brucethemoose,
}

impl FlagPreset {
    pub const ALL: [Self; 1] = [Self::Brucethemoose];
    /// The oldest Java the presets were checked on. They are not for Java 8.
    pub const LEAST_JAVA: u32 = 17;

    pub fn name(self) -> &'static str {
        match self {
            Self::Brucethemoose => "Brucethemoose, client",
        }
    }

    /// The flags this preset adds when the game runs on `collector`, before the player's own flags.
    pub fn flags(self, collector: GarbageCollector) -> Vec<String> {
        match self {
            Self::Brucethemoose => {
                let shared = [
                    "-XX:+UnlockExperimentalVMOptions",
                    "-XX:+UnlockDiagnosticVMOptions",
                    "-XX:+AlwaysActAsServerClassMachine",
                    "-XX:+AlwaysPreTouch",
                    "-XX:+DisableExplicitGC",
                    "-XX:+UseNUMA",
                    "-XX:NmethodSweepActivity=1",
                    "-XX:ReservedCodeCacheSize=400M",
                    "-XX:NonNMethodCodeHeapSize=12M",
                    "-XX:ProfiledCodeHeapSize=194M",
                    "-XX:NonProfiledCodeHeapSize=194M",
                    "-XX:-DontCompileHugeMethods",
                    "-XX:MaxNodeLimit=240000",
                    "-XX:NodeLimitFudgeFactor=8000",
                    "-XX:+UseVectorCmov",
                    "-XX:+PerfDisableSharedMem",
                    "-XX:+UseFastUnorderedTimeStamps",
                    "-XX:+UseCriticalJavaThreadPriority",
                    "-XX:ThreadPriorityPolicy=1",
                ];
                let collector: &[&str] = match collector {
                    GarbageCollector::Default => &[
                        "-XX:AllocatePrefetchStyle=3",
                        "-XX:MaxGCPauseMillis=37",
                        "-XX:G1HeapRegionSize=16M",
                        "-XX:G1NewSizePercent=23",
                        "-XX:G1ReservePercent=20",
                        "-XX:SurvivorRatio=32",
                        "-XX:G1MixedGCCountTarget=3",
                        "-XX:G1HeapWastePercent=20",
                        "-XX:InitiatingHeapOccupancyPercent=10",
                        "-XX:G1RSetUpdatingPauseTimePercent=0",
                        "-XX:MaxTenuringThreshold=1",
                        "-XX:G1SATBBufferEnqueueingThresholdPercent=30",
                        "-XX:G1ConcMarkStepDurationMillis=5.0",
                        "-XX:GCTimeRatio=99",
                    ],
                    GarbageCollector::Zgc => &["-XX:AllocatePrefetchStyle=1", "-XX:-ZProactive"],
                    GarbageCollector::Shenandoah => &[
                        "-XX:ShenandoahGCMode=iu",
                        "-XX:ShenandoahGuaranteedGCInterval=1000000",
                        "-XX:AllocatePrefetchStyle=1",
                    ],
                };
                shared
                    .iter()
                    .chain(collector)
                    .map(|flag| (*flag).to_owned())
                    .collect()
            }
        }
    }
}

/// A preset as the window offers it: its name and the flags it adds for the collector in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PresetInfo {
    pub id: FlagPreset,
    pub name: String,
    pub flags: Vec<String>,
}

impl PresetInfo {
    pub(crate) fn of(preset: FlagPreset, collector: GarbageCollector) -> Self {
        Self {
            id: preset,
            name: preset.name().to_owned(),
            flags: preset.flags(collector),
        }
    }
}

/// Why a flag the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct FlagRefused(String);

/// The flags in `text`, split on whitespace. Double quotes keep what they enclose together and are dropped.
pub(crate) fn split_flags(text: &str) -> Vec<String> {
    let mut flags = Vec::new();
    let mut flag = String::new();
    let mut quoted = false;
    let mut had_quotes = false;
    for character in text.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                had_quotes = true;
            }
            space if space.is_whitespace() && !quoted => {
                if !flag.is_empty() || had_quotes {
                    flags.push(std::mem::take(&mut flag));
                }
                had_quotes = false;
            }
            other => flag.push(other),
        }
    }
    if !flag.is_empty() || had_quotes {
        flags.push(flag);
    }
    flags
}

/// Refuses a flag the launcher sets itself, or a word that is no flag.
pub(crate) fn check_flags(flags: &[String]) -> Result<(), FlagRefused> {
    let mut value_next = false;
    for flag in flags {
        let name = flag.split('=').next().unwrap_or(flag);
        let is_value = value_next;
        value_next = TAKES_A_VALUE.contains(&flag.as_str());
        let reason = if is_value {
            continue;
        } else if !flag.starts_with('-') {
            format!("{flag} is not a flag. Flags start with a hyphen.")
        } else if flag.starts_with("-Xmx") || flag.starts_with("-Xms") {
            format!("{flag} sets the memory. The memory slider does that.")
        } else if ["-cp", "-classpath", "--class-path", "-jar"].contains(&name) {
            format!("{flag} names the game's files. The launcher does that.")
        } else if name == "-Djava.library.path" {
            format!("{flag} names the game's native code. The launcher does that.")
        } else if picks_collector(flag) {
            format!("{flag} picks the garbage collector. The row above does that.")
        } else {
            continue;
        };
        return Err(FlagRefused(reason));
    }
    Ok(())
}

fn picks_collector(flag: &str) -> bool {
    let Some(rest) = flag.strip_prefix(GC_FLAG_START) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(['+', '-']) else {
        return false;
    };
    rest.starts_with("Use") && rest.ends_with(GC_FLAG_END)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn java(flags: &[&str]) -> JavaInfo {
        JavaInfo::for_tests("21.0.8", 21, flags)
    }

    #[test]
    fn collector_flags_fit_the_java() {
        let modern = java(&["UseZGC", "ZGenerational", "UseShenandoahGC"]);
        assert_eq!(
            GarbageCollector::Default.flags(&modern),
            Vec::<String>::new()
        );
        assert_eq!(
            GarbageCollector::Zgc.flags(&modern),
            ["-XX:+UseZGC", "-XX:+ZGenerational"]
        );
        assert_eq!(
            GarbageCollector::Shenandoah.flags(&modern),
            ["-XX:+UseShenandoahGC"]
        );

        let newest = java(&["UseZGC"]);
        assert_eq!(GarbageCollector::Zgc.flags(&newest), ["-XX:+UseZGC"]);
    }

    #[test]
    fn preset_adds_the_flags_of_the_collector_in_use() {
        let g1 = FlagPreset::Brucethemoose.flags(GarbageCollector::Default);
        let zgc = FlagPreset::Brucethemoose.flags(GarbageCollector::Zgc);
        assert!(g1.contains(&"-XX:G1NewSizePercent=23".to_owned()));
        assert!(g1.contains(&"-XX:+UnlockExperimentalVMOptions".to_owned()));
        assert!(!g1.iter().any(|flag| flag.contains("ZProactive")));
        assert!(zgc.contains(&"-XX:-ZProactive".to_owned()));
        assert!(!zgc.iter().any(|flag| flag.starts_with("-XX:G1")));
        assert!(!zgc.iter().any(|flag| picks_collector(flag)));
        assert_eq!(
            PresetInfo::of(FlagPreset::Brucethemoose, GarbageCollector::Zgc),
            PresetInfo {
                id: FlagPreset::Brucethemoose,
                name: "Brucethemoose, client".to_owned(),
                flags: zgc,
            }
        );
    }

    #[test]
    fn flags_split_on_whitespace_and_quotes_keep_a_value_together() {
        assert_eq!(split_flags(""), Vec::<String>::new());
        assert_eq!(split_flags("   \n "), Vec::<String>::new());
        assert_eq!(
            split_flags("  -XX:+UseStringDeduplication\n-Dfoo=bar "),
            ["-XX:+UseStringDeduplication", "-Dfoo=bar"]
        );
        assert_eq!(
            split_flags(r#"-Djava.io.tmpdir="C:\My Temp" -Dempty="""#),
            [r"-Djava.io.tmpdir=C:\My Temp", "-Dempty="]
        );
    }

    #[test]
    fn flags_of_the_launcher_are_refused_with_a_reason() {
        let refused = |text: &str| check_flags(&split_flags(text)).unwrap_err().to_string();
        assert_eq!(
            refused("-XX:+UseStringDeduplication -Xmx4G"),
            "-Xmx4G sets the memory. The memory slider does that."
        );
        assert_eq!(
            refused("-Xms2G"),
            "-Xms2G sets the memory. The memory slider does that."
        );
        assert_eq!(
            refused("-cp a.jar"),
            "-cp names the game's files. The launcher does that."
        );
        assert_eq!(
            refused("-jar game.jar"),
            "-jar names the game's files. The launcher does that."
        );
        assert_eq!(
            refused("-Djava.library.path=natives"),
            "-Djava.library.path=natives names the game's native code. The launcher does that."
        );
        assert_eq!(
            refused("-XX:+UseZGC"),
            "-XX:+UseZGC picks the garbage collector. The row above does that."
        );
        assert_eq!(
            refused("-XX:-UseG1GC"),
            "-XX:-UseG1GC picks the garbage collector. The row above does that."
        );
        assert_eq!(
            refused("hello -Dfoo"),
            "hello is not a flag. Flags start with a hyphen."
        );
        assert_eq!(
            refused("--add-opens a/b=c d"),
            "d is not a flag. Flags start with a hyphen."
        );
        check_flags(&split_flags(
            "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false --add-opens java.base/java.lang=ALL-UNNAMED -XX:+DisableExplicitGC",
        ))
        .unwrap();
        check_flags(&[]).unwrap();
    }

    #[test]
    fn collector_and_preset_serialise_for_the_ui() {
        assert_eq!(serde_json::to_value(GarbageCollector::Zgc).unwrap(), "zgc");
        assert_eq!(
            serde_json::to_value(FlagPreset::Brucethemoose).unwrap(),
            "brucethemoose"
        );
        assert_eq!(
            serde_json::from_str::<GarbageCollector>("\"shenandoah\"").unwrap(),
            GarbageCollector::Shenandoah
        );
    }
}
