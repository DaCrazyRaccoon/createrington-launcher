use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Attribute, Block, Fields, ImplItem, Item, Meta, TraitItem, Visibility};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("could not read {0}: {1}")]
    Read(PathBuf, io::Error),
    #[error("could not parse {0}: {1}")]
    Parse(PathBuf, syn::Error),
    #[error("module `{name}` declared in {file} has no file")]
    MissingModule { name: String, file: PathBuf },
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Finding {
    pub file: PathBuf,
    pub line: usize,
    pub item: String,
}

pub(crate) fn check(crates: &Path) -> Result<Vec<Finding>, Error> {
    let mut findings = Vec::new();
    for root in crate_roots(crates)? {
        let dir = root.parent().map(Path::to_path_buf).unwrap_or_default();
        check_file(&root, &dir, None, &mut findings)?;
    }
    findings.sort();
    Ok(findings)
}

fn crate_roots(crates: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut roots = Vec::new();
    for package in sorted_entries(crates)? {
        if !package.is_dir() {
            continue;
        }
        for file in ["src/lib.rs", "src/main.rs", "build.rs"] {
            let path = package.join(file);
            if path.is_file() {
                roots.push(path);
            }
        }
        for dir in ["src/bin", "tests", "benches", "examples"] {
            let dir = package.join(dir);
            if !dir.is_dir() {
                continue;
            }
            roots.extend(
                sorted_entries(&dir)?
                    .into_iter()
                    .filter(|path| path.extension().is_some_and(|ext| ext == "rs")),
            );
        }
    }
    Ok(roots)
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let read = |error| Error::Read(dir.to_path_buf(), error);
    let mut entries = fs::read_dir(dir)
        .map_err(read)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(read)?;
    entries.sort();
    Ok(entries)
}

fn check_file(
    path: &Path,
    dir: &Path,
    private_module: Option<&str>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let source =
        fs::read_to_string(path).map_err(|error| Error::Read(path.to_path_buf(), error))?;
    let file = syn::parse_file(&source).map_err(|error| Error::Parse(path.to_path_buf(), error))?;
    let mut checker = Checker {
        file: path,
        findings: Vec::new(),
        modules: Vec::new(),
        in_fn_body: false,
    };
    if let Some(name) = private_module {
        checker.flag(&file.attrs, "module", name);
    }
    checker.items(&file.items, dir);
    findings.append(&mut checker.findings);
    for module in checker.modules {
        let child = module_file(&module.dir, &module.name).ok_or_else(|| Error::MissingModule {
            name: module.name.clone(),
            file: path.to_path_buf(),
        })?;
        let child_dir = module.dir.join(&module.name);
        let private = module.private.then_some(module.name.as_str());
        check_file(&child, &child_dir, private, findings)?;
    }
    Ok(())
}

