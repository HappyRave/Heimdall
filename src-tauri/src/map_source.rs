use crate::{
    http,
    map_data::{MapData, decode_tile},
};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};
use tokio::sync::Mutex;

const TILEJSON: &str = "https://tiles.openfreemap.org/planet";
const TIMEOUT: Duration = Duration::from_secs(20);
/// Coarser tiles keep a zoomed-out view to a few downloads; 14 is OpenFreeMap's deepest.
pub const MIN_ZOOM: u32 = 12;
pub const MAX_ZOOM: u32 = 14;
/// Cached tiles are fetched again after this long, so the map follows OSM edits.
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

/// OpenFreeMap vector tiles, fetched only when viewed and cached on disk.
pub struct MapSource {
    client: reqwest::Client,
    cache_dir: PathBuf,
    tilejson: String,
    /// The versioned tile address from OpenFreeMap's TileJSON, learned on the first download and
    /// learned again when it stops working.
    template: Mutex<Option<String>>,
    /// Numbers temp files, so two downloads of one tile don't write the same file.
    writes: AtomicU64,
}

async fn fresh(path: &Path) -> bool {
    tokio::fs::metadata(path)
        .await
        .and_then(|m| m.modified())
        .is_ok_and(|t| {
            SystemTime::now()
                .duration_since(t)
                .is_ok_and(|age| age < MAX_AGE)
        })
}

/// Checks a tile address before anything is fetched for it.
///
/// # Errors
/// Names what is out of range.
pub fn check(z: u32, x: u32, y: u32) -> Result<(), String> {
    if !(MIN_ZOOM..=MAX_ZOOM).contains(&z) {
        return Err(format!("Map zoom {z} is outside {MIN_ZOOM}–{MAX_ZOOM}"));
    }
    let n = 1u32 << z;
    if x >= n || y >= n {
        return Err(format!("No map tile {z}/{x}/{y}"));
    }
    Ok(())
}

fn tile_url(template: &str, z: u32, x: u32, y: u32) -> String {
    template
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string())
}

impl MapSource {
    pub fn new(client: reqwest::Client, cache_dir: PathBuf) -> Self {
        Self::from(client, cache_dir, TILEJSON.into())
    }

    fn from(client: reqwest::Client, cache_dir: PathBuf, tilejson: String) -> Self {
        Self {
            client,
            cache_dir,
            tilejson,
            template: Mutex::new(None),
            writes: AtomicU64::new(0),
        }
    }

    async fn template(&self) -> Result<String, String> {
        let mut known = self.template.lock().await;
        if let Some(t) = known.as_ref() {
            return Ok(t.clone());
        }
        let tilejson: Value = http::get(&self.client, &self.tilejson, TIMEOUT)
            .await
            .map_err(|e| format!("Can't reach the map service: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Map service answer unreadable: {e}"))?;
        let t = tilejson["tiles"][0]
            .as_str()
            .map(String::from)
            .ok_or("Map service sent no tile address")?;
        *known = Some(t.clone());
        Ok(t)
    }

