//! Binaryen's --minify-imports skips wasm-bindgen's relative namespaces.
//! Shorten only the pinned web target's function keys before wasm-opt checks
//! the result. Preserve module names, signatures, exports and all other sections.
use std::collections::BTreeMap;

fn length(input: &mut &[u8]) -> Option<usize> {
    let mut value = 0;
    for shift in (0..32).step_by(7) {
        let byte = *input.split_off_first()?;
        if shift == 28 && byte > 15 {
            return None;
        }
        value |= usize::from(byte & 127) << shift;
        if byte < 128 {
            return Some(value);
        }
    }
    None
}

fn field<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = length(input)?;
    input.split_off(..n)
}

fn write_length(out: &mut Vec<u8>, mut value: usize) {
    while value >= 128 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn shorten(name: &str, wasm: &[u8], glue: &str) -> Option<(Vec<u8>, String)> {
    let namespace = format!("./{name}_bg.js");
    let (before, rest) = glue.split_once("    const import0 = {\n")?;
    let (fields, after) = rest.split_once("\n    };")?;
    if !after.contains(&format!(r#""{namespace}": import0,"#)) {
        return None;
    }
    let mut keys = BTreeMap::new();
    let mut script = format!("{before}    const import0 = {{\n");
    for line in fields.lines() {
        let member = line.strip_prefix("        ")?;
        if member.starts_with([' ', '}']) || member == "__proto__: null," {
            script.push_str(line);
        } else {
            let (key, body) = member.split_once(": function(")?;
            let index = keys.len();
            if !key.starts_with("__w") || keys.insert(key.as_bytes(), index).is_some() {
                return None;
            }
            script.push_str(&format!("        i{index}: function({body}"));
        }
        script.push('\n');
    }
    script.push_str("    };");
    script.push_str(after);

    let mut input = wasm.strip_prefix(b"\0asm\x01\0\0\0\x01")?;
    field(&mut input)?; // type section
    input = input.strip_prefix(&[2])?;
    let mut binary = wasm[..wasm.len() - input.len()].to_vec();
    let mut imports = field(&mut input)?;
    let count = length(&mut imports)?;
    let mut compact = Vec::new();
    write_length(&mut compact, count);
    for _ in 0..count {
        let module = field(&mut imports)?;
        let alias = format!("i{}", keys.remove(field(&mut imports)?)?);
        if module != namespace.as_bytes() || *imports.split_off_first()? != 0 {
            return None;
        }
        write_length(&mut compact, module.len());
        compact.extend_from_slice(module);
        write_length(&mut compact, alias.len());
        compact.extend_from_slice(alias.as_bytes());
        compact.push(0);
        write_length(&mut compact, length(&mut imports)?);
    }
    if !imports.is_empty() || !keys.is_empty() || script.len() >= glue.len() {
        return None;
    }
    write_length(&mut binary, compact.len());
    binary.extend(compact);
    binary.extend_from_slice(input);
    (binary.len() < wasm.len()).then_some((binary, script))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WASM: &[u8] =
        b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x16\x01\x09./x_bg.js\x08__wbg_id\0\0";
    const GLUE: &str = r#"    const import0 = {
        __proto__: null,
        __wbg_id: function() {
            return "__wbg_id";
        },
    };
    return {
        "./x_bg.js": import0,
    };"#;

    #[test]
    fn only_the_matching_key_changes_on_both_sides() {
        let exports = b"\x07\x06\x01\x02id\0\0";
        let module = [WASM, exports].concat();
        let (binary, script) = shorten("x", &module, GLUE).unwrap();
        assert_eq!(&binary[..15], &WASM[..15]);
        assert_eq!(&binary[15..32], b"\x10\x01\x09./x_bg.js\x02i0\0\0");
        assert!(binary.ends_with(exports));
        assert_eq!(script, GLUE.replace("__wbg_id:", "i0:"));
    }

    #[test]
    fn aliases_follow_keys_even_when_the_module_orders_them_differently() {
        let module = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x31\x02\
                       \x0c./home_bg.js\x08__wbg_id\0\0\x0c./home_bg.js\x08__wbg_ab\0\0";
        let glue = GLUE.replace("./x_bg.js", "./home_bg.js").replace(
            "        __wbg_id:",
            "        __wbg_ab: function() {},\n        __wbg_id:",
        );
        let (binary, script) = shorten("home", module, &glue).unwrap();
        assert!(binary.ends_with(b"\x0c./home_bg.js\x02i1\0\0\x0c./home_bg.js\x02i0\0\0"));
        assert_eq!(
            script,
            glue.replace("__wbg_ab:", "i0:").replace("__wbg_id:", "i1:")
        );
        assert!(shorten("reading", module, &glue).is_none());
    }

    #[test]
    fn skip_unrecognised_or_incomplete_pairs() {
        for n in 0..WASM.len() {
            assert!(shorten("x", &WASM[..n], GLUE).is_none());
        }
        for other in [
            GLUE.replace("__wbg_id:", "__wbg_title:"),
            GLUE.replace("__proto__: null,", "__wbg_id: function() {},"),
            GLUE.replace("__proto__: null,", "i0: 1,"),
            GLUE.replace("./x_bg.js", "./y_bg.js"),
        ] {
            assert!(shorten("x", WASM, &other).is_none());
        }
        let mut module = WASM.to_owned();
        module[WASM.len() - 2] = 1; // table import
        assert!(shorten("x", &module, GLUE).is_none());
    }

    #[test]
    fn import_lengths_can_cross_a_byte_boundary() {
        let mut bytes = Vec::new();
        write_length(&mut bytes, 241);
        assert_eq!(bytes, [0xf1, 1]);
        assert_eq!(length(&mut &bytes[..]), Some(241));
        assert_eq!(length(&mut &[0xff, 0xff, 0xff, 0xff, 0x10][..]), None);
    }
}