fn module_file(dir: &Path, name: &str) -> Option<PathBuf> {
    [
        dir.join(format!("{name}.rs")),
        dir.join(name).join("mod.rs"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

struct ModuleFile {
    dir: PathBuf,
    name: String,
    private: bool,
}

struct Checker<'a> {
    file: &'a Path,
    findings: Vec<Finding>,
    modules: Vec<ModuleFile>,
    in_fn_body: bool,
}

impl Checker<'_> {
    fn counts_as_private(&self, vis: &Visibility) -> bool {
        self.in_fn_body || is_private(vis)
    }

    fn flag(&mut self, attrs: &[Attribute], kind: &str, name: &str) {
        let Some(doc) = attrs.iter().find(|attr| is_doc(attr)) else {
            return;
        };
        let line = doc.span().start().line;
        if self.findings.last().is_some_and(|last| last.line == line) {
            return;
        }
        self.findings.push(Finding {
            file: self.file.to_path_buf(),
            line,
            item: format!("{kind} `{name}`"),
        });
    }

    fn flag_if_private(&mut self, attrs: &[Attribute], vis: &Visibility, kind: &str, name: &str) {
        if self.counts_as_private(vis) {
            self.flag(attrs, kind, name);
        }
    }

    fn items(&mut self, items: &[Item], dir: &Path) {
        for item in items {
            self.item(item, dir);
        }
    }

    fn item(&mut self, item: &Item, dir: &Path) {
        match item {
            Item::Fn(item) => {
                self.flag_if_private(&item.attrs, &item.vis, "fn", &item.sig.ident.to_string());
                self.body(&item.block, dir);
            }
            Item::Const(item) => {
                self.flag_if_private(&item.attrs, &item.vis, "const", &item.ident.to_string());
            }
            Item::Static(item) => {
                self.flag_if_private(&item.attrs, &item.vis, "static", &item.ident.to_string());
            }
            Item::Type(item) => {
                self.flag_if_private(&item.attrs, &item.vis, "type", &item.ident.to_string());
            }
            Item::TraitAlias(item) => {
                self.flag_if_private(&item.attrs, &item.vis, "trait", &item.ident.to_string());
            }
            Item::Use(item) => self.flag_if_private(&item.attrs, &item.vis, "use", "item"),
            Item::ExternCrate(item) => {
                self.flag_if_private(
                    &item.attrs,
                    &item.vis,
                    "extern crate",
                    &item.ident.to_string(),
                );
            }
            Item::Struct(item) => {
                let name = item.ident.to_string();
                self.flag_if_private(&item.attrs, &item.vis, "struct", &name);
                self.fields(&item.fields, &name, None);
            }
            Item::Union(item) => {
                let name = item.ident.to_string();
                self.flag_if_private(&item.attrs, &item.vis, "union", &name);
                self.fields(&Fields::Named(item.fields.clone()), &name, None);
            }
            Item::Enum(item) => {
                let name = item.ident.to_string();
                let private = self.counts_as_private(&item.vis);
                if private {
                    self.flag(&item.attrs, "enum", &name);
                }
                for variant in &item.variants {
                    let variant_name = format!("{name}::{}", variant.ident);
                    if private {
                        self.flag(&variant.attrs, "variant", &variant_name);
                    }
                    self.fields(&variant.fields, &variant_name, Some(private));
                }
            }
            Item::Trait(item) => {
                let name = item.ident.to_string();
                let private = self.counts_as_private(&item.vis);
                if private {
                    self.flag(&item.attrs, "trait", &name);
                }
                for inner in &item.items {
                    let (attrs, inner_name) = match inner {
                        TraitItem::Fn(inner) => {
                            if let Some(block) = &inner.default {
                                self.body(block, dir);
                            }
                            (&inner.attrs, inner.sig.ident.to_string())
                        }
                        TraitItem::Const(inner) => (&inner.attrs, inner.ident.to_string()),
                        TraitItem::Type(inner) => (&inner.attrs, inner.ident.to_string()),
                        _ => continue,
                    };
                    if private {
                        self.flag(attrs, "trait item", &format!("{name}::{inner_name}"));
                    }
                }
            }
            Item::Impl(item) => {
                let in_trait = item.trait_.is_some();
                for inner in &item.items {
                    let (attrs, vis, name) = match inner {
                        ImplItem::Fn(inner) => {
                            self.body(&inner.block, dir);
                            (&inner.attrs, &inner.vis, inner.sig.ident.to_string())
                        }
                        ImplItem::Const(inner) => {
                            (&inner.attrs, &inner.vis, inner.ident.to_string())
                        }
                        ImplItem::Type(inner) => {
                            (&inner.attrs, &inner.vis, inner.ident.to_string())
                        }
                        _ => continue,
                    };
                    if !in_trait || self.in_fn_body {
                        self.flag_if_private(attrs, vis, "method", &name);
                    }
                }
            }
            Item::Mod(item) => {
                let name = item.ident.to_string();
                let private = self.counts_as_private(&item.vis);
                if private {
                    self.flag(&item.attrs, "module", &name);
                }
                match &item.content {
                    Some((_, items)) => self.items(items, &dir.join(&name)),
                    None => self.modules.push(ModuleFile {
                        dir: dir.to_path_buf(),
                        name,
                        private,
                    }),
                }
            }
            Item::Macro(item) => {
                let exported = item
                    .attrs
                    .iter()
                    .any(|attr| attr.path().is_ident("macro_export"));
                if let (Some(ident), false) = (&item.ident, exported) {
                    self.flag(&item.attrs, "macro", &ident.to_string());
                }
            }
            Item::ForeignMod(item) => {
                for inner in &item.items {
                    if let syn::ForeignItem::Fn(inner) = inner {
                        self.flag_if_private(
                            &inner.attrs,
                            &inner.vis,
                            "fn",
                            &inner.sig.ident.to_string(),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn fields(&mut self, fields: &Fields, owner: &str, private_owner: Option<bool>) {
        for (index, field) in fields.iter().enumerate() {
            let name = field
                .ident
                .as_ref()
                .map_or_else(|| index.to_string(), ToString::to_string);
            let private = private_owner.unwrap_or_else(|| self.counts_as_private(&field.vis));
            if private {
                self.flag(&field.attrs, "field", &format!("{owner}.{name}"));
            }
        }
    }

    fn body(&mut self, block: &Block, dir: &Path) {
        let mut nested = Nested::default();
        nested.visit_block(block);
        for item in nested.items {
            self.private_nested(&item, dir);
        }
    }

    fn private_nested(&mut self, item: &Item, dir: &Path) {
        let name = match item {
            Item::Fn(item) => item.sig.ident.to_string(),
            Item::Const(item) => item.ident.to_string(),
            Item::Static(item) => item.ident.to_string(),
            Item::Struct(item) => item.ident.to_string(),
            Item::Enum(item) => item.ident.to_string(),
            _ => String::from("item"),
        };
        let attrs = item_attrs(item);
        self.flag(attrs, "nested item", &name);
        let outer = std::mem::replace(&mut self.in_fn_body, true);
        self.item(item, dir);
        self.in_fn_body = outer;
    }
}

#[derive(Default)]
struct Nested {
    items: Vec<Item>,
}

impl<'ast> Visit<'ast> for Nested {
    fn visit_item(&mut self, item: &'ast Item) {
        self.items.push(item.clone());
    }
}

fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

fn is_doc(attr: &Attribute) -> bool {
    attr.path().is_ident("doc") && matches!(attr.meta, Meta::NameValue(_))
}

fn is_private(vis: &Visibility) -> bool {
    match vis {
        Visibility::Inherited => true,
        Visibility::Restricted(restricted) => restricted.path.is_ident("self"),
        Visibility::Public(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn findings(source: &str) -> Vec<String> {
        let file = syn::parse_file(source).expect("test source parses");
        let mut checker = Checker {
            file: Path::new("lib.rs"),
            findings: Vec::new(),
            modules: Vec::new(),
            in_fn_body: false,
        };
        checker.items(&file.items, Path::new(""));
        checker
            .findings
            .into_iter()
            .map(|finding| format!("{}: {}", finding.line, finding.item))
            .collect()
    }

    #[test]
    fn a_private_fn_with_a_doc_comment_is_found() {
        assert_eq!(findings("/// Adds.\nfn add() {}"), ["1: fn `add`"]);
    }

    #[test]
    fn public_and_crate_visible_items_keep_their_doc_comments() {
        let source = "/// A.\npub fn a() {}\n/// B.\npub(crate) struct B;\n/// C.\npub(super) const C: u8 = 0;";
        assert!(findings(source).is_empty());
    }

    #[test]
    fn pub_self_is_as_private_as_no_pub() {
        let source = "/// A.\npub(self) fn a() {}\n/// B.\npub(in self) struct B;";
        assert_eq!(findings(source), ["1: fn `a`", "3: struct `B`"]);
    }

    #[test]
    fn a_plain_comment_or_an_attribute_is_not_a_doc_comment() {
        let source = "// Plain.\n#[doc(hidden)]\n#[derive(Debug)]\nstruct A;";
        assert!(findings(source).is_empty());
    }

    #[test]
    fn variants_and_their_fields_follow_the_enum() {
        let public = "pub enum E {\n/// One.\nOne { /// x.\nx: u8 },\n}";
        assert!(findings(public).is_empty());
        let private = "enum E {\n/// One.\nOne { /// x.\nx: u8 },\n}";
        assert_eq!(
            findings(private),
            ["2: variant `E::One`", "3: field `E::One.x`"]
        );
    }

    #[test]
    fn a_private_field_of_a_public_struct_is_found() {
        let source = "pub struct S {\n/// Shown.\npub shown: u8,\n/// Hidden.\nhidden: u8,\n}";
        assert_eq!(findings(source), ["4: field `S.hidden`"]);
    }

    #[test]
    fn trait_items_follow_the_trait() {
        assert!(findings("pub trait T {\n/// Run.\nfn run();\n}").is_empty());
        assert_eq!(
            findings("trait T {\n/// Run.\nfn run();\n}"),
            ["2: trait item `T::run`"]
        );
    }

    #[test]
    fn methods_follow_their_own_visibility_and_trait_impls_are_as_public_as_the_trait() {
        let source = "impl S {\n/// A.\npub fn a() {}\n/// B.\nfn b() {}\n}\nimpl T for S {\n/// C.\nfn c() {}\n}";
        assert_eq!(findings(source), ["4: method `b`"]);
    }

    #[test]
    fn an_item_inside_a_function_body_is_private() {
        let source =
            "pub fn outer() {\n/// Inner.\npub fn inner() {}\n/// Private.\nfn private() {}\n}";
        assert_eq!(
            findings(source),
            ["2: nested item `inner`", "4: nested item `private`"]
        );
    }

    #[test]
    fn everything_inside_a_function_local_item_is_private() {
        let source = "fn outer() {\nstruct S;\nimpl S {\n/// M.\npub fn m() {}\n}\nimpl T for S {\n/// N.\nfn n() {}\n}\npub enum E {\n/// One.\nOne,\n}\npub struct P {\n/// X.\npub x: u8,\n}\n}\n/// After.\npub fn after() {}";
        assert_eq!(
            findings(source),
            [
                "4: method `m`",
                "8: method `n`",
                "12: variant `E::One`",
                "16: field `P.x`"
            ]
        );
    }

    #[test]
    fn items_in_an_inline_module_are_checked() {
        let source = "/// Tests.\nmod tests {\n/// Helper.\nfn helper() {}\n}";
        assert_eq!(findings(source), ["1: module `tests`", "3: fn `helper`"]);
    }

    #[test]
    fn a_local_macro_is_private_and_an_exported_one_is_not() {
        assert_eq!(
            findings("/// M.\nmacro_rules! m { () => {} }"),
            ["1: macro `m`"]
        );
        assert!(findings("/// M.\n#[macro_export]\nmacro_rules! m { () => {} }").is_empty());
    }
}