    async fn download(&self, z: u32, x: u32, y: u32) -> Result<Vec<u8>, String> {
        let template = self.template().await?;
        let mut answer = http::get(&self.client, &tile_url(&template, z, x, y), TIMEOUT).await;
        // OpenFreeMap retires old tile versions; a client error means ours is gone.
        if answer
            .as_ref()
            .is_err_and(|e| e.status().is_some_and(|s| s.is_client_error()))
        {
            *self.template.lock().await = None;
            let template = self.template().await?;
            answer = http::get(&self.client, &tile_url(&template, z, x, y), TIMEOUT).await;
        }
        let fetched = answer.map_err(|e| format!("Can't fetch the map: {e}"))?;
        fetched
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("Can't fetch the map: {}", e.without_url()))
    }

    /// Keeps a downloaded tile on disk. Written aside and renamed into place, so a reader never
    /// sees half a file. A failure only costs a download next time, so it is logged, not raised.
    async fn cache(&self, path: &Path, bytes: &[u8]) {
        let n = self.writes.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_extension(format!("{n}.tmp"));
        let written = async {
            tokio::fs::create_dir_all(&self.cache_dir).await?;
            tokio::fs::write(&temp, bytes).await?;
            tokio::fs::rename(&temp, path).await
        }
        .await;
        if let Err(e) = written {
            log::error!("Can't cache a map tile: {e}");
        }
    }

    /// One tile's map data: from the disk cache while fresh, otherwise downloaded and cached.
    /// A stale cached tile is still used when the download fails.
    ///
    /// # Errors
    /// Fails on a bad tile address, or when the tile is neither cached nor downloadable.
    pub async fn tile(&self, z: u32, x: u32, y: u32) -> Result<MapData, String> {
        check(z, x, y)?;
        let path = self.cache_dir.join(format!("{z}_{x}_{y}.pbf"));
        let bytes = if fresh(&path).await {
            None
        } else {
            match self.download(z, x, y).await {
                Ok(bytes) => {
                    self.cache(&path, &bytes).await;
                    Some(bytes)
                }
                Err(e) if tokio::fs::try_exists(&path).await.unwrap_or(false) => {
                    log::error!("Using an old map tile, refresh failed: {e}");
                    None
                }
                Err(e) => return Err(e),
            }
        };
        let bytes = match bytes {
            Some(b) => b,
            None => tokio::fs::read(&path)
                .await
                .map_err(|e| format!("Can't read cached map: {e}"))?,
        };
        tauri::async_runtime::spawn_blocking(move || decode_tile(&bytes, z, x, y))
            .await
            .map_err(|e| format!("Can't decode the map tile: {e}"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{self, Server};
    use std::sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, Ordering},
    };

    fn cache_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("heimdall-map-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A map service whose TileJSON names version `v1`, then `v2` once asked `retire_after` times.
    /// Unless `retire_after` is `u32::MAX`, `v1` is retired: its tiles answer 404. Other tiles
    /// answer `tiles_status` with an empty (valid) tile.
    async fn service(retire_after: u32, tiles_status: u16) -> (Server, MapSource, PathBuf) {
        let base = Arc::new(OnceLock::<String>::new());
        let asked = AtomicU32::new(0);
        let at = base.clone();
        let server = test_server::start(move |path| {
            let base = at.get().unwrap();
            if path == "/planet" {
                let n = asked.fetch_add(1, Ordering::Relaxed);
                let v = if n < retire_after { "v1" } else { "v2" };
                return (
                    200,
                    format!(r#"{{"tiles": ["{base}/{v}/{{z}}/{{x}}/{{y}}.pbf"]}}"#).into(),
                );
            }
            if path.starts_with("/v1/") && retire_after != u32::MAX {
                return (404, Vec::new());
            }
            (tiles_status, Vec::new())
        })
        .await;
        base.set(server.base.clone()).unwrap();
        let port = server.base.rsplit(':').next().unwrap();
        let dir = cache_dir(port);
        let source = MapSource::from(
            http::client().unwrap(),
            dir.clone(),
            format!("{}/planet", server.base),
        );
        (server, source, dir)
    }

    #[tokio::test]
    async fn a_tile_is_downloaded_once_then_read_from_the_cache() {
        let (server, source, dir) = service(u32::MAX, 200).await;
        source.tile(14, 1, 2).await.unwrap();
        source.tile(14, 1, 2).await.unwrap();
        assert_eq!(server.hits(), ["/planet", "/v1/14/1/2.pbf"]);
        let files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(files, ["14_1_2.pbf"], "no temp file left behind");
    }

    #[tokio::test]
    async fn a_retired_tile_version_is_learned_again() {
        let (server, source, _) = service(1, 200).await;
        source.tile(14, 1, 2).await.unwrap();
        assert_eq!(
            server.hits(),
            ["/planet", "/v1/14/1/2.pbf", "/planet", "/v2/14/1/2.pbf"]
        );
        source.tile(14, 1, 3).await.unwrap();
        assert_eq!(
            server.hits().last().unwrap(),
            "/v2/14/1/3.pbf",
            "the new version is kept"
        );
    }

    #[tokio::test]
    async fn a_stale_tile_is_still_used_when_the_download_fails() {
        let (server, source, dir) = service(u32::MAX, 500).await;
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("14_1_2.pbf");
        std::fs::write(&path, b"").unwrap();
        let old = SystemTime::now() - MAX_AGE - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        source.tile(14, 1, 2).await.unwrap();
        assert_eq!(server.hits().len(), 2, "it did try to refresh");
    }

    #[tokio::test]
    async fn a_tile_neither_cached_nor_downloadable_is_an_error() {
        let (_server, source, _) = service(u32::MAX, 500).await;
        let e = source.tile(14, 1, 2).await.unwrap_err();
        assert!(e.starts_with("Can't fetch the map"), "{e}");
        assert!(!e.contains("14/1/2"), "says where the car is: {e}");
    }

    #[tokio::test]
    async fn a_bad_address_fetches_nothing() {
        let (server, source, _) = service(u32::MAX, 200).await;
        assert!(source.tile(9, 0, 0).await.is_err());
        assert!(server.hits().is_empty());
    }

    #[test]
    fn tile_addresses_are_checked() {
        assert!(check(14, 8390, 5497).is_ok());
        assert!(check(12, 4095, 4095).is_ok());
        assert!(check(11, 0, 0).is_err(), "too coarse");
        assert!(check(15, 0, 0).is_err(), "deeper than OpenFreeMap serves");
        assert!(check(12, 4096, 0).is_err(), "past the edge of the world");
    }

    #[test]
    fn tile_url_fills_the_template() {
        assert_eq!(
            tile_url("https://t.example/20250101/{z}/{x}/{y}.pbf", 14, 1, 2),
            "https://t.example/20250101/14/1/2.pbf"
        );
    }
}
