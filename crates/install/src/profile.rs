use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::{
    error::InstallError,
    java::JavaRuntime,
    layout::safe_relative,
    minecraft::{ASSETS_DIR, CLIENT_FILE, LIBRARIES_DIR, MINECRAFT_DIR},
    mojang::{Argument, VersionMetadata},
    rules,
};

const NATIVES_DIR: &str = "natives";

/// What the launch needs to know about an installed game. A loader changes it, the launch only reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchProfile {
    /// The Java program that runs the game.
    pub java: PathBuf,
    pub main_class: String,
    /// Arguments for Java, in order. `${name}` stands for an entry of `values` or for a value the launch fills in.
    pub jvm_arguments: Vec<String>,
    /// Arguments for the game, in order, with the same placeholders.
    pub game_arguments: Vec<String>,
    /// The placeholder values that the installed files decide: versions, folders and the class path.
    pub values: BTreeMap<&'static str, String>,
    /// The folder the game unpacks its native code into. The launch creates it.
    pub natives_dir: PathBuf,
}

pub(crate) fn vanilla(
    shared: &Path,
    id: &str,
    version: &VersionMetadata,
    java: &JavaRuntime,
) -> Result<LaunchProfile, InstallError> {
    let folder = shared.join(MINECRAFT_DIR).join(id);
    let libraries = shared.join(LIBRARIES_DIR);
    let natives_dir = folder.join(NATIVES_DIR);

    let mut class_path = Vec::new();
    for library in &version.libraries {
        if !rules::allowed(library.rules.as_deref()) {
            continue;
        }
        let artifact = library
            .downloads
            .as_ref()
            .and_then(|found| found.artifact.as_ref());
        let Some(artifact) = artifact else {
            continue;
        };
        let path = libraries.join(safe_relative(&artifact.path).ok_or(InstallError::UnsafePath)?);
        if !class_path.contains(&path) {
            class_path.push(path);
        }
    }
    class_path.push(folder.join(CLIENT_FILE));
    let separator = if cfg!(windows) { ";" } else { ":" };
    let class_path: Vec<_> = class_path.iter().map(|path| text(path)).collect();

    let jvm_arguments = allowed(&version.arguments.jvm);
    if jvm_arguments.is_empty() {
        return Err(InstallError::UnsupportedVersion(id.to_owned()));
    }
    Ok(LaunchProfile {
        java: java.executable(),
        main_class: version.main_class.clone(),
        jvm_arguments,
        game_arguments: allowed(&version.arguments.game),
        values: BTreeMap::from([
            ("version_name", id.to_owned()),
            ("version_type", version.kind.clone()),
            ("assets_root", text(&shared.join(ASSETS_DIR))),
            ("assets_index_name", version.asset_index.id.clone()),
            ("natives_directory", text(&natives_dir)),
            ("library_directory", text(&libraries)),
            ("classpath_separator", separator.to_owned()),
            ("classpath", class_path.join(separator)),
        ]),
        natives_dir,
    })
}

