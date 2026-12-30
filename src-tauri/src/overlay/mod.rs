use crate::chat::{Feed, View};
use axum::{
    extract::Path,
    http::{header, StatusCode},
    response::{
        sse::{Event, KeepAlive},
        Sse,
    },
    routing::get,
    Router,
};
use std::{
    convert::Infallible,
    fs,
    io::{self, Write},
    net::TcpListener,
    os::unix::fs::OpenOptionsExt,
    path::Path as ConfigPath,
};
use tokio::sync::watch;
use tokio_stream::{wrappers::WatchStream, StreamExt};
static WEB: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../dist");
fn public(v: View) -> Feed {
    if v.broadcast {
        v.feed
    } else {
        Feed::default()
    }
}
type Asset = ([(header::HeaderName, String); 3], &'static [u8]);
fn asset(path: &str) -> Result<Asset, StatusCode> {
    let f = WEB.get_file(path).ok_or(StatusCode::NOT_FOUND)?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                mime_guess::from_path(path)
                    .first_or_octet_stream()
                    .to_string(),
            ),
            (header::CACHE_CONTROL, "no-store".into()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'".into(),
            ),
        ],
        f.contents(),
    ))
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Endpoint {
    port: u16,
    token: String,
}

fn bind(dir: &ConfigPath) -> io::Result<(TcpListener, String)> {
    let file = dir.join("obs.json");
    match fs::read(&file) {
        Ok(bytes) => {
            let endpoint: Endpoint = serde_json::from_slice(&bytes)?;
            if endpoint.port == 0
                || endpoint.token.len() != 32
                || !endpoint.token.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // Never change an existing OBS URL when another process owns its port.
            let socket = TcpListener::bind(("127.0.0.1", endpoint.port))?;
            Ok((socket, endpoint.token))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(dir)?;
            // Stay below the default macOS ephemeral port range.
            let socket = (37841..37941)
                .find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
                .ok_or(io::ErrorKind::AddrInUse)?;
            let endpoint = Endpoint {
                port: socket.local_addr()?.port(),
                token: format!("{:032x}", rand::random::<u128>()),
            };
            let mut out = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(file)?;
            out.write_all(&serde_json::to_vec(&endpoint)?)?;
            out.sync_all()?;
            Ok((socket, endpoint.token))
        }
        Err(e) => Err(e),
    }
}

pub fn serve(rx: watch::Receiver<View>, dir: &ConfigPath) -> io::Result<String> {
    let (socket, token) = bind(dir)?;
    socket.set_nonblocking(true)?;
    let token = format!("/{token}");
    let url = format!("http://{}{token}/", socket.local_addr()?);
    let routes = Router::new()
        .route(&format!("{token}/"), get(|| async { asset("index.html") }))
        .route(
            &format!("{token}/assets/{{name}}"),
            get(|Path(name): Path<String>| async move {
                if name.starts_with('.') || name.contains('/') {
                    return Err(StatusCode::NOT_FOUND);
                }
                asset(&format!("assets/{name}"))
            }),
        )
        .route(
            &format!("{token}/events"),
            get(move || async move {
                let stream = WatchStream::new(rx)
                    .map(|v| Ok::<_, Infallible>(Event::default().json_data(public(v)).unwrap()))
                    .throttle(std::time::Duration::from_millis(50));
                Sse::new(stream).keep_alive(KeepAlive::default())
            }),
        );
    tauri::async_runtime::spawn(async move {
        if let Ok(l) = tokio::net::TcpListener::from_std(socket) {
            let _ = axum::serve(l, routes).await;
        }
    });
    Ok(url)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("obs-test-{:032x}", rand::random::<u128>()))
    }
    #[test]
    fn same_endpoint_after_restart() {
        let dir = test_dir();
        let (first, token) = bind(&dir).unwrap();
        let addr = first.local_addr().unwrap();
        assert_eq!(bind(&dir).unwrap_err().kind(), io::ErrorKind::AddrInUse);
        drop(first);
        let (second, again) = bind(&dir).unwrap();
        assert_eq!(addr, second.local_addr().unwrap());
        assert_eq!(token, again);
        fs::remove_file(dir.join("obs.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[tokio::test]
    async fn browser_source() {
        let mut v = View::default();
        v.settings.handle = "hidden".into();
        v.feed.demo = true;
        v.feed.messages.push_back(crate::chat::Message {
            text: "visible-on-air".into(),
            ..Default::default()
        });
        v.feed.messages[0].avatar = "mantis".into();
        v.feed.messages.push_back(crate::chat::Message {
            avatar: "bee".into(),
            ..Default::default()
        });
        let (tx, rx) = watch::channel(v);
        let dir = test_dir();
        let url = serve(rx, &dir).unwrap();
        fs::remove_file(dir.join("obs.json")).unwrap();
        fs::remove_dir(dir).unwrap();
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(4))
            .build()
            .unwrap();
        let page = client.get(&url).send().await.unwrap();
        assert!(page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("style-src 'self' 'unsafe-inline'"));
        let html = page.text().await.unwrap();
        let script = html
            .split("src=\"./")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let js = client
            .get(format!("{url}{script}"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let mut images = 0;
        for file in WEB.get_dir("assets").unwrap().files() {
            let path = file.path().to_str().unwrap();
            if path.starts_with("assets/.") || !path.ends_with(".png") {
                continue;
            }
            assert!(js.contains(file.path().file_name().unwrap().to_str().unwrap()));
            let png = client.get(format!("{url}{path}")).send().await.unwrap();
            assert_eq!(png.headers()[header::CONTENT_TYPE], "image/png");
            assert_eq!(png.bytes().await.unwrap().as_ref(), file.contents());
            images += 1;
        }
        assert!(images >= 12);
        assert_eq!(
            client
                .get(format!("{url}missing"))
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
        let mut events = client.get(format!("{url}events")).send().await.unwrap();
        for on in [false, true, false] {
            if on != tx.borrow().broadcast {
                tx.send_modify(|v| v.broadcast = on)
            }
            let bytes = events.chunk().await.unwrap().unwrap();
            let body = String::from_utf8_lossy(&bytes);
            assert!(body.contains(&format!("\"demo\":{on}")));
            assert!(!body.contains("hidden"));
            assert_eq!(body.contains("visible-on-air"), on);
            for id in ["mantis", "bee"] {
                assert_eq!(body.contains(&format!("\"avatar\":\"{id}\"")), on);
            }
            assert_eq!(tx.borrow().feed.messages.len(), 2);
        }
    }
}
