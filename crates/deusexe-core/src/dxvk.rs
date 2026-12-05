//! Keeps an optional `dxvk.conf` in sync with the frame limiter, matching
//! `CFixApp::UpdateDXVKConfig` including commented-out default lines.

pub const KEYS: [&str; 2] = ["dxgi.maxFrameRate", "d3d9.maxFrameRate"];

/// Rewrites (or appends) both rate keys. Commented-out keys are activated,
/// because DXVK ships them commented out and they would otherwise be ignored.
pub fn update(content: &str, fps: i64) -> String {
    let value = fps.max(0).to_string();
    let dominant_eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut found = [false; 2];
    let mut out = String::with_capacity(content.len() + 64);

    let mut pos = 0;
    while pos < content.len() {
        let nl = content[pos..].find('\n').map(|i| pos + i);
        let mut body_end = nl.unwrap_or(content.len());
        let term = match nl {
            Some(_) if body_end > pos && content.as_bytes()[body_end - 1] == b'\r' => {
                body_end -= 1;
                "\r\n"
            }
            Some(_) => "\n",
            None => "",
        };
        let body = &content[pos..body_end];

        if let Some(k) = match_key(body) {
            out.push_str(KEYS[k]);
            out.push_str(" = ");
            out.push_str(&value);
            out.push_str(term);
            found[k] = true;
        } else {
            out.push_str(body);
            out.push_str(term);
        }

        pos = match nl {
            Some(i) => i + 1,
            None => content.len(),
        };
    }

    for (k, key) in KEYS.iter().enumerate() {
        if !found[k] {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(dominant_eol);
            }
            out.push_str(key);
            out.push_str(" = ");
            out.push_str(&value);
            out.push_str(dominant_eol);
        }
    }

    out
}

fn match_key(line: &str) -> Option<usize> {
    let mut rest = line.trim_start_matches([' ', '\t']);
    if let Some(after_hash) = rest.strip_prefix('#') {
        rest = after_hash.trim_start_matches([' ', '\t']);
    }
    for (i, key) in KEYS.iter().enumerate() {
        if let Some(after) = rest.strip_prefix(key) {
            let after = after.trim_start_matches([' ', '\t']);
            if after.starts_with('=') {
                return Some(i);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activates_commented_and_keeps_layout() {
        let input = "# dxgi.maxFrameRate = 0\r\n#d3d9.maxFrameRate=0\r\nother=1\r\n";
        let out = update(input, 144);
        assert_eq!(
            out,
            "dxgi.maxFrameRate = 144\r\nd3d9.maxFrameRate = 144\r\nother=1\r\n"
        );
    }

    #[test]
    fn appends_missing_keys_with_dominant_eol() {
        let out = update("a=1\r\n", 60);
        assert_eq!(
            out,
            "a=1\r\ndxgi.maxFrameRate = 60\r\nd3d9.maxFrameRate = 60\r\n"
        );
    }

    #[test]
    fn ignores_similar_keys() {
        let out = update("dxgi.maxFrameRateExtra = 30\n", 60);
        assert!(out.starts_with("dxgi.maxFrameRateExtra = 30\n"));
        assert!(out.contains("dxgi.maxFrameRate = 60"));
    }

    #[test]
    fn last_line_without_newline_stays_that_way() {
        let out = update("dxgi.maxFrameRate=1", 30);
        assert_eq!(out, "dxgi.maxFrameRate = 30\nd3d9.maxFrameRate = 30\n");
    }
}
