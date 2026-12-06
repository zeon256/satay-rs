use std::path::Path;

use super::{normalize_lexical, relative_cargo_path, resolve_lexical};

#[test]
fn normalize_lexical_resolves_dots_parents_and_root_clamping() {
    assert_eq!(
        normalize_lexical(Path::new("/repo/./crates/../crates/nea-models/")),
        Path::new("/repo/crates/nea-models")
    );
    assert_eq!(
        normalize_lexical(Path::new("/../../repo/crates")),
        Path::new("/repo/crates")
    );
    assert_eq!(
        normalize_lexical(Path::new("../../a/./b/..")),
        Path::new("../../a")
    );
    assert_eq!(
        resolve_lexical(Path::new("."), Some(Path::new("/repo"))),
        Path::new("/repo")
    );
    assert_eq!(
        resolve_lexical(Path::new("crates/nea-models"), Some(Path::new("/repo"))),
        Path::new("/repo/crates/nea-models")
    );
    assert_eq!(
        resolve_lexical(Path::new("/abs/crates/nea-models"), None),
        Path::new("/abs/crates/nea-models")
    );
}

#[test]
fn relative_cargo_path_computes_sibling_descendant_and_ancestor_paths() {
    assert_eq!(
        relative_cargo_path(
            Path::new("/repo/crates/pets-client"),
            Path::new("/repo/crates/pets-models"),
        )
        .expect("utf8 path"),
        "../pets-models"
    );
    assert_eq!(
        relative_cargo_path(Path::new("/repo"), Path::new("/repo/crates/nea-models"))
            .expect("utf8 path"),
        "crates/nea-models"
    );
    assert_eq!(
        relative_cargo_path(Path::new("/repo/crates/nea-client"), Path::new("/repo"))
            .expect("utf8 path"),
        "../.."
    );
    assert_eq!(
        relative_cargo_path(
            Path::new("/repo/crates/api/client"),
            Path::new("/repo/libs/models"),
        )
        .expect("utf8 path"),
        "../../../libs/models"
    );
}

#[cfg(unix)]
#[test]
fn relative_cargo_path_rejects_non_utf8_components() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let bad = Path::new("/repo").join(OsStr::from_bytes(b"models-\xff"));
    assert!(relative_cargo_path(Path::new("/repo"), &bad).is_err());
}
