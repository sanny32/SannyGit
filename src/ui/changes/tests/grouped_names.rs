use super::super::label::grouped_file_label;

#[test]
fn grouped_rows_show_the_name_under_the_directory_header() {
    assert_eq!(
        grouped_file_label("src/main.rs", None, false, false),
        "src/main.rs"
    );
    assert_eq!(
        grouped_file_label(
            "crates/nafta-app/src/strings/algorithms.rs",
            None,
            true,
            true
        ),
        "algorithms.rs"
    );
    assert_eq!(
        grouped_file_label("README.md", None, false, true),
        "README.md",
        "Repository root rows keep the full path"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old.rs"), true, true),
        "old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label(
            "src/strings/algorithms.rs",
            Some("src/strings/old.rs"),
            true,
            true
        ),
        "old.rs → algorithms.rs"
    );
    assert_eq!(
        grouped_file_label("src/b/new.rs", Some("src/a/old.rs"), true, true),
        "../a/old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old/name.rs"), true, true),
        "old/name.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src2/old.rs"), true, true),
        "../src2/old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("new.rs", Some("dir/old.rs"), true, true),
        "dir/old.rs → new.rs",
        "A root group still shows the full rename"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old.rs"), false, true),
        "new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("other/old.rs"), true, false),
        "other/old.rs → src/new.rs"
    );
}
