//! Resolve package imports without reading or executing a package at build time.
use std::collections::BTreeMap;

/// Alias (without @) to its runtime location and optional editor directory.
pub type Roots = BTreeMap<String, Root>;

#[derive(Debug, serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Root {
    Mount(String),
    Folder { mount: String, path: String },
}

fn defaults(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "wally" => ("ReplicatedStorage.Packages", "Packages"),
        "wally-server" => ("ServerScriptService.ServerPackages", "ServerPackages"),
        "pesde" => ("ReplicatedStorage.roblox_packages", "roblox_packages"),
        "pesde-server" => (
            "ServerScriptService.roblox_server_packages",
            "roblox_server_packages",
        ),
        _ => return None,
    })
}

pub fn directory<'a>(roots: &'a Roots, key: &str) -> Option<&'a str> {
    match roots.get(key) {
        Some(Root::Folder { path, .. }) => Some(path),
        _ => defaults(key).map(|(_, path)| path),
    }
}

fn component(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b' '))
}

pub(crate) fn resolve(literal: &str, roots: &Roots) -> Result<String, String> {
    let path = &literal[1..literal.len() - 1];
    let Some(alias) = path.strip_prefix('@') else {
        return Ok(literal.into());
    };
    let (key, tail) = alias.split_once('/').unwrap_or((alias, ""));
    let base = match roots.get(key) {
        Some(Root::Mount(mount) | Root::Folder { mount, .. }) => mount.as_str(),
        None => match defaults(key) {
            Some((mount, _)) => mount,
            None => return Ok(literal.into()),
        },
    };
    let mut folders = base.split('.');
    let service = folders.next().unwrap_or_default();
    if !component(service) {
        return Err(format!("invalid service for @{key}"));
    }
    let mut target = format!(r#"game:GetService("{service}")"#);
    for part in folders.chain(tail.split('/')) {
        if !component(part) {
            return Err(format!("invalid package path {path} for root {base}"));
        }
        target.push_str(&format!(r#"["{part}"]"#));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile, compile_with_packages};
    #[test]
    fn wally_module_value() {
        let code = compile(
            r#"import Helpers from "@wally/Helpers"
import { double as twice, type Value } from '@wally/Helpers'
import * as Store from "@wally-server/Store"
return Helpers.double(2) + twice(Store.get())"#,
        )
        .unwrap();
        let lua = mlua::Lua::new();
        lua.load(
            r#"
        local services = {
            ReplicatedStorage = { Packages = { Helpers = {double = function(n) return 2*n end} } },
            ServerScriptService = {ServerPackages = {Store = {get = function() return 5 end}}}
        }
        game = {GetService = function(_,service) return services[service] end}
        require = function(module) return module end
        "#,
        )
        .exec()
        .unwrap();
        assert_eq!(lua.load(code).eval::<i32>().unwrap(), 14);
    }

    #[test]
    fn override_root_and_preserve_plain_require() {
        let cfg = Roots::from([(
            "wally".into(),
            Root::Mount("ReplicatedStorage.Vendor".into()),
        )]);
        let code = compile_with_packages(
            r#"import X from "@wally/UI/Widgets"
local y = require(script.Parent.Other)
return X"#,
            &cfg,
        )
        .unwrap();
        assert!(code.contains(
            r#"require(game:GetService("ReplicatedStorage")["Vendor"]["UI"]["Widgets"])"#
        ));
        assert!(code.contains("require(script.Parent.Other)"));
        assert!(compile("import X from '@wally/../foo'").is_err());
        assert!(compile("import X from '@wally/X'\nX = 42").is_err());
        assert!(
            compile("import X from './X'")
                .unwrap()
                .contains("require('./X')")
        );
    }
}
