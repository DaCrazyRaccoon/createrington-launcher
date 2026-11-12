mod private_docs;

use std::env;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask private-docs";

fn main() -> ExitCode {
    let workspace = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    match env::args().nth(1).as_deref() {
        Some("private-docs") => private_docs_command(workspace),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn private_docs_command(workspace: &Path) -> ExitCode {
    let findings = match private_docs::check(&workspace.join("crates")) {
        Ok(findings) => findings,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if findings.is_empty() {
        println!("No doc comment on a private item in crates/.");
        return ExitCode::SUCCESS;
    }
    for finding in &findings {
        let file = finding
            .file
            .strip_prefix(workspace)
            .unwrap_or(&finding.file);
        println!(
            "{}:{}: doc comment on private {}",
            file.display().to_string().replace('\\', "/"),
            finding.line,
            finding.item
        );
    }
    println!(
        "\n{} doc comments on private items. Private items get none (readme, Contributing): remove the comment, rename the item so it is not needed, or make the item pub(crate) when other modules use it and the comment earns its place.",
        findings.len()
    );
    ExitCode::FAILURE
}
