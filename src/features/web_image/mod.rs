//! Pictures that come from the network.
//!
//! The framework has no HTTP client of its own on the desktop, so a remote
//! picture has to be fetched by the application. The picture is kept in the
//! program directory, so it is drawn right away the next time.

use std::path::PathBuf;
use std::time::Duration;

/// How long a request for a picture may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The largest picture the application accepts.
const MAX_PICTURE_BYTES: usize = 4 * 1024 * 1024;

/// The directory the pictures are kept in.
fn picture_dir(folder: &str) -> Result<PathBuf, String> {
    let directory = crate::features::core_manager::app_data_dir()
        .map_err(|error| format!("无法确定程序目录：{error}"))?
        .join(folder);
    std::fs::create_dir_all(&directory).map_err(|error| format!("无法创建图片目录：{error}"))?;
    Ok(directory)
}

/// The name of the file a picture is kept in.
///
/// The address is hashed, so the name is short and safe to use.
fn picture_name(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The file the picture of an address is kept in, when it is there.
pub fn cached(folder: &str, url: &str) -> Option<PathBuf> {
    let directory = picture_dir(folder).ok()?;
    let path = directory.join(picture_name(url));
    path.exists().then_some(path)
}

/// Downloads the picture of an address and keeps it.
///
/// The picture is kept in the program directory, so it is drawn right away the
/// next time it is shown.
///
/// This blocks, so it belongs on a thread of its own.
pub fn download(folder: &str, url: &str) -> Result<PathBuf, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| format!("创建图片请求失败：{error}"))?;
    download_with(folder, url, &client)
}

/// Downloads the picture of an address and keeps it, with the client given.
///
/// This blocks, so it belongs on a thread of its own.
pub fn download_with(
    folder: &str,
    url: &str,
    client: &reqwest::blocking::Client,
) -> Result<PathBuf, String> {
    let directory = picture_dir(folder)?;
    let path = directory.join(picture_name(url));
    if path.exists() {
        return Ok(path);
    }
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("下载图片失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("下载图片失败：HTTP {}", response.status()));
    }
    let bytes = response
        .bytes()
        .map_err(|error| format!("读取图片失败：{error}"))?;
    if bytes.len() > MAX_PICTURE_BYTES {
        return Err("图片超过 4MB 大小限制".to_string());
    }
    std::fs::write(&path, &bytes).map_err(|error| format!("保存图片失败：{error}"))?;
    Ok(path)
}
