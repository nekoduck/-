//! API keys: the environment first, then `~/.config/streetmind/keys.env`. Keys are never logged or stored.

use std::path::PathBuf;

pub(crate) struct Keys {
    pub jev: Option<String>,
    pub claude: Option<String>,
}

pub(crate) fn load() -> Keys {
    // The home folder is `HOME` on Linux and macOS, `USERPROFILE` on Windows.
    let file = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".config").join("streetmind").join("keys.env"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_env_file(&t))
        .unwrap_or_default();
    let get = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| std::env::var(n).ok().filter(|v| !v.trim().is_empty()))
            .or_else(|| names.iter().find_map(|n| file.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone())))
            .map(|v| v.trim().to_string())
    };
    Keys { jev: get(&["JEV_API_KEY", "TYPESAFE_API_KEY"]), claude: get(&["ANTHROPIC_API_KEY"]) }
}

/// Lines of the form `export NAME=value` (the `export` and quotes are optional).
fn parse_env_file(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else { continue };
        let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
        if !name.trim().is_empty() && !value.is_empty() {
            out.push((name.trim().to_string(), value.to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn env_file_lines() {
        let v = super::parse_env_file("# c\nexport A_KEY=abc\nB_KEY='d e'\n\nexport EMPTY=\n");
        assert_eq!(v, vec![("A_KEY".to_string(), "abc".to_string()), ("B_KEY".to_string(), "d e".to_string())]);
    }
}
