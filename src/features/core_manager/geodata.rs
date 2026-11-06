//! Pre-downloads the geodata mihomo needs at startup into the data directory.
//!
//! mihomo fetches these files itself when they are missing, which fails on
//! networks where the core cannot resolve the download host. Placing them in
//! the data directory beforehand lets `mihomo -t` and the running core read
//! them locally.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

use reqwest::blocking::Client;

/// One geodata file required at startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeodataFile {
    pub name: &'static str,
    pub url: &'static str,
}

/// The files mihomo loads at startup with the default DNS fallback filter.
pub const GEODATA_FILES: [GeodataFile; 4] = [
    GeodataFile {
        name: "geoip.dat",
        url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geoip.dat",
    },
    GeodataFile {
        name: "geosite.dat",
        url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geosite.dat",
    },
    GeodataFile {
        name: "country.mmdb",
        url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/country.mmdb",
    },
    // The rules that match an IP by its autonomous system need this file. The
    // core downloads it by itself when it is missing, but that download comes
    // from GitHub, which is often unreachable — and it happens in the middle
    // of a check, so the user waits for it. Downloading it beforehand keeps
    // the check quick.
    GeodataFile {
        name: "ASN.mmdb",
        url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/GeoLite2-ASN.mmdb",
    },
];

/// Progress shared between the download worker and the UI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeodataProgress {
    /// Name of the file currently being downloaded.
    pub file: String,
    /// One-based index of the current file.
    pub index: usize,
    /// Total number of files that need downloading.
    pub total_files: usize,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub bytes_per_second: f64,
}

/// Returns true when `path` is missing or empty and must be downloaded.
pub fn needs_download(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(metadata) => metadata.len() == 0,
        Err(_) => true,
    }
}

/// Returns the files in `GEODATA_FILES` that are missing from `data_dir`.
pub fn missing_files(data_dir: &Path) -> Vec<GeodataFile> {
    GEODATA_FILES
        .iter()
        .copied()
        .filter(|file| needs_download(&data_dir.join(file.name)))
        .collect()
}

/// Temporary path used while `name` is being downloaded.
pub fn temp_path_for(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join(format!("{name}.tmp"))
}

/// Downloads every missing geodata file into `data_dir`.
///
/// Each file is written to a temporary path and renamed only after the whole
/// body arrived. A non-success HTTP status is an error, so an error page is
/// never saved as geodata. Progress is written to `progress`.
pub fn download_missing(
    data_dir: &Path,
    progress: &Arc<RwLock<GeodataProgress>>,
) -> Result<(), String> {
    let missing = missing_files(data_dir);
    if missing.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(data_dir).map_err(|error| format!("无法创建数据目录：{error}"))?;

    let client = Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| format!("无法创建下载客户端：{error}"))?;

    let total_files = missing.len();
    for (position, file) in missing.iter().enumerate() {
        let destination = data_dir.join(file.name);
        let temp = temp_path_for(data_dir, file.name);
        set_progress_file(progress, file.name, position + 1, total_files);

        let result = download_one(&client, file, &temp, progress).and_then(|_| {
            fs::rename(&temp, &destination)
                .map_err(|error| format!("无法保存 {}：{error}", file.name))
        });
        if let Err(error) = result {
            let _ = fs::remove_file(&temp);
            return Err(format!("geodata 下载失败：{}：{error}", file.name));
        }
    }
    Ok(())
}

fn set_progress_file(
    progress: &Arc<RwLock<GeodataProgress>>,
    name: &str,
    index: usize,
    total_files: usize,
) {
    if let Ok(mut p) = progress.write() {
        *p = GeodataProgress {
            file: name.to_string(),
            index,
            total_files,
            downloaded: 0,
            total: None,
            bytes_per_second: 0.0,
        };
    }
}

fn download_one(
    client: &Client,
    file: &GeodataFile,
    temp: &Path,
    progress: &Arc<RwLock<GeodataProgress>>,
) -> Result<(), String> {
    download_url(client, file.url, temp, progress)
}

