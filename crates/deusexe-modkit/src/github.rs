//! Reads a repository's releases from the GitHub API and picks the asset to
//! download. Nothing here writes to disk; callers verify before installing.

use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
    #[serde(default)]
    pub size: u64,
    /// `sha256:<hex>` as GitHub reports it for the uploaded file.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// `owner/name` made only of the characters GitHub allows, so a repo string
/// can never reshape the API URL.
pub fn valid_repo(repo: &str) -> bool {
    let ok = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    matches!(repo.split_once('/'), Some((owner, name)) if ok(owner) && ok(name))
}

pub fn parse_releases(json: &str) -> Result<Vec<Release>, String> {
    serde_json::from_str(json).map_err(|e| format!("unexpected GitHub reply: {e}"))
}

fn fetch_releases(repo: &str) -> Result<Vec<Release>, String> {
    if !valid_repo(repo) {
        return Err(format!("invalid repository name: {repo}"));
    }
    let body = ureq::get(&format!(
        "https://api.github.com/repos/{repo}/releases?per_page=15"
    ))
    .set("User-Agent", "deusexe-launcher")
    .set("Accept", "application/vnd.github+json")
    .timeout(Duration::from_secs(30))
    .call()
    .map_err(|e| match e {
        ureq::Error::Status(403 | 429, _) => {
            "GitHub is rate limiting this connection; try again in a few minutes".to_owned()
        }
        ureq::Error::Status(404, _) => format!("{repo} has no releases"),
        ureq::Error::Status(code, _) => format!("GitHub returned HTTP {code}"),
        ureq::Error::Transport(t) => format!("could not reach GitHub: {t}"),
    })?
    .into_string()
    .map_err(|e| format!("could not read GitHub's reply: {e}"))?;
    parse_releases(&body)
}

/// Newest release that actually carries an asset `asset_ok` accepts; repos
/// that publish console or phone builds as their latest tag still resolve.
pub fn latest_with_asset(
    repo: &str,
    allow_prerelease: bool,
    asset_ok: &dyn Fn(&str) -> bool,
) -> Result<(Release, Asset), String> {
    let releases = fetch_releases(repo)?;
    releases
        .into_iter()
        .filter(|r| !r.draft && (allow_prerelease || !r.prerelease))
        .find_map(|r| {
            let asset = r.assets.iter().find(|a| asset_ok(&a.name))?.clone();
            Some((r, asset))
        })
        .ok_or_else(|| format!("{repo} has no download for this system"))
}

pub fn pick_release(releases: Vec<Release>, allow_prerelease: bool) -> Option<Release> {
    releases
        .into_iter()
        .find(|r| !r.draft && (allow_prerelease || !r.prerelease) && !r.assets.is_empty())
}

/// Assets are only fetched from GitHub's own hosts.
pub fn trusted_url(url: &str) -> bool {
    url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
      {"tag_name":"v2","prerelease":true,"draft":false,"assets":[{"name":"a-windows.zip","browser_download_url":"https://github.com/o/r/releases/download/v2/a-windows.zip","size":10}]},
      {"tag_name":"v1","prerelease":false,"draft":false,"assets":[{"name":"a-windows.zip","browser_download_url":"https://github.com/o/r/releases/download/v1/a-windows.zip","size":9}]}
    ]"#;

    #[test]
    fn prereleases_are_skipped_unless_allowed() {
        let all = parse_releases(SAMPLE).unwrap();
        assert_eq!(pick_release(all.clone(), false).unwrap().tag, "v1");
        assert_eq!(pick_release(all, true).unwrap().tag, "v2");
    }

    #[test]
    fn repo_names_cannot_reshape_the_url() {
        assert!(valid_repo("JuggyMcNutty/DXEngine"));
        assert!(!valid_repo("a/b/c"));
        assert!(!valid_repo("../x"));
        assert!(!valid_repo("a/b?x=1"));
    }

    #[test]
    fn only_github_hosts_are_trusted() {
        assert!(trusted_url(
            "https://github.com/o/r/releases/download/v1/a.zip"
        ));
        assert!(!trusted_url("https://evil.example/github.com/a.zip"));
        assert!(!trusted_url("http://github.com/a.zip"));
    }
}
