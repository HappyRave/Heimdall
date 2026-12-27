use std::time::Duration;

const USER_AGENT: &str = concat!(
    "Heimdall/",
    env!("CARGO_PKG_VERSION"),
    " (Windows tray app)"
);

/// The one HTTP client the app shares, so map and weather downloads reuse connections.
///
/// # Errors
/// Fails when the client can't be set up.
pub fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())
}

/// GETs `url` and fails on any non-success status.
///
/// # Errors
/// The request error, or the HTTP status the server answered. Neither names `url`: map and
/// weather addresses say where the car is, and errors end up in the log.
pub async fn get(
    client: &reqwest::Client,
    url: &str,
    timeout: Duration,
) -> reqwest::Result<reqwest::Response> {
    client
        .get(url)
        .timeout(timeout)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(reqwest::Error::without_url)
}

/// A local HTTP server for tests: answers each request from `route(path)` and records the paths.
#[cfg(test)]
pub mod test_server {
    use std::sync::{Arc, Mutex};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    pub struct Server {
        pub base: String,
        hits: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        /// Every path asked for so far, in order.
        pub fn hits(&self) -> Vec<String> {
            self.hits.lock().unwrap().clone()
        }
    }

    pub async fn start(route: impl Fn(&str) -> (u16, Vec<u8>) + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(Mutex::new(Vec::new()));
        let (seen, route) = (hits.clone(), Arc::new(route));
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && socket.read(&mut byte).await.unwrap() == 1 {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head);
                let path = head.split(' ').nth(1).unwrap_or("").to_string();
                seen.lock().unwrap().push(path.clone());
                let (status, body) = route(&path);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
                socket.write_all(&body).await.unwrap();
                socket.shutdown().await.unwrap();
            }
        });
        Server { base, hits }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn get_fails_on_an_error_status_and_names_it() {
        let server = test_server::start(|path| match path {
            "/ok" => (200, b"hi".to_vec()),
            _ => (404, Vec::new()),
        })
        .await;
        let c = client().unwrap();
        let ok = get(&c, &format!("{}/ok", server.base), Duration::from_secs(5)).await;
        assert_eq!(ok.unwrap().text().await.unwrap(), "hi");
        let missing = get(&c, &format!("{}/gone", server.base), Duration::from_secs(5)).await;
        assert_eq!(missing.unwrap_err().status().map(|s| s.as_u16()), Some(404));
    }
}