fn download_url(
    client: &Client,
    url: &str,
    temp: &Path,
    progress: &Arc<RwLock<GeodataProgress>>,
) -> Result<(), String> {
    let mut response = client
        .get(url)
        .header("User-Agent", "yanet-clash")
        .send()
        .map_err(|error| format!("请求失败：{error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("服务器返回 HTTP {}", status.as_u16()));
    }
    let total = response.content_length();
    if let Ok(mut p) = progress.write() {
        p.total = total;
    }

    let mut out = File::create(temp).map_err(|error| format!("无法写入临时文件：{error}"))?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut speed_started_at = Instant::now();
    let mut speed_started_bytes = 0u64;

    loop {
        let n = response
            .read(&mut buffer)
            .map_err(|error| format!("下载中断：{error}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buffer[..n])
            .map_err(|error| format!("写入失败：{error}"))?;
        downloaded += n as u64;
        if let Ok(mut p) = progress.write() {
            let elapsed = speed_started_at.elapsed();
            if elapsed >= Duration::from_millis(500) {
                p.bytes_per_second =
                    (downloaded - speed_started_bytes) as f64 / elapsed.as_secs_f64();
                speed_started_at = Instant::now();
                speed_started_bytes = downloaded;
            }
            p.downloaded = downloaded;
        }
    }

    out.flush().map_err(|error| format!("写入失败：{error}"))?;
    if downloaded == 0 {
        return Err("服务器返回空内容".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "yanet-clash-geodata-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_and_empty_files_need_download() {
        let dir = scratch_dir("missing");
        assert!(needs_download(&dir.join("geoip.dat")));
        fs::write(dir.join("geoip.dat"), b"").unwrap();
        assert!(needs_download(&dir.join("geoip.dat")));
        fs::write(dir.join("geoip.dat"), b"data").unwrap();
        assert!(!needs_download(&dir.join("geoip.dat")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lists_only_files_that_are_not_present() {
        let dir = scratch_dir("list");
        assert_eq!(missing_files(&dir).len(), GEODATA_FILES.len());
        fs::write(dir.join("geosite.dat"), b"data").unwrap();
        let missing: Vec<&str> = missing_files(&dir).iter().map(|f| f.name).collect();
        assert_eq!(missing, ["geoip.dat", "country.mmdb", "ASN.mmdb"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn temp_path_stays_beside_the_destination() {
        let dir = Path::new("/data");
        assert_eq!(
            temp_path_for(dir, "geoip.dat"),
            PathBuf::from("/data/geoip.dat.tmp")
        );
    }

    /// Serves one canned HTTP response on a loopback port and returns its URL.
    fn serve_once(status_line: &'static str, body: &'static [u8]) -> String {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok() {
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    line.clear();
                }
                let header = format!(
                    "{status_line}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        format!("http://{address}/geo.dat")
    }

    fn client() -> Client {
        Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap()
    }

    #[test]
    fn http_error_never_writes_the_destination() {
        let dir = scratch_dir("http-error");
        let url = serve_once("HTTP/1.1 404 Not Found", b"<html>not found</html>");
        let temp = temp_path_for(&dir, "geoip.dat");
        let progress = Arc::new(RwLock::new(GeodataProgress::default()));

        let result = download_url(&client(), &url, &temp, &progress);
        assert!(result.unwrap_err().contains("404"));
        assert!(!dir.join("geoip.dat").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn successful_response_is_written_to_the_temporary_path() {
        let dir = scratch_dir("ok");
        let url = serve_once("HTTP/1.1 200 OK", b"geodata-bytes");
        let temp = temp_path_for(&dir, "geoip.dat");
        let progress = Arc::new(RwLock::new(GeodataProgress::default()));

        download_url(&client(), &url, &temp, &progress).unwrap();
        assert_eq!(fs::read(&temp).unwrap(), b"geodata-bytes");
        assert_eq!(progress.read().unwrap().downloaded, 13);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_body_is_rejected() {
        let dir = scratch_dir("empty");
        let url = serve_once("HTTP/1.1 200 OK", b"");
        let temp = temp_path_for(&dir, "geoip.dat");
        let progress = Arc::new(RwLock::new(GeodataProgress::default()));

        assert!(download_url(&client(), &url, &temp, &progress)
            .unwrap_err()
            .contains("空内容"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn nothing_to_download_when_all_files_exist() {
        let dir = scratch_dir("complete");
        for file in GEODATA_FILES {
            fs::write(dir.join(file.name), b"data").unwrap();
        }
        let progress = Arc::new(RwLock::new(GeodataProgress::default()));
        assert!(download_missing(&dir, &progress).is_ok());
        assert!(missing_files(&dir).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
