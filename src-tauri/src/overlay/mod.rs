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
use std::{convert::Infallible, io};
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
                "default-src 'self'; frame-ancestors 'none'; base-uri 'none'".into(),
            ),
        ],
        f.contents(),
    ))
}
pub fn serve(rx: watch::Receiver<View>) -> io::Result<String> {
    let socket = std::net::TcpListener::bind("127.0.0.1:0")?;
    socket.set_nonblocking(true)?;
    let token = format!("/{:032x}", rand::random::<u128>());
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
    #[tokio::test]
    async fn browser_source() {
        let mut v = View::default();
        v.settings.handle = "hidden".into();
        v.feed.demo = true;
        v.feed.messages.push_back(crate::chat::Message {
            text: "visible-on-air".into(),
            ..Default::default()
        });
        let (tx, rx) = watch::channel(v);
        let url = serve(rx).unwrap();
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(4))
            .build()
            .unwrap();
        assert!(client
            .get(&url)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap()
            .contains("root"));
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
            assert_eq!(tx.borrow().feed.messages.len(), 1);
        }
    }
}
