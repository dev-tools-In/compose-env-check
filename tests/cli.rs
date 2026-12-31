use std::{fs, process::Command};
use tempfile::TempDir;

struct Project(TempDir);
impl Project {
    fn new(yaml: &str) -> Self {
        let p = Self(tempfile::tempdir().unwrap());
        p.write("compose.yaml", yaml);
        p
    }
    fn write(&self, name: &str, body: &str) {
        fs::write(self.0.path().join(name), body).unwrap();
    }
    fn check(&self, args: &[&str], exit: i32) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_compose-env-check"))
            .current_dir(self.0.path())
            .env("FROM_SHELL", "hidden-value")
            .args(args)
            .output()
            .unwrap();
        let both = format!(
            "{}{}",
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap()
        );
        assert!(!both.contains("hidden-value"));
        assert_eq!(out.status.code(), Some(exit), "{both}");
        both
    }
}

#[test]
fn reports_values_only_and_ignores_runtime_dollars() {
    let p = Project::new(
        "services:\n  api:\n    env_file: runtime.env\n    image: demo:${TAG} # $COMMENT\n    labels: {'$KEY': '$$HOST'}\n    command: ['echo', '$$HOME', '$PORT']\n",
    );
    p.write("runtime.env", "TAG=hidden-value");
    let out = p.check(&["--no-shell"], 1);
    assert!(
        out.contains("compose.yaml:4")
            && out.contains("TAG")
            && out.contains("PORT")
            && out.contains("env_file"),
        "{out}"
    );
    for key in ["COMMENT", "KEY", "HOME", "HOST"] {
        assert!(!out.contains(key));
    }
}
#[test]
fn selects_nested_branches_and_distinguishes_blank() {
    let p = Project::new(
        "x-test: '${A:-${B:-$C}} ${A-$D} ${A+$E} ${A:+$F} ${A?ok} ${A:?hidden-value} ${B:+$G} ${B:-$H}'",
    );
    p.write(".env", "A=\nB=yes");
    let json = p.check(&["--no-shell", "--json"], 1);
    let rows: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    let names: Vec<_> = rows
        .iter()
        .map(|r| r["variable"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["E", "A", "G"]);
    assert_eq!(rows[1]["kind"], "required_empty");
}
#[test]
fn file_order_shell_precedence_and_isolation() {
    let p = Project::new("x: '${FROM_SHELL:?} $DEFAULT'");
    p.write(".env", "DEFAULT=yes");
    p.write("one", "FROM_SHELL=\nDEFAULT=one");
    p.write("two", "export FROM_SHELL = 'two' # comment");
    p.check(&[], 0);
    p.check(&["--no-shell"], 1);
    p.check(&["--env-file", "one"], 0);
    p.check(&["--no-shell", "--env-file", "one", "--env-file", "two"], 0);
    p.check(&["--no-shell", "--env-file", "two"], 1);
    p.check(&["--no-env-file"], 1);
}
#[test]
fn checks_each_input_and_preserves_anchor_location() {
    let p = Project::new("x: &base {image: '$NAME'}\nservices:\n  app: *base\n");
    p.write("second.yml", "x: '${SECRET:?hidden-value}'");
    let out = p.check(&["--no-shell", "-f", "compose.yaml", "-f", "second.yml"], 1);
    assert_eq!(out.matches("NAME").count(), 1);
    assert!(out.contains("second.yml:1") && out.contains("SECRET"));
}
#[test]
fn refuses_malformed_input_without_printing_values() {
    for yaml in [
        "x: [hidden-value",
        "x: '${BROKEN:-hidden-value'",
        "x: '${VAR/foo/hidden-value}'",
    ] {
        Project::new(yaml).check(&[], 2);
    }
    let p = Project::new("x: ok");
    p.check(&["--env-file", "absent"], 2);
    p.write(".env", "BAD='hidden-value");
    p.check(&[], 2);
}
#[test]
fn strict_and_dotenv_expansion() {
    let p = Project::new("x: '${LITERAL:?} ${NESTED:?} $EMPTY'");
    p.write(
        ".env",
        "\u{feff}LITERAL='$IGNORED'\r\nNESTED=\"${MISSING:-yes}\"\r\nEMPTY=\"\" # ignored\r\n",
    );
    p.check(&["--no-shell"], 0);
    assert!(p.check(&["--strict", "--no-shell"], 1).contains("EMPTY"));
}
