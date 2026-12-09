//! Writing freedesktop.org desktop entries (`.desktop` files), which Linux desktops read for
//! their app menus (startmenu.rs) and for what starts at login (autostart.rs).

/// One argument of an `Exec` line: quoted when it has to be, with the escapes the Desktop Entry
/// Specification asks for (`%` doubled; `"`, `` ` ``, `$` and `\` escaped inside quotes; and,
/// the line being a string value, each backslash written twice).
pub fn exec_arg(arg: &str) -> String {
    let arg = arg.replace('%', "%%");
    let reserved = |c: char| c.is_whitespace() || "\"'\\><~|&;$*?#()`".contains(c);
    let quoted = if arg.chars().any(reserved) {
        let mut out = String::from("\"");
        for c in arg.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('"');
        out
    } else {
        arg
    };
    quoted.replace('\\', "\\\\")
}

/// A string value (`Name=`, `Comment=`): on one line, its backslashes written twice.
pub fn value(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "").replace('\t', "\\t")
}

/// The value of `key` in the `[Desktop Entry]` group of a desktop entry's text, as written.
pub fn get<'a>(entry: &'a str, key: &str) -> Option<&'a str> {
    let mut in_group = false;
    for line in entry.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_group = line == "[Desktop Entry]";
        } else if in_group {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_arguments_are_quoted_when_needed() {
        assert_eq!(exec_arg("/home/me/Apps/hub.AppImage"), "/home/me/Apps/hub.AppImage");
        assert_eq!(exec_arg("/home/me/My Apps/hub"), r#""/home/me/My Apps/hub""#);
        assert_eq!(exec_arg("/opt/100%/hub"), "/opt/100%%/hub");
        assert_eq!(exec_arg("/a $b/c"), r#""/a \\$b/c""#);
        assert_eq!(exec_arg(r#"/a"b"#), r#""/a\\"b""#);
        assert_eq!(exec_arg(r"/a\b"), r#""/a\\\\b""#);
        assert_eq!(exec_arg("--launch"), "--launch");
    }

    #[test]
    fn values_stay_on_one_line() {
        assert_eq!(value("Read\nstories"), r"Read\nstories");
        assert_eq!(value(r"a\b"), r"a\\b");
    }

    #[test]
    fn reads_keys_of_the_main_group() {
        let entry = "# x\n[Desktop Entry]\nName=PSP-Journal\nExec=hub --launch read\n[Desktop Action New]\nName=Other\n";
        assert_eq!(get(entry, "Name"), Some("PSP-Journal"));
        assert_eq!(get(entry, "Exec"), Some("hub --launch read"));
        assert_eq!(get(entry, "Icon"), None);
    }
}
