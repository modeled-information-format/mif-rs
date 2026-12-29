//! Reading a corpus from a Git commit.

#[cfg(test)]
mod git_corpus {
    use std::path::Path;
    use std::process::{Command, Stdio};

    use mif_retrieval_eval::{Corpus, EvalError, require_checkout};

    /// Runs Git in `repo`, and returns what it prints.
    fn git(repo: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        // Git sets these for hooks, and they win over `-C`: without this, a
        // test run from a hook would commit to the repository being merged.
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        let out = command
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .arg("-C")
            .arg(repo)
            .args(args)
            .stderr(Stdio::inherit())
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn reads_the_commit_and_not_the_working_tree() {
        let repo = Path::new(env!("CARGO_TARGET_TMPDIR")).join("git-corpus");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".hidden")).unwrap();
        let doc = "---\nid: a1a1a1a1-0000-4000-8000-000000000001\ntype: semantic\ntitle: Committed\n---\n\nText.\n";
        std::fs::write(repo.join("caf\u{e9} one.md"), doc).unwrap();
        std::fs::write(repo.join(".hidden/x.md"), doc).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "one"]);
        std::fs::write(
            repo.join("caf\u{e9} one.md"),
            doc.replace("Committed", "Edited"),
        )
        .unwrap();

        let corpus = Corpus::from_git(&repo, "HEAD").unwrap();
        assert_eq!(corpus.docs().len(), 1);
        assert_eq!(corpus.docs()[0].path, "caf\u{e9} one.md");
        assert_eq!(corpus.docs()[0].title, "Committed");

        // A clone that lacks the pinned commit, or has another checked out, is
        // refused with both commits named.
        let head = require_checkout(&repo, "HEAD").unwrap_err().to_string();
        let at = git(&repo, &["rev-parse", "HEAD"]);
        assert!(head.contains(&at), "{head}");
        assert_eq!(require_checkout(&repo, &at).unwrap(), at);
        let error = Corpus::from_git(&repo, "no-such-commit").unwrap_err();
        assert!(matches!(error, EvalError::Gate(_)));
        let text = error.to_string();
        assert!(
            text.contains("no-such-commit") && text.contains(&at),
            "{text}"
        );
    }
}
