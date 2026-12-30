mod wire;
use crate::chat::{Message, Shared, Video};
use reqwest::{Client, Url};
use security_framework::passwords::{get_generic_password, set_generic_password};
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tonic::{
    transport::{Channel, ClientTlsConfig},
    Code,
};
type Error = (&'static str, &'static str);
type Result<T> = std::result::Result<T, Error>;
const NET: Error = ("error", "Koneksi jaringan terganggu.");
const KEY: Error = (
    "error",
    "API key tidak valid. Masukkan key YouTube Data API v3.",
);
const DENIED: Error = (
    "error",
    "Akses ditolak. Periksa izin API key dan privasi live.",
);
const QUOTA: Error = (
    "quota_exhausted",
    "Batas API tercapai. Periksa kuota di Google Cloud.",
);
const END: Error = ("offline", "Live telah berakhir.");
const OFF: Error = ("offline", "Belum live. Coba lagi atau pakai link video.");
const SERVICE: &str = "id.lalatgaming.chat";
fn video_id(input: &str) -> Option<String> {
    let valid = |s: &str| {
        s.len() == 11
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if valid(input) {
        return Some(input.into());
    }
    let url = Url::parse(input)
        .or_else(|_| Url::parse(&format!("https://{input}")))
        .ok()?;
    let mut path = url.path_segments()?;
    let id = match url.host_str()? {
        "youtu.be" => path.next()?.into(),
        "www.youtube.com" | "m.youtube.com" | "youtube.com" => match path.next()? {
            "live" | "embed" | "shorts" => path.next()?.into(),
            "watch" => url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
            _ => return None,
        },
        _ => return None,
    };
    valid(&id).then_some(id)
}
fn classify(status: u16, reason: &str) -> Error {
    let r = reason.to_ascii_lowercase();
    if r.contains("quota") || r.contains("dailylimit") || r.contains("ratelimit") || status == 429 {
        return QUOTA;
    }
    if status == 401
        || r.contains("keyinvalid")
        || r.contains("api_key_invalid")
        || r.contains("api key not valid")
    {
        return KEY;
    }
    if r.contains("livechatended") {
        return END;
    }
    if r.contains("livechatdisabled") {
        return ("error", "Live chat dinonaktifkan.");
    }
    match status {
        403 => DENIED,
        404 => ("error", "Video atau chat tidak ditemukan."),
        500..=599 => NET,
        _ => ("error", "Permintaan ditolak oleh YouTube."),
    }
}
struct Api {
    http: Client,
    key: String,
}
impl Api {
    async fn get(&self, path: &str, params: &[(&str, &str)]) -> Result<Value> {
        let res = self
            .http
            .get(format!("https://www.googleapis.com/youtube/v3/{path}"))
            .header("x-goog-api-key", &self.key)
            .query(params)
            .send()
            .await
            .map_err(|_| NET)?;
        let status = res.status();
        let data = res.json::<Value>().await.map_err(|_| NET)?;
        if !status.is_success() {
            return Err(classify(status.as_u16(), &data["error"].to_string()));
        }
        Ok(data)
    }
    async fn discover(
        &self,
        a: &AppHandle,
        g: u64,
        handle: String,
        video: String,
    ) -> Result<Option<String>> {
        if !video.is_empty() {
            return video_id(&video)
                .map(Some)
                .ok_or(("error", "URL atau ID video tidak valid."));
        }
        let state = a.state::<Shared>();
        let prefs = state.1.borrow().settings.clone();
        let channel = if handle == prefs.handle && !prefs.channel.is_empty() {
            prefs.channel
        } else {
            let data = self
                .get(
                    "channels",
                    &[("part", "id,snippet"), ("forHandle", &handle)],
                )
                .await?;
            let id = data["items"][0]["id"]
                .as_str()
                .ok_or(("error", "Channel tidak ditemukan."))?
                .to_owned();
            state.update(g, |s| {
                s.view.settings.handle = handle;
                s.view.settings.channel = id.clone();
                let _ = s.view.settings.save(a);
            });
            id
        };
        let data = self
            .get(
                "search",
                &[
                    ("part", "snippet"),
                    ("channelId", &channel),
                    ("eventType", "live"),
                    ("type", "video"),
                    ("maxResults", "50"),
                ],
            )
            .await?;
        let mut choices = choices(&data)?;
        if choices.len() == 1 {
            return Ok(Some(choices.remove(0).id));
        }
        state.update(g, |s| {
            s.status("select_live", "Pilih siaran aktif");
            s.view.choices = choices;
        });
        Ok(None)
    }
}
fn choices(data: &Value) -> Result<Vec<Video>> {
    let items: Vec<_> = data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some(Video {
                id: i["id"]["videoId"].as_str()?.into(),
                title: i["snippet"]["title"].as_str()?.into(),
            })
        })
        .collect();
    if items.is_empty() {
        Err(OFF)
    } else {
        Ok(items)
    }
}
fn chat_id(data: &Value) -> Result<&str> {
    let item = &data["items"][0];
    if item.is_null() {
        return Err(("error", "Video tidak ditemukan atau privat."));
    }
    let live = &item["liveStreamingDetails"];
    if live["actualEndTime"].is_string() {
        return Err(END);
    }
    if live["actualStartTime"].is_null() && live["activeLiveChatId"].is_null() {
        return Err(OFF);
    }
    live["activeLiveChatId"]
        .as_str()
        .ok_or(("error", "Chat tidak aktif atau akses terbatas."))
}
fn normalize(item: wire::Item) -> Option<Message> {
    let snippet = item.snippet?;
    if snippet.kind != 1 || item.id.is_empty() {
        return None;
    }
    let author = item.author.unwrap_or_default();
    let text = snippet.details.map(|d| d.body).unwrap_or(snippet.text);
    if text.is_empty() {
        return None;
    }
    Some(Message {
        id: item.id,
        avatar: String::new(),
        display_name: author.name,
        author_channel_id: author.channel.or(snippet.channel),
        published_at: snippet.time,
        r#type: "textMessageEvent".into(),
        text,
    })
}
fn grpc_error(e: tonic::Status) -> Error {
    // Only log the code, never the API key, chat contents or request metadata.
    eprintln!("YouTube StreamList RPC status: {:?}", e.code());
    match e.code() {
        Code::Unavailable
        | Code::DeadlineExceeded
        | Code::Cancelled
        | Code::Internal
        | Code::Unknown => NET,
        Code::ResourceExhausted => QUOTA,
        Code::Unauthenticated => KEY,
        Code::PermissionDenied => classify(403, e.message()),
        Code::NotFound => classify(404, e.message()),
        _ => classify(400, e.message()),
    }
}
#[derive(Default)]
struct Cursor {
    token: String,
    failures: u32,
}
impl Cursor {
    fn advance(&mut self, page: &wire::Page) {
        if !page.token.is_empty() {
            self.token.clone_from(&page.token)
        }
    }
    fn delay(&mut self) -> Duration {
        self.failures = (self.failures + 1).min(6);
        Duration::from_millis((1000 << self.failures) + rand::random_range(0..1000))
    }
}
// A normal server-side EOF is a continuation, not a failed connection.
const RESUME_DELAY: Duration = Duration::from_secs(3);
const HEALTHY_CONNECTION: Duration = Duration::from_secs(30);
async fn open_channel() -> Result<Channel> {
    Channel::from_static("https://youtube.googleapis.com")
        .tls_config(ClientTlsConfig::new().with_webpki_roots())
        .map_err(|_| NET)?
        .connect_timeout(Duration::from_secs(15))
        .http2_keep_alive_interval(Duration::from_secs(90))
        .keep_alive_timeout(Duration::from_secs(20))
        .connect()
        .await
        .map_err(|_| NET)
}
async fn stream(
    shared: &Shared,
    g: u64,
    channel: Channel,
    key: &str,
    chat: &str,
    cursor: &mut Cursor,
) -> Result<()> {
    let mut grpc = tonic::client::Grpc::new(channel);
    grpc.ready().await.map_err(|_| NET)?;
    let mut req = tonic::Request::new(wire::Request {
        chat: chat.into(),
        token: cursor.token.clone(),
        parts: ["id", "snippet", "authorDetails"]
            .map(String::from)
            .to_vec(),
    });
    let mut secret = tonic::metadata::MetadataValue::try_from(key).map_err(|_| KEY)?;
    secret.set_sensitive(true);
    req.metadata_mut().insert("x-goog-api-key", secret);
    let path = tonic::codegen::http::uri::PathAndQuery::from_static(
        "/youtube.api.v3.V3DataLiveChatMessageService/StreamList",
    );
    let mut incoming: tonic::Streaming<wire::Page> = grpc
        .server_streaming(req, path, tonic_prost::ProstCodec::default())
        .await
        .map_err(grpc_error)?
        .into_inner();
    let mut received_page = false;
    let started = std::time::Instant::now();
    while let Some(page) = incoming.message().await.map_err(grpc_error)? {
        cursor.advance(&page);
        if started.elapsed() >= HEALTHY_CONNECTION {
            cursor.failures = 0;
        }
        if !received_page {
            shared.update(g, |s| s.status("connected", ""));
            received_page = true;
        }
        let ended = !page.offline.is_empty()
            || page
                .items
                .iter()
                .any(|i| i.snippet.as_ref().is_some_and(|s| s.kind == 4));
        shared.update(g, |s| {
            for m in page.items.into_iter().filter_map(normalize) {
                s.push(m)
            }
        });
        if ended {
            return Err(END);
        }
    }
    if received_page && !cursor.token.is_empty() {
        Ok(())
    } else {
        eprintln!("YouTube StreamList ended without a usable page/token");
        Err(NET)
    }
}
async fn connect(a: &AppHandle, g: u64, handle: String, video: String, key: String) -> Result<()> {
    let state = a.state::<Shared>();
    let key = if key.is_empty() {
        String::from_utf8(
            get_generic_password(SERVICE, "youtube")
                .map_err(|_| ("error", "Masukkan API key atau izinkan akses Keychain."))?,
        )
        .map_err(|_| KEY)?
    } else {
        if !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(KEY);
        }
        set_generic_password(SERVICE, "youtube", key.as_bytes())
            .map_err(|_| ("error", "Gagal menyimpan API key ke Keychain."))?;
        state.update(g, |s| {
            s.view.settings.saved = true;
            let _ = s.view.settings.save(a);
        });
        key
    };
    let api = Api {
        http: Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|_| NET)?,
        key,
    };
    let Some(id) = api.discover(a, g, handle, video).await? else {
        return Ok(());
    };
    state.update(g, |s| s.status("connecting", ""));
    let info = api
        .get(
            "videos",
            &[("part", "liveStreamingDetails,snippet"), ("id", &id)],
        )
        .await?;
    let chat = chat_id(&info)?;
    let mut cursor = Cursor::default();
    // Tonic's Channel reconnects transports if necessary; reuse it across RPCs.
    let mut channel: Option<Channel> = None;
    loop {
        let result = match &channel {
            Some(c) => stream(&state, g, c.clone(), &api.key, chat, &mut cursor).await,
            None => match open_channel().await {
                Ok(c) => {
                    channel = Some(c.clone());
                    stream(&state, g, c, &api.key, chat, &mut cursor).await
                }
                Err(e) => Err(e),
            },
        };
        match result {
            Ok(()) => {
                // Resume via nextPageToken without flashing the reconnect state.
                // Pace short server-side EOFs so they cannot create a tight quota loop.
                cursor.failures = 0;
                tokio::time::sleep(RESUME_DELAY).await;
            }
            Err(NET) => {
                channel = None;
                let delay = cursor.delay();
                state.update(g, |s| {
                    s.status(
                        "reconnecting",
                        &format!(
                            "Koneksi terputus. Mencoba lagi dalam {} detik.",
                            delay.as_secs()
                        ),
                    )
                });
                tokio::time::sleep(delay).await;
            }
            other => return other,
        }
    }
}
pub async fn start(a: AppHandle, g: u64, handle: String, video: String, key: String) {
    if let Err((status, detail)) = connect(&a, g, handle, video, key).await {
        a.state::<Shared>().update(g, |s| s.status(status, detail));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost::Message as _;
    use serde_json::json;
    #[test]
    fn discovery() {
        assert!(matches!(choices(&json!({"items":[]})), Err(OFF)));
        let item = |id: &str| json!({"id":{"videoId":id},"snippet":{"title":id}});
        assert_eq!(
            choices(&json!({"items":[item("one")]})).unwrap()[0].id,
            "one"
        );
        assert_eq!(
            choices(&json!({"items":[item("one"),item("two")]}))
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            chat_id(&json!({"items":[{"liveStreamingDetails":{"activeLiveChatId":"room"}}]})),
            Ok("room")
        );
        assert_eq!(
            chat_id(&json!({"items":[{"liveStreamingDetails":{"actualEndTime":"now"}}]})),
            Err(END)
        );
    }
    #[test]
    fn direct() {
        for url in [
            "a12345678-_",
            "https://youtu.be/a12345678-_?x",
            "youtube.com/live/a12345678-_",
            "https://www.youtube.com/watch?v=a12345678-_&t=11",
        ] {
            assert_eq!(video_id(url).as_deref(), Some("a12345678-_"))
        }
        assert!(video_id("https://example.com/live/a12345678-_").is_none());
    }
    #[test]
    fn errors() {
        assert_eq!(classify(400, "API_KEY_INVALID"), KEY);
        assert_eq!(classify(403, "quotaExceeded"), QUOTA);
        assert_eq!(classify(403, "forbidden"), DENIED);
        assert_eq!(
            grpc_error(tonic::Status::resource_exhausted("limited")),
            QUOTA
        );
        assert_eq!(
            grpc_error(tonic::Status::permission_denied("liveChatEnded")),
            END
        );
    }
    #[test]
    fn disconnect_resume() {
        let mut c = Cursor::default();
        c.advance(&wire::Page {
            token: "resume".into(),
            ..Default::default()
        });
        assert_eq!(grpc_error(tonic::Status::unavailable("offline")), NET);
        for n in [2, 4, 8, 16, 32, 64, 64] {
            assert_eq!(c.delay().as_secs(), n)
        }
        // A single page followed by another failure must not reset backoff.
        c.advance(&wire::Page {
            items: vec![wire::Item::default()],
            ..Default::default()
        });
        assert_eq!(c.delay().as_secs(), 64);
        c.advance(&wire::Page::default());
        assert_eq!(c.token, "resume");
    }
    #[test]
    fn text_only() {
        let item = wire::Item {
            id: "1".into(),
            snippet: Some(wire::Snippet {
                kind: 1,
                text: "<b>🔥</b>".into(),
                ..Default::default()
            }),
            author: Some(wire::Author {
                name: "lalat".into(),
                channel: Some("id".into()),
            }),
        };
        let m = normalize(wire::Item::decode(&*item.encode_to_vec()).unwrap()).unwrap();
        assert_eq!(m.author_channel_id.as_deref(), Some("id"));
        assert_eq!(m.text, "<b>🔥</b>");
        assert!(normalize(wire::Item {
            snippet: Some(wire::Snippet {
                kind: 15,
                ..Default::default()
            }),
            ..item
        })
        .is_none());
    }
}
