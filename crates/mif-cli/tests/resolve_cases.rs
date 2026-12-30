//! `validate --resolve` on the shared cases of the ontology check: it reports what each
//! case expects of the links, by the same rules as every other check of links.

#[cfg(test)]
mod resolve_cases {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use serde_json::Value;

    /// The codes that are about a link, and the words of `validate --resolve` for each.
    const WORDS: [(&str, &str); 4] = [
        (
            "undeclared-relationship",
            "nothing declares the relationship",
        ),
        ("forbidden-source", "' cannot start from the entity type"),
        ("forbidden-target", "' cannot lead to the entity type"),
        ("missing-target", "unresolved link -> "),
    ];

    fn yaml(text: &str) -> Value {
        serde_norway::from_str(text).unwrap()
    }

    fn documents(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(documents(&path));
            } else if path.extension().is_some_and(|ext| ext == "md") {
                found.push(path);
            }
        }
        found
    }

    /// The codes that the case expects for the links of the record `id`.
    fn expected(case: &Path, id: &str) -> Vec<String> {
        let stated = yaml(&std::fs::read_to_string(case.join("expected.yaml")).unwrap());
        let problems = stated["problems"].as_array().unwrap().iter();
        let of_record = problems.filter(|one| one["record"] == id);
        let codes = of_record.map(|one| one["code"].as_str().unwrap().to_owned());
        let mut codes: Vec<String> = codes
            .filter(|code| WORDS.iter().any(|(known, _)| known == code))
            .collect();
        codes.sort();
        codes
    }

    fn reported(case: &Path, file: &Path) -> Vec<String> {
        let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
            .args(["validate", "--resolve", "--bundle"])
            .arg(case.join("records"))
            .arg("--ontologies-dir")
            .arg(case.join("ontologies"))
            .arg(file)
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {errors}", file.display());
        let all = format!("{text}\n{errors}");
        let codes = all.lines().flat_map(|line| {
            let known = WORDS.iter().filter(|(_, words)| line.contains(words));
            known.map(|(code, _)| (*code).to_owned())
        });
        let mut codes: Vec<String> = codes.collect();
        codes.sort();
        codes
    }

    #[test]
    fn every_link_of_a_shared_case_is_judged_as_the_case_expects() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cases = root.join("../../fixtures/ontology-check/cases");
        let cases = std::fs::read_dir(cases).unwrap();
        let cases = cases.map(|case| case.unwrap().path());
        let files = cases.flat_map(|case| {
            let files = documents(&case.join("records")).into_iter();
            files.map(move |file| (case.clone(), file))
        });
        let mut faults = Vec::new();
        let mut with_problems = 0;
        for (case, file) in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let frontmatter = yaml(text.split("---\n").nth(1).unwrap());
            let expected = expected(&case, frontmatter["id"].as_str().unwrap());
            let reported = reported(&case, &file);
            with_problems += usize::from(!expected.is_empty());
            if reported != expected {
                let file = file.display();
                faults.push(format!("{file}: {reported:?}, and not {expected:?}"));
            }
        }
        assert!(with_problems > 20, "{with_problems}");
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}
