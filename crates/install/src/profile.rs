use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{
    error::InstallError,
    java::JavaRuntime,
    layout::safe_relative,
    loader::LoaderMetadata,
    maven,
    minecraft::{self, ASSETS_DIR, LIBRARIES_DIR, MINECRAFT_DIR},
    mojang::{Argument, VersionMetadata},
    rules,
};

const NATIVES_DIR: &str = "natives";

/// What the launch needs to know about an installed game. A loader changes it, the launch only reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchProfile {
    /// The Java program that runs the game.
    pub java: PathBuf,
    /// The major Java version the Minecraft version asks for, 21 for 1.20.5 and newer.
    pub java_major: u32,
    pub main_class: String,
    /// Arguments for Java, in order. `${name}` stands for an entry of `values` or for a value the launch fills in.
    pub jvm_arguments: Vec<String>,
    /// Arguments for the game, in order, with the same placeholders.
    pub game_arguments: Vec<String>,
    /// Game arguments the version only takes when a feature is on, by the feature's name: `is_quick_play_multiplayer` holds the ones that join a server on start. The launch appends the ones it switches on.
    pub feature_arguments: BTreeMap<String, Vec<String>>,
    /// The placeholder values that the installed files decide: versions, folders and the class path.
    pub values: BTreeMap<&'static str, String>,
    /// The folder the game unpacks its native code into. The launch creates it.
    pub natives_dir: PathBuf,
}

