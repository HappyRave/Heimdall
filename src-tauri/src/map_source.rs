use crate::map_data::{MapData, decode_tile};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use tokio::sync::Mutex;

const TILEJSON: &str = "https://tiles.openfreemap.org/planet";
const USER_AGENT: &str = "Heimdall/0.1 (Windows tray app)";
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
    /// The versioned tile address from OpenFreeMap's TileJSON, learned on the first download.
    template: Mutex<Option<String>>,
}

fn fresh(path: &Path) -> bool {
    fs::metadata(path)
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

impl MapSource {
    /// # Errors
    /// Fails when the HTTP client can't be set up.
    pub fn new(cache_dir: PathBuf) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            cache_dir,
            template: Mutex::new(None),
        })
    }

    async fn template(&self) -> Result<String, String> {
        let mut known = self.template.lock().await;
        if let Some(t) = known.as_ref() {
            return Ok(t.clone());
        }
        let tilejson: Value = self
            .client
            .get(TILEJSON)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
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
        let url = self
            .template()
            .await?
            .replace("{z}", &z.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string());
        let bytes = self
            .client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("Can't fetch the map: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Can't fetch the map: {e}"))?;
        Ok(bytes.to_vec())
    }

    /// One tile's map data: from the disk cache while fresh, otherwise downloaded and cached.
    /// A stale cached tile is still used when the download fails.
    ///
    /// # Errors
    /// Fails on a bad tile address, or when the tile is neither cached nor downloadable.
    pub async fn tile(&self, z: u32, x: u32, y: u32) -> Result<MapData, String> {
        check(z, x, y)?;
        let path = self.cache_dir.join(format!("{z}_{x}_{y}.pbf"));
        if !fresh(&path) {
            match self.download(z, x, y).await {
                Ok(bytes) => {
                    fs::create_dir_all(&self.cache_dir)
                        .map_err(|e| format!("Can't cache the map: {e}"))?;
                    fs::write(&path, &bytes).map_err(|e| format!("Can't cache the map: {e}"))?;
                }
                Err(e) if path.exists() => eprintln!("Using an old map tile, refresh failed: {e}"),
                Err(e) => return Err(e),
            }
        }
        let bytes = fs::read(&path).map_err(|e| format!("Can't read cached map: {e}"))?;
        decode_tile(&bytes, z, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_addresses_are_checked() {
        assert!(check(14, 8390, 5497).is_ok());
        assert!(check(12, 4095, 4095).is_ok());
        assert!(check(11, 0, 0).is_err(), "too coarse");
        assert!(check(15, 0, 0).is_err(), "deeper than OpenFreeMap serves");
        assert!(check(12, 4096, 0).is_err(), "past the edge of the world");
    }
}
