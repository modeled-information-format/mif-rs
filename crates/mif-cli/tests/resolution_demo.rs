//! `fixtures/resolution-demo/demo.sh`, which the tutorial
//! `docs/tutorials/resolve-and-check-a-bundle.md` uses, still shows what it says.

#[cfg(all(test, unix))]
mod resolution_demo {
    use std::path::Path;
    use std::process::Command;

    #[test]
    fn every_step_of_the_demo_gives_what_it_expects() {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/resolution-demo/demo.sh");
        let output = Command::new("bash")
            .arg(script)
            .arg(env!("CARGO_BIN_EXE_mif-cli"))
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{shown}");
        assert!(shown.ends_with("13 steps, 0 differences\n"), "{shown}");
    }
}
