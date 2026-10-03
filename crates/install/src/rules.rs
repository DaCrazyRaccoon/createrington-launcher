use serde::Deserialize;

/// One rule of Mojang's metadata that says where a library or an argument applies.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Rule {
    action: Action,
    #[serde(default)]
    os: Option<Os>,
    #[serde(default)]
    features: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
struct Os {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arch: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

impl Rule {
    fn applies(&self) -> bool {
        if self.features.is_some() {
            return false;
        }
        self.os.as_ref().is_none_or(|os| {
            os.version.is_none()
                && os.name.as_deref().is_none_or(|name| name == os_name())
                && os.arch.as_deref().is_none_or(|arch| arch == arch_name())
        })
    }
}

/// Without rules everything is allowed. With rules the last one that applies decides, and nothing is allowed until one does. A rule for a feature or for a version of the operating system never applies: nothing reads those yet.
pub(crate) fn allowed(rules: Option<&[Rule]>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    rules
        .iter()
        .rfind(|rule| rule.applies())
        .is_some_and(|rule| rule.action == Action::Allow)
}

pub(crate) fn os_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        _ => "linux",
    }
}

fn arch_name() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x64",
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    pub(crate) fn other_os() -> &'static str {
        if os_name() == "osx" {
            "linux"
        } else {
            "osx"
        }
    }

    fn rules(value: serde_json::Value) -> Vec<Rule> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn no_rules_allow_everything() {
        assert!(allowed(None));
        assert!(!allowed(Some(&[])));
    }

    #[test]
    fn rule_for_an_operating_system_only_applies_there() {
        let here = rules(json!([{"action": "allow", "os": {"name": os_name()}}]));
        let elsewhere = rules(json!([{"action": "allow", "os": {"name": other_os()}}]));
        assert!(allowed(Some(&here)));
        assert!(!allowed(Some(&elsewhere)));
    }

    #[test]
    fn last_rule_that_applies_decides() {
        let all_but_here = rules(json!([
            {"action": "allow"},
            {"action": "disallow", "os": {"name": os_name()}},
        ]));
        let all_but_elsewhere = rules(json!([
            {"action": "allow"},
            {"action": "disallow", "os": {"name": other_os()}},
        ]));
        assert!(!allowed(Some(&all_but_here)));
        assert!(allowed(Some(&all_but_elsewhere)));
    }

    #[test]
    fn rule_for_another_processor_a_feature_or_a_system_version_does_not_apply() {
        let other_arch = if arch_name() == "x86" { "x64" } else { "x86" };
        let processor = rules(json!([{"action": "allow", "os": {"arch": other_arch}}]));
        let feature = rules(json!([{"action": "allow", "features": {"is_demo_user": true}}]));
        let system =
            rules(json!([{"action": "allow", "os": {"name": os_name(), "version": "^10\\."}}]));
        assert!(!allowed(Some(&processor)));
        assert!(!allowed(Some(&feature)));
        assert!(!allowed(Some(&system)));

        let all_but_one_system_version = rules(json!([
            {"action": "allow"},
            {"action": "disallow", "os": {"name": os_name(), "version": "^10\\.5\\.\\d$"}},
        ]));
        assert!(allowed(Some(&all_but_one_system_version)));
    }
}
