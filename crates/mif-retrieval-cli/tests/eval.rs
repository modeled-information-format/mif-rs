//! `mif-retrieval eval` where the data of the evaluation is not: that data is in
//! the repository, and an installed program does not have it.

#[cfg(test)]
mod eval {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Runs each command in `folder`, which does not have the data.
    fn refused_in(folder: &Path) {
        let commands: [&[&str]; 6] = [
            &["generate", "--corpus", "."],
            &["review", "--name", "fixture"],
            &["run", "--corpus", ".", "--name", "fixture"],
            &["calibrate", "--corpus", ".", "--name", "fixture"],
            &["adopt", "scores.json"],
            &["acceptance", "--served", "a=a.db", "--report", "r.json"],
        ];
        for command in commands {
            let output = Command::new(env!("CARGO_BIN_EXE_mif-retrieval"))
                .arg("eval")
                .args(command)
                .current_dir(folder)
                .output()
                .unwrap();
            let error = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{command:?}: {error}");
            assert!(output.stdout.is_empty(), "{command:?}");
            assert!(
                error.contains("repository of mif-rs") && error.contains("--eval-dir"),
                "{command:?}: {error}"
            );
        }
    }

    fn empty(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn each_command_says_that_the_data_is_not_there() {
        let folder = empty("no-eval");
        refused_in(&folder);
        // Nothing was written either.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_eval_of_another_project_is_not_the_data() {
        let folder = empty("other-eval");
        let eval = folder.join("eval");
        std::fs::create_dir(&eval).unwrap();
        std::fs::write(eval.join("notes.txt"), "of another project").unwrap();
        refused_in(&folder);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(&eval).unwrap().count(), 1);
    }
}
