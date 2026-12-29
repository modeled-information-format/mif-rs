//! What the calling program says holds for every command.

#[cfg(test)]
mod options {
    use std::path::{Path, PathBuf};

    use clap::Parser;
    use mif_problem::{OutputFormat, ToProblem};
    use mif_retrieval_commands::{Command, CommandError, Options};
    use mif_retrieval_store::Index;

    #[derive(Parser)]
    struct Program {
        #[command(subcommand)]
        command: Command,
    }

    fn run(options: &Options, arguments: &[&str]) -> Result<String, CommandError> {
        let arguments = std::iter::once(&"program").chain(arguments);
        Program::parse_from(arguments).command.run(options)
    }

    /// An empty folder with an empty bundle `kb` in it.
    fn folder(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("kb")).unwrap();
        folder
    }

    fn text(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    /// The index that a command says is missing.
    fn missing(result: Result<String, CommandError>) -> PathBuf {
        let error = result.unwrap_err();
        assert_eq!(error.to_problem().exit_code, Some(2));
        let said = error.to_string();
        let (_, rest) = said.split_once("there is no index '").unwrap();
        rest.split_once("';").unwrap().0.into()
    }

    #[test]
    fn the_folder_for_indexes_comes_before_the_configured_one() {
        let folder = folder("data-dir");
        let (kb, config) = (folder.join("kb"), folder.join("config.toml"));
        std::fs::write(&config, "index_dir = 'configured'").unwrap();
        let given = Options {
            data_dir: Some(folder.join("given")),
            ..Options::default()
        };
        // Every command that reads the index of a bundle.
        let commands: [&[&str]; 9] = [
            &["search", text(&kb), "What?"],
            &["impact", text(&kb), "a"],
            &["connect", text(&kb), "a", "--to", "b"],
            &["changes", text(&kb), "--since", "2026-01-01"],
            &["gaps", text(&kb)],
            &["serve", text(&kb), "--stdio", "--log-level", "off"],
            &["entities", "merges", text(&kb)],
            &["entities", "accept", text(&kb), "m"],
            &["entities", "unmerge", text(&kb), "m"],
        ];
        for command in commands {
            let command = [command, &["--config", text(&config)]].concat();
            let file = missing(run(&Options::default(), &command));
            assert_eq!(file.parent(), Some(folder.join("configured").as_path()));
            let file = missing(run(&given, &command));
            assert_eq!(file.parent(), Some(folder.join("given").as_path()));

            // An index that is named is used where it is.
            let named = folder.join("named.db");
            let command = [command.as_slice(), &["--index", text(&named)]].concat();
            assert_eq!(missing(run(&given, &command)), named);
        }

        let list = ["entities", "merges", text(&kb)];
        let file = missing(run(&given, &list));
        drop(Index::create(&file).unwrap());
        let answer = run(&given, &list).unwrap();
        assert_eq!(answer, "No two entities look like one.\n");
    }

    /// The only test here that sets the folder, which holds for the process.
    #[test]
    fn the_folder_for_models_is_used_or_refused() {
        let folder = folder("cache-dir");
        let kept_in = |name: &str| Options {
            cache_dir: Some(folder.join(name)),
            ..Options::default()
        };
        let named = folder.join("named.db");
        let command = ["entities", "merges", "--index", text(&named)];
        for _ in 0..2 {
            assert_eq!(missing(run(&kept_in("one"), &command)), named);
        }
        let models = mif_core::Folders::load().unwrap().models().unwrap();
        assert_eq!(models, folder.join("one").join("models"));

        let error = run(&kept_in("other"), &command).unwrap_err();
        assert!(error.to_string().contains("already kept in"), "{error}");
        assert_eq!(error.to_problem().exit_code, Some(2));
    }

    #[test]
    #[ignore = "loads the embedding model"]
    fn an_answer_is_json_when_the_program_asks_for_it() {
        let folder = folder("format");
        let kb = folder.join("kb");
        let document = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                        created: 2026-01-01T00:00:00Z\ntitle: Pump\n---\n\n# Pump\n\nIt is new.\n";
        std::fs::write(kb.join("pump.md"), document).unwrap();
        // Two documents about one valve, for the commands of `entities`.
        for n in [2, 3] {
            let valve = format!(
                "---\nid: 00000000-0000-4000-8000-00000000000{n}\ntype: semantic\n\
                 created: 2026-01-01T00:00:00Z\ntitle: Valve {n}\nentity:\n  name: Valve\n  \
                 entity_type: part\n---\n\n# Valve {n}\n\nIt is open.\n"
            );
            std::fs::write(kb.join(format!("valve-{n}.md")), valve).unwrap();
        }
        let of = |format| Options {
            data_dir: Some(folder.join("given")),
            cache_dir: mif_core::Folders::load().unwrap().cache,
            format,
        };
        let index = ["index", text(&kb), "--log-level", "off"];
        run(&of(None), &index).unwrap();
        let list = run(&of(None), &["entities", "merges", text(&kb), "--json"]).unwrap();
        let list: serde_json::Value = serde_json::from_str(&list).unwrap();
        let merge = list["merges"][0]["merge_id"].as_str().unwrap();
        let commands: [&[&str]; 9] = [
            &index,
            &["search", text(&kb), "Is the pump new?"],
            &["impact", text(&kb), "Pump"],
            &["connect", text(&kb), "Pump", "--to", "pump.md"],
            &["changes", text(&kb), "--since", "2026-01-01"],
            &["gaps", text(&kb)],
            &["entities", "merges", text(&kb)],
            &["entities", "accept", text(&kb), merge],
            &["entities", "unmerge", text(&kb), merge],
        ];
        for command in commands {
            let is_json = |format, command: &[&str]| {
                let answer = run(&of(format), command).unwrap();
                serde_json::from_str::<serde_json::Value>(&answer).is_ok()
            };
            assert!(is_json(Some(OutputFormat::Json), command), "{command:?}");
            assert!(!is_json(None, command), "{command:?}");
            assert!(!is_json(Some(OutputFormat::Pretty), command), "{command:?}");
            let own = [command, &["--json"]].concat();
            assert!(is_json(Some(OutputFormat::Pretty), &own), "{command:?}");
        }
    }
}