/// How to start Minecraft `id`, as Mojang ships it or with the loader that builds on it. The loader's libraries come first and replace Minecraft's own version of the same library, its arguments follow Minecraft's, and its main class starts the game.
pub(crate) fn build(
    shared: &Path,
    id: &str,
    version: &VersionMetadata,
    java: &JavaRuntime,
    loader: Option<&LoaderMetadata>,
) -> Result<LaunchProfile, InstallError> {
    let libraries = shared.join(LIBRARIES_DIR);
    let natives_dir = shared.join(MINECRAFT_DIR).join(id).join(NATIVES_DIR);

    let added: Vec<_> = loader
        .map_or(&[][..], |loader| &loader.libraries)
        .iter()
        .filter(|library| rules::is_allowed(library.rules.as_deref()))
        .collect();
    let replaced: HashSet<_> = added
        .iter()
        .map(|library| maven::library_key(&library.name))
        .collect();
    let kept = version
        .libraries
        .iter()
        .filter(|library| !replaced.contains(&maven::library_key(&library.name)));

    let mut class_path = Vec::new();
    for library in added.into_iter().chain(kept) {
        if !rules::is_allowed(library.rules.as_deref()) {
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
    class_path.push(minecraft::client_jar(shared, id));
    let separator = if cfg!(windows) { ";" } else { ":" };
    let class_path: Vec<_> = class_path.iter().map(|path| text(path)).collect();

    let mut jvm_arguments = allowed(&version.arguments.jvm);
    if jvm_arguments.is_empty() {
        return Err(InstallError::UnsupportedVersion(id.to_owned()));
    }
    let mut game_arguments = allowed(&version.arguments.game);
    let mut feature_arguments = features(&version.arguments.game);
    if let Some(loader) = loader {
        jvm_arguments.extend(allowed(&loader.arguments.jvm));
        game_arguments.extend(allowed(&loader.arguments.game));
        for (feature, arguments) in features(&loader.arguments.game) {
            feature_arguments
                .entry(feature)
                .or_default()
                .extend(arguments);
        }
    }
    let started = loader.map_or(&version.main_class, |loader| &loader.main_class);
    let name = loader.map_or(id, |loader| &loader.id);
    Ok(LaunchProfile {
        java: java.executable(),
        java_major: version.java_version.major_version,
        main_class: started.clone(),
        jvm_arguments,
        game_arguments,
        feature_arguments,
        values: BTreeMap::from([
            ("version_name", name.to_owned()),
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
            Argument::Conditional { rules, value } if rules::is_allowed(Some(rules)) => {
                value.clone().into_vec()
            }
            Argument::Conditional { .. } => Vec::new(),
        })
        .collect()
}

fn features(arguments: &[Argument]) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for argument in arguments {
        let Argument::Conditional { rules, value } = argument else {
            continue;
        };
        let Some(feature) = rules::feature_of(rules) else {
            continue;
        };
        found
            .entry(feature.to_owned())
            .or_default()
            .extend(value.clone().into_vec());
    }
    found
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
                    {"rules": [{"action": "allow", "features": {"is_quick_play_multiplayer": true}}], "value": ["--quickPlayMultiplayer", "${quickPlayMultiplayer}"]},
                ],
            }),
        );

        let profile = build(shared, "1.21.1", &version, &java(), None).unwrap();

        assert_eq!(profile.java, java().executable());
        assert_eq!(profile.java_major, 21);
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
        assert_eq!(
            profile.feature_arguments,
            BTreeMap::from([
                ("is_demo_user".to_owned(), vec!["--demo".to_owned()]),
                (
                    "has_custom_resolution".to_owned(),
                    vec!["--width".to_owned(), "${resolution_width}".to_owned()]
                ),
                (
                    "is_quick_play_multiplayer".to_owned(),
                    vec![
                        "--quickPlayMultiplayer".to_owned(),
                        "${quickPlayMultiplayer}".to_owned()
                    ]
                ),
            ])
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
        let result = build(Path::new("shared"), "1.12.2", &old, &java(), None);
        assert!(matches!(result, Err(InstallError::UnsupportedVersion(id)) if id == "1.12.2"));
    }

    #[test]
    fn library_outside_the_libraries_folder_is_refused() {
        let version = version(
            json!([library("../../evil.jar", None)]),
            json!({"jvm": ["-cp", "${classpath}"], "game": []}),
        );
        let result = build(Path::new("shared"), "1.21.1", &version, &java(), None);
        assert!(matches!(result, Err(InstallError::UnsafePath)));

        let safe = self::version(json!([]), json!({"jvm": ["-cp", "${classpath}"]}));
        let loader = loader(json!([library("../../evil.jar", None)]));
        let result = build(Path::new("shared"), "1.21.1", &safe, &java(), Some(&loader));
        assert!(matches!(result, Err(InstallError::UnsafePath)));
    }

    fn named(name: &str, path: &str) -> serde_json::Value {
        let mut library = library(path, None);
        library["name"] = json!(name);
        library
    }

    fn loader(libraries: serde_json::Value) -> LoaderMetadata {
        serde_json::from_value(json!({
            "id": "neoforge-21.1.249",
            "inheritsFrom": "1.21.1",
            "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": {
                "jvm": ["-DlibraryDirectory=${library_directory}", "-p", "${library_directory}/boot.jar"],
                "game": ["--launchTarget", "forgeclient"],
            },
            "libraries": libraries,
        }))
        .unwrap()
    }

    #[test]
    fn loader_library_for_another_system_does_not_replace_the_one_of_minecraft() {
        let shared = Path::new("shared");
        let version = version(
            json!([named(
                "org.ow2.asm:asm:9.3",
                "org/ow2/asm/asm/9.3/asm-9.3.jar"
            )]),
            json!({"jvm": ["-cp", "${classpath}"]}),
        );
        let mut elsewhere = named(
            "org.ow2.asm:asm:9.10.1",
            "org/ow2/asm/asm/9.10.1/asm-9.10.1.jar",
        );
        elsewhere["rules"] = json!([{"action": "allow", "os": {"name": other_os()}}]);
        let loader = loader(json!([elsewhere]));

        let profile = build(shared, "1.21.1", &version, &java(), Some(&loader)).unwrap();

        let separator = if cfg!(windows) { ";" } else { ":" };
        let class_path = [
            shared
                .join("libraries")
                .join("org/ow2/asm/asm/9.3/asm-9.3.jar"),
            shared.join("minecraft").join("1.21.1").join("client.jar"),
        ]
        .map(|path| text(&path))
        .join(separator);
        assert_eq!(profile.values["classpath"], class_path);
    }

    #[test]
    fn loader_adds_its_libraries_and_arguments_and_starts_the_game() {
        let shared = Path::new("shared");
        let version = version(
            json!([
                named("org.ow2.asm:asm:9.3", "org/ow2/asm/asm/9.3/asm-9.3.jar"),
                named(
                    "org.lwjgl:lwjgl:3.3.3",
                    "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
                ),
                named(
                    "org.lwjgl:lwjgl:3.3.3:natives",
                    "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives.jar"
                ),
                named(
                    "com.google.guava:guava:32.1.2-jre",
                    "com/google/guava/guava.jar"
                ),
            ]),
            json!({"jvm": ["-cp", "${classpath}"], "game": ["--version", "${version_name}"]}),
        );
        let loader = loader(json!([
            named(
                "net.neoforged.fancymodloader:loader:4.0.44",
                "net/neoforged/loader.jar"
            ),
            named(
                "org.ow2.asm:asm:9.10.1",
                "org/ow2/asm/asm/9.10.1/asm-9.10.1.jar"
            ),
            named(
                "com.google.guava:guava:32.1.2-jre",
                "com/google/guava/guava.jar"
            ),
        ]));

        let profile = build(shared, "1.21.1", &version, &java(), Some(&loader)).unwrap();

        assert_eq!(
            profile.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            profile.jvm_arguments,
            [
                "-cp",
                "${classpath}",
                "-DlibraryDirectory=${library_directory}",
                "-p",
                "${library_directory}/boot.jar"
            ]
        );
        assert_eq!(
            profile.game_arguments,
            [
                "--version",
                "${version_name}",
                "--launchTarget",
                "forgeclient"
            ]
        );
        let separator = if cfg!(windows) { ";" } else { ":" };
        let libraries = shared.join("libraries");
        let class_path = [
            libraries.join("net/neoforged/loader.jar"),
            libraries.join("org/ow2/asm/asm/9.10.1/asm-9.10.1.jar"),
            libraries.join("com/google/guava/guava.jar"),
            libraries.join("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"),
            libraries.join("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives.jar"),
            shared.join("minecraft").join("1.21.1").join("client.jar"),
        ]
        .map(|path| text(&path))
        .join(separator);
        assert_eq!(profile.values["classpath"], class_path);
        assert_eq!(profile.values["version_name"], "neoforge-21.1.249");
        assert_eq!(profile.values["version_type"], "release");
        assert_eq!(
            profile.natives_dir,
            shared.join("minecraft").join("1.21.1").join("natives")
        );
    }
}
