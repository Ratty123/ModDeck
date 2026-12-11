use serde::Serialize;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

async fn run(binary: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(binary);
    cmd.args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd.spawn().map_err(|e| format!("{binary}: {e}"))?;
    let out = child.stdout.take().ok_or("Could not read tool output")?;
    let task = async move {
        let mut bytes = Vec::new();
        const LIMIT: u64 = 32 * 1024 * 1024;
        out.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Listing exceeds 32 MiB.".into());
        }
        let status = child.wait().await.map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("{binary} could not read this selection."));
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    tokio::time::timeout(Duration::from_secs(60), task)
        .await
        .map_err(|_| "Local tool timed out")?
}

#[derive(Serialize, Debug)]
pub struct ArchiveItem {
    pub path: String,
    pub size: Option<u64>,
    pub crc: Option<String>,
}

fn parse_listing(raw: &str) -> Vec<ArchiveItem> {
    raw.replace("\r\n", "\n")
        .split("\n\n")
        .filter_map(|block| {
            let field = |key: &str| block.lines().find_map(|s| s.strip_prefix(key));
            let path = field("Path = ")?;
            if path.is_empty()
                || field("Folder = ") == Some("+")
                || field("Attributes = ").is_some_and(|s| s.starts_with('D'))
            {
                return None;
            }
            Some(ArchiveItem {
                path: path.replace('\\', "/"),
                size: field("Size = ").and_then(|s| s.parse().ok()),
                crc: field("CRC = ").filter(|s| !s.is_empty()).map(String::from),
            })
        })
        .collect()
}

#[tauri::command]
pub async fn inspect_archive(path: String) -> Result<Vec<ArchiveItem>, String> {
    let path = Path::new(&path);
    if !path.is_absolute() || !path.is_file() {
        return Err("Select an archive on disk.".into());
    }
    let file = path.to_str().ok_or("Unsupported file path")?;
    let mut programs = vec!["7z", "7zz"];
    #[cfg(windows)]
    programs.insert(0, r"C:\Program Files\7-Zip\7z.exe");
    #[cfg(not(windows))]
    programs.push("7za");
    for program in programs {
        if let Ok(raw) = run(
            program,
            &["l", "-slt", "-ba", "-sccUTF-8", "-p-", "--", file],
        )
        .await
        {
            let items = parse_listing(&raw);
            if !items.is_empty() && !file.to_lowercase().ends_with(".tar.gz") {
                return Ok(items);
            }
        }
    }
    for program in ["bsdtar", "tar"] {
        if let Ok(raw) = run(program, &["-tf", file]).await {
            return Ok(raw
                .lines()
                .filter(|s| !s.ends_with('/'))
                .map(|s| ArchiveItem {
                    path: s.trim_start_matches("./").to_string(),
                    size: None,
                    crc: None,
                })
                .collect());
        }
    }
    Err("Cannot list this archive. Install 7-Zip or bsdtar and verify its format.".into())
}

#[tauri::command]
pub async fn git_log(directory: String, limit: u32) -> Result<Vec<String>, String> {
    if !Path::new(&directory).is_absolute() || !Path::new(&directory).is_dir() {
        return Err("Choose a local Git repository first.".into());
    }
    let raw = run(
        "git",
        &[
            "--no-pager",
            "-C",
            &directory,
            "log",
            "--no-show-signature",
            "--no-color",
            "--no-merges",
            "--format=%h %s",
            "-n",
            &limit.clamp(1, 200).to_string(),
            "--",
        ],
    )
    .await?;
    Ok(raw.lines().map(String::from).collect())
}

/// Only user-reviewed public HTTPS links. No Nexus credentials, cookies, redirect following or body downloads.
#[tauri::command]
pub async fn check_page_link(link: String) -> Result<String, String> {
    let url = url::Url::parse(&link).map_err(|_| "Malformed URL")?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Ok("Skipped · only public HTTPS links can be checked".into());
    }
    let host = url
        .domain()
        .ok_or("Skipped · a public domain is required")?;
    let lookup = tokio::time::timeout(Duration::from_secs(5), tokio::net::lookup_host((host, 443)))
        .await
        .map_err(|_| "Lookup timed out")?
        .map_err(|_| "Unable to resolve domain")?;
    let addr=lookup.into_iter().find(|s|matches!(s.ip(),std::net::IpAddr::V4(ip) if !ip.is_private() && !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() && !ip.is_multicast() && ip.octets()[0]!=0 && ip.octets()[0]<224 && !(ip.octets()[0]==100 && (64..128).contains(&ip.octets()[1])))).ok_or("Skipped · no public IPv4 address")?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve(host, addr)
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.head(url).send().await.map_err(|_| "No response")?;
    Ok(match res.status().as_u16() {
        200..=299 => "Reachable",
        300..=399 => "Redirect · verify destination",
        404 | 410 => "Broken link",
        _ => "Could not verify",
    }
    .to_string()
        + &format!(" ({})", res.status()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn list_files_without_extracting() {
        let items=super::parse_listing("Path = root\r\nFolder = +\r\n\r\nPath = root\\plugin.txt\r\nSize = 18\r\nCRC = ABCD\r\n");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, "root/plugin.txt");
        assert_eq!(items[0].crc.as_deref(), Some("ABCD"));
    }
}
#[cfg(test)]
mod local_tool_tests {
    #[tokio::test]
    #[ignore = "requires local Git, a checkout, and tar"]
    async fn local_archive_and_repository() {
        let root = std::env::current_dir().unwrap();
        let changes = super::git_log(root.to_string_lossy().to_string(), 1)
            .await
            .unwrap();
        assert_eq!(changes.len(), 1);
        let temp = tempfile::tempdir().unwrap();
        let sample = temp.path().join("sample.tar");
        std::fs::write(temp.path().join("read me.txt"), "Test").unwrap();
        super::run(
            "tar",
            &[
                "-cf",
                sample.to_str().unwrap(),
                "-C",
                temp.path().to_str().unwrap(),
                "read me.txt",
            ],
        )
        .await
        .unwrap();
        let list = super::inspect_archive(sample.to_string_lossy().to_string())
            .await
            .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].path, "read me.txt");
    }
}
