//! One verified download path for single files (add-ons, the Log Doctor
//! model, ngrok): stream to `<dest>.part`, hash while writing, check size and
//! SHA-256, then rename into place. Every failure removes the partial file.
//!
//! The runtime downloader (`runtime::downloader`) keeps its own code: it adds
//! range requests, parallel segments, and reuse of a cached archive.

use reqwest::Client;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// A stalled transfer fails after this long without data, so an Install
/// button never stays busy forever. Not a total timeout: big files on slow
/// links must still finish.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// An HTTPS-only client (a redirect cannot downgrade it) with the shared
/// timeouts.
pub fn client(user_agent: &str) -> Result<Client, String> {
    Client::builder()
        .user_agent(user_agent)
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .https_only(true)
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))
}

/// What the downloaded file must be.
pub struct Expected<'a> {
    /// Pinned SHA-256 (hex, any case); `None` relies on TLS alone.
    pub sha256: Option<&'a str>,
    /// Exact size in bytes, when known.
    pub size: Option<u64>,
    /// Anything bigger is not the file and is stopped early.
    pub max_bytes: u64,
}

/// Download `url` to `dest` (replacing it) and return the SHA-256 (hex).
/// `progress(received, total)` is called per chunk; `total` is 0 when the
/// server sends no length. `label` names the file in error messages.
pub async fn download_verified(
    client: &Client,
    url: &str,
    dest: &Path,
    label: &str,
    expected: &Expected<'_>,
    mut progress: impl FnMut(u64, u64),
) -> Result<String, String> {
    let partial = partial_path(dest);
    let result = stream_to(client, url, &partial, label, expected, &mut progress).await;
    let finished = match result {
        Ok(checksum) => tokio::fs::rename(&partial, dest)
            .await
            .map(|()| checksum)
            .map_err(|e| format!("Failed to save {}: {}", label, e)),
        Err(error) => Err(error),
    };
    if finished.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
    }
    finished
}

pub(crate) fn partial_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

async fn stream_to(
    client: &Client,
    url: &str,
    partial: &Path,
    label: &str,
    expected: &Expected<'_>,
    progress: &mut impl FnMut(u64, u64),
) -> Result<String, String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to download {}: {}", label, e))?;

    let is_html = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("text/html"));
    if is_html {
        return Err(format!(
            "The {} download returned a web page instead of the file.",
            label
        ));
    }
    let total = response.content_length().unwrap_or(0);
    if total > expected.max_bytes {
        return Err(format!(
            "The {} download is unexpectedly large ({} bytes).",
            label, total
        ));
    }

    let mut file = tokio::io::BufWriter::new(
        tokio::fs::File::create(partial)
            .await
            .map_err(|e| format!("Failed to save {}: {}", label, e))?,
    );
    let mut hasher = Sha256::new();
    let mut received = 0_u64;
    progress(0, total);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Failed to download {}: {}", label, e))?
    {
        received += chunk.len() as u64;
        if received > expected.max_bytes {
            return Err(format!(
                "The {} download is larger than expected; stopped.",
                label
            ));
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to save {}: {}", label, e))?;
        progress(received, total);
    }
    file.flush()
        .await
        .map_err(|e| format!("Failed to save {}: {}", label, e))?;
    drop(file);

    let checksum = hex::encode(hasher.finalize());
    if let Some(size) = expected.size {
        if received != size {
            return Err(format!(
                "{} failed verification (size {} bytes, expected {}). Please try again.",
                label, received, size
            ));
        }
    }
    if let Some(sha256) = expected.sha256 {
        verify_checksum(label, &checksum, sha256)?;
    }
    Ok(checksum)
}

/// Compare a computed SHA-256 with the pinned one (hex, any case).
pub fn verify_checksum(label: &str, actual: &str, expected: &str) -> Result<(), String> {
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(format!(
            "Checksum verification failed for {}.\nExpected: {}\nActual: {}\n\nThe download may be corrupted or tampered with, so it was not installed.",
            label, expected, actual
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{partial_path, verify_checksum};
    use std::path::Path;

    #[test]
    fn checksum_is_case_insensitive_and_mismatch_is_refused() {
        let hash = "AB".repeat(32);
        assert!(verify_checksum("Redis", &hash.to_lowercase(), &hash).is_ok());
        let error = verify_checksum("Redis", &"00".repeat(32), &hash).unwrap_err();
        assert!(error.contains("Checksum verification failed for Redis"));
        assert!(error.contains("not installed"));
    }

    #[test]
    fn the_partial_file_sits_beside_the_target() {
        assert_eq!(
            partial_path(Path::new("/a/model.safetensors")),
            Path::new("/a/model.safetensors.part")
        );
    }
}
