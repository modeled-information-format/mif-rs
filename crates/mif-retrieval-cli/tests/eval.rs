//! `mif-retrieval eval` where the data of the evaluation is not: that data is in
//! the repository, and an installed program does not have it.

#[cfg(test)]
mod eval {
    use std::path::Path;
    use std::process::Command;

    #[test]
    fn each_command_says_that_the_data_is_not_there() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-eval");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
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
                .current_dir(&folder)
                .output()
                .unwrap();
            let error = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{command:?}: {error}");
            assert!(output.stdout.is_empty(), "{command:?}");
            assert!(
                error.contains("there is no folder 'eval'") && error.contains("--eval-dir"),
                "{command:?}: {error}"
            );
        }
        // Nothing was written either.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }
}
