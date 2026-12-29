//! The folder for models, which the calling program sets for the whole process.

#[cfg(test)]
mod cache_dir {
    use std::path::Path;

    use clap::Parser;
    use mif_problem::ToProblem;
    use mif_retrieval_commands::{Command, CommandError, Options};

    #[derive(Parser)]
    struct Program {
        #[command(subcommand)]
        command: Command,
    }

    fn run(options: &Options, index: &Path) -> CommandError {
        let index = index.to_str().unwrap();
        let arguments = ["program", "entities", "merges", "--index", index];
        let command = Program::parse_from(arguments).command;
        command.run(options).unwrap_err()
    }

    /// The only test of this file, because it sets the folder, which holds for the
    /// process.
    #[test]
    fn the_folder_for_models_is_used_or_refused() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cache-dir");
        let kept_in = |name: &str| Options {
            cache_dir: Some(folder.join(name)),
            ..Options::default()
        };
        let index = folder.join("named.db");
        for _ in 0..2 {
            let error = run(&kept_in("one"), &index).to_string();
            assert!(error.contains("there is no index"), "{error}");
        }
        let models = mif_core::Folders::load().unwrap().models().unwrap();
        assert_eq!(models, folder.join("one").join("models"));

        let error = run(&kept_in("other"), &index);
        assert!(error.to_string().contains("already set"), "{error}");
        assert_eq!(error.to_problem().exit_code, Some(2));
    }
}
