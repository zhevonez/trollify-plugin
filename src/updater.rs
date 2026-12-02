use serde::Deserialize;
use wasi_fetch::Client;

const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/zhevonez/trollify-plugin/releases/latest";

#[derive(Debug, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
}

pub enum UpdateStatus {
    UpToDate,
    Available { latest: String, url: String },
}

pub async fn check_latest_release() -> Result<UpdateStatus, String> {
    let resp = Client::new()
        .get(LATEST_RELEASE_URL)
        .header("User-Agent", "Trollify-Pumpkin-Plugin")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("{e}"))?;

    let status = resp.status();
    let body = resp
        .into_body()
        .text()
        .await
        .map_err(|e| format!("{e}"))?;

    if !status.is_success() {
        return Err(format!("GitHub HTTP {status}: {body}"));
    }

    let release: ReleaseInfo =
        serde_json::from_str(&body).map_err(|e| format!("JSON parse error: {e}"))?;

    let current = env!("CARGO_PKG_VERSION");
    if is_newer_version(&release.tag_name, current) {
        Ok(UpdateStatus::Available {
            latest: release.tag_name,
            url: release.html_url,
        })
    } else {
        Ok(UpdateStatus::UpToDate)
    }
}

fn is_newer_version(remote_tag: &str, current: &str) -> bool {
    let parse = |s: &str| -> ((u64, u64, u64), bool) {
        let trimmed = s.trim().trim_start_matches('v');
        let (core, is_pre) = match trimmed.split_once('-') {
            Some((c, _)) => (c, true),
            None => (trimmed, false),
        };
        let mut parts = core.split('.').map(|n| n.parse::<u64>().unwrap_or(0));
        let maj = parts.next().unwrap_or(0);
        let min = parts.next().unwrap_or(0);
        let pat = parts.next().unwrap_or(0);
        ((maj, min, pat), is_pre)
    };

    let (r_ver, r_pre) = parse(remote_tag);
    let (c_ver, c_pre) = parse(current);

    if r_ver != c_ver {
        return r_ver > c_ver;
    }
    // Стабильный релиз новее pre-release той же версии (например 0.2.0 > 0.2.0-alpha.1)
    c_pre && !r_pre
}