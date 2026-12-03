//! repo-hygiene: reports stale remote branches without an open PR (playpilot H5: 14 days).
//! Only reads and opens/updates one `needs-owner` issue; never deletes remote branches (C1.3).
use std::collections::BTreeSet;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

const USAGE: &str = "usage: repo-hygiene --repo OWNER/NAME [--days N] [--issue]";
const ISSUE_TITLE: &str = "Repository hygiene: stale remote branches (H5)";
const DEFAULT_DAYS: u64 = 14;
const SECONDS_PER_DAY: i64 = 86_400;

pub fn run(args: &[String]) -> ExitCode {
    match parse(args).and_then(|o| check(&o)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("repo-hygiene: {e}");
            ExitCode::from(2)
        }
    }
}

struct Opts {
    repo: String,
    days: u64,
    issue: bool,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        repo: String::new(),
        days: DEFAULT_DAYS,
        issue: false,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--repo" => o.repo = it.next().cloned().ok_or("--repo needs a value")?,
            "--days" => {
                let raw = it.next().ok_or("--days needs a value")?;
                o.days = raw
                    .parse::<u64>()
                    .map_err(|_| format!("invalid --days value: {raw}"))?;
            }
            "--issue" => o.issue = true,
            _ => return Err(format!("unknown argument {a}; {USAGE}")),
        }
    }
    let valid = o.repo.split_once('/').is_some_and(|(a, b)| {
        let ok = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        ok(a) && ok(b)
    });
    if !valid {
        return Err(format!("bad or missing --repo; {USAGE}"));
    }
    Ok(o)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BranchInfo {
    name: String,
    sha: String,
    committed_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StaleBranch {
    name: String,
    sha: String,
    committed_at: String,
    age_days: u64,
}

fn check(o: &Opts) -> Result<bool, String> {
    let default_branch = gh_json(&format!("repos/{}", o.repo))?["default_branch"]
        .as_str()
        .unwrap_or("main")
        .to_owned();
    let open_prs = gh_json(&format!("repos/{}/pulls?state=open&per_page=100", o.repo))?;
    let mut open_heads = BTreeSet::new();
    if let Some(arr) = open_prs.as_array() {
        for pr in arr {
            if let Some(head) = pr["head"]["ref"].as_str() {
                open_heads.insert(head.to_owned());
            }
        }
    }
    let raw_branches = gh_json(&format!("repos/{}/branches?per_page=100", o.repo))?;
    let mut branches = Vec::new();
    if let Some(arr) = raw_branches.as_array() {
        for b in arr {
            let Some(name) = b["name"].as_str() else {
                continue;
            };
            if name == default_branch || open_heads.contains(name) {
                continue;
            }
            let detail = gh_json(&format!("repos/{}/branches/{name}", o.repo))?;
            let sha = detail["commit"]["sha"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(7)
                .collect();
            let committed_at = detail["commit"]["commit"]["committer"]["date"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            branches.push(BranchInfo {
                name: name.to_owned(),
                sha,
                committed_at,
            });
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("clock error: {e}"))?
        .as_secs() as i64;
    let stale = find_stale_branches(&branches, &default_branch, &open_heads, now, o.days);
    if stale.is_empty() {
        println!(
            "repo-hygiene: no remote branches without an open PR older than {} days",
            o.days
        );
        return Ok(true);
    }
    let body = render_report(&o.repo, &stale, o.days);
    print!("{body}");
    if o.issue {
        println!("repo-hygiene: {}", upsert_issue(&o.repo, &body)?);
        return Ok(true);
    }
    Ok(false)
}

fn find_stale_branches(
    branches: &[BranchInfo],
    default_branch: &str,
    open_pr_heads: &BTreeSet<String>,
    now_epoch: i64,
    threshold_days: u64,
) -> Vec<StaleBranch> {
    let mut out = Vec::new();
    for b in branches {
        if b.name == default_branch || open_pr_heads.contains(&b.name) {
            continue;
        }
        let Some(ts) = parse_iso8601_utc(&b.committed_at) else {
            continue;
        };
        let age_secs = now_epoch.saturating_sub(ts);
        let age_days = if age_secs <= 0 {
            0
        } else {
            (age_secs / SECONDS_PER_DAY) as u64
        };
        if age_days >= threshold_days {
            out.push(StaleBranch {
                name: b.name.clone(),
                sha: b.sha.clone(),
                committed_at: b.committed_at.clone(),
                age_days,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn render_report(repo: &str, stale: &[StaleBranch], days: u64) -> String {
    let mut s = format!(
        "The following remote branches have no open pull request and have been inactive for at least {days} days (playpilot H5). Agents never delete remote branches (shared automation rules C1.3); the owner can remove them once verified:\n\n"
    );
    for b in stale {
        s.push_str(&format!(
            "- `{}` (`{}`, last commit {}, {} days ago)\n",
            b.name, b.sha, b.committed_at, b.age_days
        ));
    }
    s.push_str("\nCleanup commands (from the owner's computer):\n```bash\n");
    for b in stale {
        s.push_str(&format!("git push origin --delete '{}'\n", b.name));
    }
    s.push_str("```\n\n");
    s.push_str(&format!(
        "This issue is updated weekly by `Repository hygiene` on `{repo}`; close it once the listed branches are removed.\n"
    ));
    s
}

/// Parses `YYYY-MM-DDTHH:MM:SSZ` into Unix epoch seconds without external crates.
fn parse_iso8601_utc(s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    if d.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut t = time.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next()?.parse().ok()?;
    let sec: i64 = t.next()?.split('.').next()?.parse().ok()?;
    if t.next().is_some() || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * SECONDS_PER_DAY + hour * 3600 + min * 60 + sec)
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn gh_json(path: &str) -> Result<Value, String> {
    let out = gh_run(
        &["api", "-H", "Accept: application/vnd.github+json", path],
        None,
    )?;
    serde_json::from_str(&out).map_err(|e| format!("gh api {path}: bad JSON: {e}"))
}

fn upsert_issue(repo: &str, body: &str) -> Result<String, String> {
    let list = gh_run(
        &[
            "issue",
            "list",
            "--repo",
            repo,
            "--state",
            "open",
            "--search",
            &format!("in:title \"{ISSUE_TITLE}\""),
            "--json",
            "number,title",
        ],
        None,
    )?;
    let open: Value = serde_json::from_str(&list).map_err(|e| format!("gh issue list: {e}"))?;
    let existing = open.as_array().and_then(|items| {
        items
            .iter()
            .find(|i| i["title"] == ISSUE_TITLE)
            .and_then(|i| i["number"].as_u64())
    });
    if let Some(n) = existing {
        let n = n.to_string();
        gh_run(
            &["issue", "edit", &n, "--repo", repo, "--body-file", "-"],
            Some(body),
        )?;
        return Ok(format!("updated issue #{n}"));
    }
    let url = gh_run(
        &[
            "issue",
            "create",
            "--repo",
            repo,
            "--title",
            ISSUE_TITLE,
            "--label",
            "needs-owner",
            "--body-file",
            "-",
        ],
        Some(body),
    )?;
    Ok(format!("opened {}", url.trim()))
}

fn gh_run(args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("gh")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("run gh: {e}"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes())
            .map_err(|e| format!("gh stdin: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gh {} failed: {}",
            args.iter().take(2).copied().collect::<Vec<_>>().join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso8601_utc_timestamps() {
        assert_eq!(parse_iso8601_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_iso8601_utc("2026-11-16T00:00:00Z"),
            Some(1_794_787_200)
        );
        assert_eq!(parse_iso8601_utc("invalid"), None);
    }

    #[test]
    fn finds_only_stale_branches_without_open_prs() {
        let now = parse_iso8601_utc("2026-12-03T00:00:00Z").unwrap();
        let branches = vec![
            BranchInfo {
                name: "main".into(),
                sha: "1111111".into(),
                committed_at: "2026-11-01T00:00:00Z".into(),
            },
            BranchInfo {
                name: "claude/open-pr".into(),
                sha: "2222222".into(),
                committed_at: "2026-11-01T00:00:00Z".into(),
            },
            BranchInfo {
                name: "claude/recent".into(),
                sha: "3333333".into(),
                committed_at: "2026-11-25T00:00:00Z".into(),
            },
            BranchInfo {
                name: "claude/stale".into(),
                sha: "4444444".into(),
                committed_at: "2026-11-16T00:00:00Z".into(),
            },
        ];
        let mut open = BTreeSet::new();
        open.insert("claude/open-pr".to_owned());
        let stale = find_stale_branches(&branches, "main", &open, now, 14);
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].name, "claude/stale");
        assert_eq!(stale[0].age_days, 17);
    }
}
