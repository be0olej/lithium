//! Normalize short declarations before the existing const and scope checks.
use crate::constructs::tokens;

fn identifier(word: &str) -> bool {
    word.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && !matches!(
            word,
            "and"
                | "break"
                | "do"
                | "else"
                | "elseif"
                | "end"
                | "false"
                | "for"
                | "function"
                | "if"
                | "in"
                | "local"
                | "nil"
                | "not"
                | "or"
                | "repeat"
                | "return"
                | "then"
                | "true"
                | "until"
                | "while"
        )
}

pub fn lower(source: &str) -> Result<String, String> {
    if !source.contains("let") && !source.contains(":=") {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let word = |i: usize| ts.get(i).map_or("", |t| t.1);
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for (i, &(offset, token)) in ts.iter().enumerate() {
        let prev = word(i.wrapping_sub(1));
        if token == "let"
            && !matches!(
                prev,
                "." | ":" | "if" | "elseif" | "while" | "local" | "function"
            )
        {
            let mutable = word(i + 1) == "mut" && identifier(word(i + 2));
            let name = i + 1 + usize::from(mutable);
            if !identifier(word(name))
                || !matches!(word(name + 1), ":" | "=")
                || word(name + 2) == "="
                || source[offset..ts[name].0].contains('\n')
            {
                continue;
            }
            output.push_str(&source[cursor..offset]);
            output.push_str(if mutable { "local" } else { "const" });
            cursor = if mutable { ts[i + 1].0 + 3 } else { offset + 3 };
        } else if token == ":" && source[offset..].starts_with(":=") {
            let error = || {
                format!(
                    "line {}: expected a list of names before :=",
                    source[..offset].matches('\n').count() + 1
                )
            };
            if !identifier(prev) {
                return Err(error());
            }
            let mut first = i - 1;
            while first >= 2 && word(first - 1) == "," {
                if !identifier(word(first - 2)) {
                    return Err(error());
                }
                first -= 2;
            }
            if ts[first].0 < cursor
                || matches!(
                    word(first.wrapping_sub(1)),
                    "." | ":" | "," | "local" | "const"
                )
            {
                return Err(error());
            }
            output.push_str(&source[cursor..ts[first].0]);
            output.push_str("local ");
            output.push_str(&source[ts[first].0..offset]);
            output.push('=');
            cursor = offset + 2;
        }
    }
    output.push_str(&source[cursor..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_declarations() {
        let s = lower("x := 1; y,z := x, 3\nif y then a := z end").unwrap();
        assert_eq!(
            s,
            "local x = 1; local y,z = x, 3\nif y then local a = z end"
        );
        mlua::Compiler::new().compile(s).unwrap();
        for bad in ["obj.key := 1", "a[1] := 1", ":= 1", "local x := 1"] {
            assert!(lower(bad).is_err());
        }
    }
    #[test]
    fn let_uses_existing_const_checks() {
        let s = lower("let x: number = 42\nlet mut y: number = x\ny += 1").unwrap();
        assert_eq!(s, "const x: number = 42\nlocal y: number = x\ny += 1");
        let code = crate::modules::lower(&s).unwrap();
        mlua::Compiler::new().compile(code).unwrap();
        assert!(crate::modules::lower(&lower("let x = 1\nx = 2").unwrap()).is_err());
    }
    #[test]
    fn contextual_keywords_and_literals() {
        let s = "local let = 'let x = 1' -- y := 2\nif let x = lookup() then print([[a := b]]) end\nlet = 3\nlocal x = let\ny = 4";
        assert_eq!(lower(s).unwrap(), s);
    }
}