fn allowed(arguments: &[Argument]) -> Vec<String> {
    arguments
        .iter()
        .flat_map(|argument| match argument {
            Argument::Plain(value) => vec![value.clone()],
            Argument::Conditional { rules, value } if rules::allowed(Some(rules)) => {
                value.clone().into_vec()
            }
            Argument::Conditional { .. } => Vec::new(),
        })
        .collect()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::rules::{os_name, tests::other_os};

    fn version(libraries: serde_json::Value, arguments: serde_json::Value) -> VersionMetadata {
        let published = json!({"url": "https://example.com/file", "size": 1, "sha1": "a9993e364706816aba3e25717850c26c9cd0d89d"});
        let mut asset_index = published.clone();
        asset_index["id"] = json!("17");
        serde_json::from_value(json!({
            "id": "1.21.1",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
            "downloads": {"client": published},
            "assetIndex": asset_index,
            "libraries": libraries,
            "arguments": arguments,
        }))
        .unwrap()
    }

    fn library(path: &str, os: Option<&str>) -> serde_json::Value {
        let mut library = json!({"name": path, "downloads": {"artifact": {
            "path": path, "url": "https://example.com/file", "size": 1,
            "sha1": "a9993e364706816aba3e25717850c26c9cd0d89d",
        }}});
        if let Some(os) = os {
            library["rules"] = json!([{"action": "allow", "os": {"name": os}}]);
        }
        library
    }

    fn java() -> JavaRuntime {
        JavaRuntime {
            component: "java-runtime-delta".into(),
            version: "21.0.7".into(),
            home: PathBuf::from("shared")
                .join("java")
                .join("java-runtime-delta"),
        }
    }

    #[test]
    fn profile_carries_the_arguments_and_values_of_this_system() {
        let shared = Path::new("shared");
        let version = version(
            json!([
                library("org/lwjgl/lwjgl.jar", None),
                library("org/lwjgl/lwjgl-natives.jar", Some(os_name())),
                library("ca/weblite/bridge.jar", Some(other_os())),
                library("org/lwjgl/lwjgl.jar", None),
                {"name": "no:file:1.0"},
            ]),
            json!({
                "jvm": [
                    {"rules": [{"action": "allow", "os": {"name": other_os()}}], "value": ["-XstartOnFirstThread"]},
                    {"rules": [{"action": "allow", "os": {"name": os_name()}}], "value": "-XX:HeapDumpPath=dump"},
                    "-Djava.library.path=${natives_directory}",
                    "-cp",
                    "${classpath}",
                ],
                "game": [
                    "--username",
                    "${auth_player_name}",
                    {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"},
                    {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}], "value": ["--width", "${resolution_width}"]},
                ],
            }),
        );

        let profile = vanilla(shared, "1.21.1", &version, &java()).unwrap();

        assert_eq!(profile.java, java().executable());
        assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
        assert_eq!(
            profile.jvm_arguments,
            [
                "-XX:HeapDumpPath=dump",
                "-Djava.library.path=${natives_directory}",
                "-cp",
                "${classpath}"
            ]
        );
        assert_eq!(
            profile.game_arguments,
            ["--username", "${auth_player_name}"]
        );

        let separator = if cfg!(windows) { ";" } else { ":" };
        let libraries = shared.join("libraries");
        let class_path = [
            libraries.join("org/lwjgl/lwjgl.jar"),
            libraries.join("org/lwjgl/lwjgl-natives.jar"),
            shared.join("minecraft").join("1.21.1").join("client.jar"),
        ]
        .map(|path| text(&path))
        .join(separator);
        assert_eq!(profile.values["classpath"], class_path);
        assert_eq!(profile.values["classpath_separator"], separator);
        assert_eq!(profile.values["version_name"], "1.21.1");
        assert_eq!(profile.values["version_type"], "release");
        assert_eq!(profile.values["assets_index_name"], "17");
        assert_eq!(profile.values["assets_root"], text(&shared.join("assets")));
        assert_eq!(profile.values["library_directory"], text(&libraries));
        assert_eq!(
            profile.natives_dir,
            shared.join("minecraft").join("1.21.1").join("natives")
        );
        assert_eq!(
            profile.values["natives_directory"],
            text(&profile.natives_dir)
        );
    }

    #[test]
    fn version_without_arguments_for_java_cannot_be_launched() {
        let old = version(json!([]), json!({"game": ["--demo"]}));
        let result = vanilla(Path::new("shared"), "1.12.2", &old, &java());
        assert!(matches!(result, Err(InstallError::UnsupportedVersion(id)) if id == "1.12.2"));
    }

    #[test]
    fn library_outside_the_libraries_folder_is_refused() {
        let version = version(
            json!([library("../../evil.jar", None)]),
            json!({"jvm": ["-cp", "${classpath}"], "game": []}),
        );
        let result = vanilla(Path::new("shared"), "1.21.1", &version, &java());
        assert!(matches!(result, Err(InstallError::UnsafePath)));
    }
}
