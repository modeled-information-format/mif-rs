//! The log of the program as it is run.

#[cfg(test)]
mod log {
    use std::path::Path;
    use std::process::Command;

    /// A run that fails before it reads a document is logged too, and only the
    /// line for the user says what it could not find.
    #[test]
    fn a_run_that_cannot_start_is_logged() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("log");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("mif-retrieval")).unwrap();
        // A path in the configuration file is relative to the file.
        std::fs::write(
            folder.join("mif-retrieval").join("config.toml"),
            "[log]\nfile = 'runs.log'\nlevel = 'warn'",
        )
        .unwrap();
        let run = |arguments: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_mif-retrieval"))
                .args(["index", "canary"])
                .args(arguments)
                .env("XDG_CONFIG_HOME", &folder)
                .env("XDG_DATA_HOME", &folder)
                .current_dir(&folder)
                .output()
                .unwrap()
        };
        let output = run(&[]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.starts_with("Error: ") && error.contains("canary"),
            "{error}"
        );
        let file = folder.join("mif-retrieval").join("runs.log");
        let log = std::fs::read_to_string(&file).unwrap();
        assert_eq!(log.lines().count(), 1, "{log}");
        assert!(
            log.contains("\"event\":\"index\"") && !log.contains("canary"),
            "{log}"
        );

        // The arguments override the file.
        run(&["--log-level", "off"]);
        run(&["--log-file", "other.log"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), log);
        assert!(folder.join("other.log").is_file());
    }
}
