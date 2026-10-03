use crate::layout::safe_relative;

const DEFAULT_EXTENSION: &str = "jar";

/// Where `group:artifact:version[:classifier][@extension]` lies below a libraries folder, with forward slashes. `None` when the name is malformed or would leave the folder.
pub(crate) fn artifact_path(name: &str) -> Option<String> {
    let (name, extension) = name.split_once('@').unwrap_or((name, DEFAULT_EXTENSION));
    let mut parts = name.split(':');
    let (group, artifact, version) = (parts.next()?, parts.next()?, parts.next()?);
    let classifier = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let named = [group, artifact, version, extension]
        .into_iter()
        .chain(classifier)
        .all(|part| !part.is_empty() && !part.contains(['/', '\\']));
    if !named {
        return None;
    }

    let file = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{extension}"),
        None => format!("{artifact}-{version}.{extension}"),
    };
    let path = format!("{}/{artifact}/{version}/{file}", group.replace('.', "/"));
    safe_relative(&path).map(|_| path)
}

/// What tells two versions of one library apart from two libraries: the name without its version.
pub(crate) fn library_key(name: &str) -> String {
    let (name, extension) = name.split_once('@').unwrap_or((name, DEFAULT_EXTENSION));
    let mut parts = name.split(':');
    let group = parts.next().unwrap_or_default();
    let artifact = parts.next().unwrap_or_default();
    let classifier = parts.nth(1).unwrap_or_default();
    format!("{group}:{artifact}:{classifier}@{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_becomes_the_path_maven_uses() {
        assert_eq!(
            artifact_path("net.neoforged:neoforge:21.1.249:universal").as_deref(),
            Some("net/neoforged/neoforge/21.1.249/neoforge-21.1.249-universal.jar")
        );
        assert_eq!(
            artifact_path("cpw.mods:modlauncher:11.0.5").as_deref(),
            Some("cpw/mods/modlauncher/11.0.5/modlauncher-11.0.5.jar")
        );
        assert_eq!(
            artifact_path("net.neoforged:neoform:1.21.1-20240808.144430@zip").as_deref(),
            Some("net/neoforged/neoform/1.21.1-20240808.144430/neoform-1.21.1-20240808.144430.zip")
        );
        assert_eq!(
            artifact_path("net.neoforged:neoform:1.21.11-20251209.172050:mappings@tsrg.lzma")
                .as_deref(),
            Some("net/neoforged/neoform/1.21.11-20251209.172050/neoform-1.21.11-20251209.172050-mappings.tsrg.lzma")
        );
    }

    #[test]
    fn name_that_is_malformed_or_leaves_the_folder_is_refused() {
        for name in [
            "",
            "group:artifact",
            "group:artifact:1.0:classifier:more",
            "group::1.0",
            "group:artifact:1.0@",
            "..:artifact:1.0",
            "group:..:1.0",
            "group:artifact:..",
            "group:../../artifact:1.0",
            r"group:..\..\artifact:1.0",
            "/group:artifact:1.0",
            "group:artifact:1.0@jar/../../../evil",
        ] {
            assert_eq!(artifact_path(name), None, "{name}");
        }
    }

    #[test]
    fn versions_of_one_library_share_a_key_and_its_variants_do_not() {
        assert_eq!(
            library_key("org.ow2.asm:asm:9.3"),
            library_key("org.ow2.asm:asm:9.10.1")
        );
        assert_ne!(
            library_key("org.lwjgl:lwjgl:3.3.3"),
            library_key("org.lwjgl:lwjgl:3.3.3:natives-windows")
        );
        assert_ne!(
            library_key("org.ow2.asm:asm:9.3"),
            library_key("org.ow2.asm:asm-tree:9.3")
        );
    }
}
