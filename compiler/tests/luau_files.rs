use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Project(PathBuf);

impl Project {
    fn new(test: &str, output: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("lithium-mixed-{}-{test}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let project = Self(root);
        project.put(
            "lithium.toml",
            &format!(
                r#"source = "src"
output = "{output}"
sourcemap = "sourcemap.json"
name = "Game"
mount = "ReplicatedStorage"
"#
            ),
        );
        project
    }
    fn put(&self, path: &str, contents: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_lithium"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn mixed_build_preserves_vanilla_source_and_maps_original_paths() {
    let p = Project::new("mixed", "out");
    let vanilla = "\u{feff}--!nonstrict\r\n-- café\r\nreturn false\r\n";
    p.put("src/Widgets/init.luau", vanilla);
    p.put("src/Widgets/Menu.client.luau", "print('menu')");
    p.put("src/Widgets/Server.server.lithlu", "const X = 1");
    for _ in 0..2 {
        let result = p.run(&["build"]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert_eq!(
        fs::read(p.0.join("out/Widgets/init.luau")).unwrap(),
        vanilla.as_bytes()
    );
    assert_eq!(
        p.run(&["compile", "src/Widgets/init.luau"]).stdout,
        vanilla.as_bytes()
    );
    assert!(
        fs::read_to_string(p.0.join("out/Widgets/Server.server.luau"))
            .unwrap()
            .contains("local X = 1")
    );
    let map: serde_json::Value =
        serde_json::from_slice(&fs::read(p.0.join("sourcemap.json")).unwrap()).unwrap();
    let widgets = &map["children"][0]["children"][0];
    assert_eq!(widgets["className"], "ModuleScript");
    assert_eq!(widgets["filePaths"][0], "src/Widgets/init.luau");
    assert_eq!(widgets["children"][0]["className"], "LocalScript");
    assert_eq!(widgets["children"][1]["className"], "Script");
}

#[test]
fn collisions_fail_before_writing() {
    let p = Project::new("collision", "out");
    p.put("src/Name.luau", "return 1");
    p.put("src/Name.lithlu", "return 2");
    for command in ["build", "check", "sourcemap"] {
        let result = p.run(&[command]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("duplicate instance"));
    }
    assert!(!p.0.join("out/Name.luau").exists());
    assert!(!p.0.join("sourcemap.json").exists());
}

#[test]
fn output_in_source_is_rejected() {
    let p = Project::new("overlap", "src");
    p.put("src/Entry.lithlu", "const n = 1");
    assert!(!p.run(&["build"]).status.success());
    assert!(!p.0.join("src/Entry.luau").exists());
}

#[test]
fn root_init_is_rejected_for_vanilla_scripts() {
    let p = Project::new("init", "out");
    p.put("src/init.client.luau", "return nil");
    assert!(!p.run(&["sourcemap"]).status.success());
}

#[test]
fn package_mapping_matches_cli_and_build() {
    let p = Project::new("aliases", "out");
    let config = p.0.join("lithium.toml");
    let mut settings = fs::read_to_string(&config).unwrap();
    settings.push_str(
        r#"
[packages]
vendor = { path = "deps", mount = "ReplicatedStorage.Libraries" }
"#,
    );
    fs::write(config, settings).unwrap();
    p.put(
        "src/main.lithlu",
        r#"import UI from "@pesde/UI"
import Tool from "@vendor/Tool"
return { UI = UI, Tool = Tool }"#,
    );
    let build = p.run(&["build"]);
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let output = fs::read_to_string(p.0.join("out/main.luau")).unwrap();
    assert!(output.contains(r#"game:GetService("ReplicatedStorage")["Libraries"]["Tool"]"#));
    assert!(output.contains(r#"["roblox_packages"]["UI"]"#));
    assert_eq!(
        p.run(&["compile", "src/main.lithlu"]).stdout,
        output.as_bytes()
    );
}
