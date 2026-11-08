use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::settings::LastView;

/// What the window shows when the launcher opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum StartPage {
    /// The Library or the modpack that was open when the launcher closed.
    #[default]
    LastOpened,
    Library,
}

impl StartPage {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether the fades and slides of the window play: as the system asks, always reduced, or always played.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ReduceMotion {
    #[default]
    System,
    On,
    Off,
}

impl ReduceMotion {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The colours of the window: dark, pure black for OLED screens, light, or as the system is set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Dark,
    Oled,
    Light,
    System,
}

impl Theme {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The size of the window's text and controls in percent, a step of the range a player can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct InterfaceScale(u32);

impl InterfaceScale {
    /// The scale a launcher starts with.
    pub const DEFAULT: u32 = 100;
    /// The smallest scale a player can choose.
    pub const LEAST: u32 = 80;
    /// The largest scale a player can choose.
    pub const MOST: u32 = 150;
    /// The steps between the scales a player can choose.
    pub const STEP: u32 = 10;

    /// The scale within the range and on a step nearest to `wanted`.
    pub fn nearest(wanted: f64) -> Self {
        if !wanted.is_finite() {
            return Self::default();
        }
        let step = f64::from(Self::STEP);
        let stepped = (wanted / step).round() * step;
        Self(stepped.clamp(f64::from(Self::LEAST), f64::from(Self::MOST)) as u32)
    }

    pub fn percent(self) -> u32 {
        self.0
    }

    /// The zoom of the window's page, 1 at 100 percent.
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    pub(crate) fn is_default(&self) -> bool {
        self.0 == Self::DEFAULT
    }
}

impl Default for InterfaceScale {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

impl<'de> Deserialize<'de> for InterfaceScale {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = Value::deserialize(deserializer)?;
        Ok(stored.as_f64().map_or_else(Self::default, Self::nearest))
    }
}

/// The Interface scale setting as the window shows it: the scale in effect and the range and step it can be moved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InterfaceScaleSetting {
    pub percent: u32,
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

impl From<InterfaceScale> for InterfaceScaleSetting {
    fn from(scale: InterfaceScale) -> Self {
        Self {
            percent: scale.percent(),
            min: InterfaceScale::LEAST,
            max: InterfaceScale::MOST,
            step: InterfaceScale::STEP,
        }
    }
}

/// What the window opens on: the view of the last run, and whether the Library is in front of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    pub last: LastView,
    pub library: bool,
}

impl Opening {
    pub(crate) fn of(last: LastView, page: StartPage) -> Self {
        let library = page == StartPage::Library || last == LastView::Library;
        Self { last, library }
    }
}

/// A stored value this launcher reads, or the default when it cannot read it, so a value of a newer launcher leaves the other settings alone.
pub(crate) fn readable<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let stored = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(stored).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_is_moved_onto_the_nearest_step_within_the_range() {
        for (wanted, percent) in [
            (100.0, 100),
            (114.0, 110),
            (115.0, 120),
            (50.0, 80),
            (400.0, 150),
            (f64::NAN, 100),
        ] {
            assert_eq!(
                InterfaceScale::nearest(wanted).percent(),
                percent,
                "{wanted}"
            );
        }
        assert!((InterfaceScale::nearest(120.0).factor() - 1.2).abs() < f64::EPSILON);
    }

    #[test]
    fn the_library_start_page_opens_on_the_library_and_keeps_the_last_modpack() {
        let modpack = LastView::Instance {
            id: "a1b2".parse().unwrap(),
        };
        assert_eq!(
            Opening::of(modpack.clone(), StartPage::LastOpened),
            Opening {
                last: modpack.clone(),
                library: false
            }
        );
        assert_eq!(
            Opening::of(modpack.clone(), StartPage::Library),
            Opening {
                last: modpack,
                library: true
            }
        );
        assert!(Opening::of(LastView::Library, StartPage::LastOpened).library);
    }
}
