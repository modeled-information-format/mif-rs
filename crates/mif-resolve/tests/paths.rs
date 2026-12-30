//! Paths in relationships that only one kind of computer understands.

#[cfg(test)]
mod paths {
    use std::fs;

    use mif_resolve::{Allowed, PathTarget, follow_path};

    #[test]
    fn a_path_leads_to_the_same_file_on_every_computer() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join("sub")).unwrap();
        let file = root.join("sub").join("b.md");
        fs::write(&file, "Invented.\n").unwrap();
        let follow = |target: &str| {
            let roots = std::slice::from_ref(&root);
            follow_path(target, &root, roots, &|_| Allowed::Yes)
        };
        for target in ["sub/b.md", "/sub/b.md", "./sub/../sub//b.md#top"] {
            assert_eq!(follow(target), PathTarget::Found(file.clone()), "{target}");
        }
        // On Windows, `full` starts with `\\?\C:\`, and `plain` with `C:/`.
        let full = file.display().to_string();
        let plain = full.trim_start_matches(r"\\?\").replace('\\', "/");
        for target in [
            r"sub\b.md",
            "sub%5Cb.md",
            r"\sub\b.md",
            r"sub\/b.md",
            r"sub/..\sub\b.md",
            &full,
            &plain,
            &format!("/{plain}"),
        ] {
            assert_eq!(follow(target), PathTarget::Nothing, "{target}");
        }
    }
}
