use serde::Serialize;
use std::{
    io::{self, Error},
    path::Path,
};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub name: String,
    pub class_name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub file_paths: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}
impl Node {
    pub fn new(name: &str, class: &str) -> Self {
        Self {
            name: name.into(),
            class_name: class.into(),
            file_paths: vec![],
            children: vec![],
        }
    }
    pub fn insert(&mut self, relative: &Path, path: &Path) -> io::Result<()> {
        let mut node = self;
        for segment in relative.parent().unwrap_or(Path::new("")).iter() {
            node = node.child(&segment.to_string_lossy());
        }
        let stem = relative
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::other("invalid script name"))?;
        let (name, class) = if let Some(n) = stem.strip_suffix(".server") {
            (n, "Script")
        } else if let Some(n) = stem.strip_suffix(".client") {
            (n, "LocalScript")
        } else {
            (stem, "ModuleScript")
        };
        if name != "init" {
            node = node.child(name);
        }
        if !node.file_paths.is_empty() {
            return Err(Error::other(format!(
                "duplicate instance for {} and {}",
                node.file_paths[0],
                path.display()
            )));
        }
        node.class_name = class.into();
        node.file_paths
            .push(path.to_string_lossy().replace('\\', "/"));
        Ok(())
    }
    fn child(&mut self, name: &str) -> &mut Node {
        let i = self
            .children
            .binary_search_by(|c| c.name.as_str().cmp(name))
            .unwrap_or_else(|i| {
                self.children.insert(i, Node::new(name, "Folder"));
                i
            });
        &mut self.children[i]
    }
}
pub fn generate<'a>(
    name: &str,
    mount: &str,
    source: &Path,
    files: impl IntoIterator<Item = &'a Path>,
) -> io::Result<Node> {
    let mut root = Node::new(name, "DataModel");
    let mut service = Node::new(mount, mount);
    for file in files {
        let relative = file.strip_prefix(source).map_err(Error::other)?;
        if relative.parent() == Some(Path::new(""))
            && matches!(
                relative.file_stem().and_then(|s| s.to_str()),
                Some("init" | "init.server" | "init.client")
            )
        {
            return Err(Error::other(
                "put init scripts in a subfolder of the service",
            ));
        }
        service.insert(relative, file)?;
    }
    root.children.push(service);
    Ok(root)
}
#[test]
fn nested() {
    let files = [
        "src/A/init.lithlu",
        "src/A/B.client.lithlu",
        "src/C.server.lithlu",
    ]
    .map(Path::new);
    let root = generate("Game", "Workspace", Path::new("src"), files).unwrap();
    let nodes = &root.children[0].children;
    assert_eq!(nodes[0].class_name, "ModuleScript");
    assert_eq!(nodes[0].children[0].class_name, "LocalScript");
    assert_eq!(nodes[1].class_name, "Script");
}
