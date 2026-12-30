import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  getCurrentWindow,
  LogicalSize,
  LogicalPosition,
} from "@tauri-apps/api/window";
import {
  YoutubeLogo,
  Key,
  Play,
  Stop,
  Lightning,
  Lock,
  LockOpen,
  Copy,
  Check,
  DotsSix,
  ArrowsOutSimple,
  Broadcast,
  Monitor,
  PlugsConnected,
  Eye,
  EyeSlash,
} from "@phosphor-icons/react";
import "@fontsource/bangers/latin-400.css";
import fly from "./assets/insects/fly.png";
import "./style.css";

type Message = {
  id: string;
  displayName: string;
  text: string;
  avatar: string;
};
type Feed = { messages: Message[]; demo: boolean };
type View = {
  settings: { handle: string; saved: boolean; limit: number; top: boolean };
  feed: Feed;
  status: string;
  detail: string;
  choices: { id: string; title: string }[];
  visible: boolean;
  locked: boolean;
  broadcast: boolean;
  url: string;
};
const empty: Feed = { messages: [], demo: false };
const initial: View = {
  settings: { handle: "", saved: false, limit: 5, top: true },
  feed: empty,
  status: "idle",
  detail: "",
  choices: [],
  visible: false,
  locked: false,
  broadcast: false,
  url: "",
};
const labels: Record<string, string> = {
  idle: "Belum terhubung",
  demo: "Demo",
  discovering: "Mencari live",
  select_live: "Pilih live",
  connecting: "Menghubungkan",
  connected: "Terhubung",
  reconnecting: "Menyambung ulang",
  offline: "Belum live",
  quota_exhausted: "Kuota habis",
  error: "Gagal terhubung",
};
const assets = import.meta.glob<string>("./assets/insects/*.png", {
  eager: true,
  import: "default",
});
function ChatRow({ m }: { m: Message }) {
  return (
    <article>
      <img alt="" src={assets[`./assets/insects/${m.avatar}.png`]} />
      <div>
        <b dir="auto">{m.displayName}</b>
        <p dir="auto">{m.text}</p>
      </div>
    </article>
  );
}
function Chat({ feed }: { feed: Feed }) {
  return (
    <div className="chat">
      {feed.demo && <small>DEMO</small>}
      <div className="rows">
        {feed.messages.map((m) => (
          <ChatRow key={m.id} m={m} />
        ))}
      </div>
    </div>
  );
}
function BroadcastOverlay() {
  const [feed, set] = useState(empty);
  useEffect(() => {
    const stream = new EventSource("./events");
    // OBS keeps the document alive when the desktop server restarts. SSE
    // reconnects on its own, but the old JS and CSS stay in memory.
    const controller = new AbortController();
    const currentAssets = (doc: Document) =>
      Array.from(
        doc.querySelectorAll(
          'script[src^="./assets/"],link[href^="./assets/"]',
        ),
      )
        .map((node) => node.getAttribute("src") ?? node.getAttribute("href"))
        .join("|");
    const loaded = currentAssets(document);
    stream.onopen = async () => {
      try {
        const page = await fetch("./", {
          cache: "no-store",
          signal: controller.signal,
        });
        if (!page.ok) return;
        const next = new DOMParser().parseFromString(
          await page.text(),
          "text/html",
        );
        if (next.querySelector("#root") && currentAssets(next) !== loaded) {
          stream.close();
          location.reload();
        }
      } catch {
        // A failed version check must not interrupt chat delivery.
      }
    };
    stream.onmessage = (e) => set(JSON.parse(e.data));
    stream.onerror = () => set(empty);
    return () => {
      controller.abort();
      stream.close();
    };
  }, []);
  return <Chat feed={feed} />;
}
function adjust(e: React.PointerEvent<HTMLButtonElement>, move: boolean) {
  if (e.button !== 0) return;
  const x = e.clientX,
    y = e.clientY;
  const el = e.currentTarget;
  const dx = window.innerWidth - e.screenX,
    dy = window.innerHeight - e.screenY;
  el.setPointerCapture(e.pointerId);
  el.onpointermove = (ev) => {
    if (!el.hasPointerCapture(ev.pointerId)) return;
    if (move)
      getCurrentWindow().setPosition(
        new LogicalPosition(ev.screenX - x, ev.screenY - y),
      );
    else
      getCurrentWindow().setSize(
        new LogicalSize(
          Math.max(220, dx + ev.screenX),
          Math.max(130, dy + ev.screenY),
        ),
      );
  };
  el.onlostpointercapture = () => {
    el.onpointermove = null;
  };
}
function PrivateOverlay({ v }: { v: View }) {
  return (
    <div className={"private " + (v.locked ? "" : "editing")}>
      {!v.locked && (
        <>
          <button className="drag" onPointerDown={(e) => adjust(e, true)}>
            <DotsSix size={20} /> PRIVATE
          </button>
          <button
            className="resize"
            aria-label="Ubah ukuran"
            onPointerDown={(e) => adjust(e, false)}
          >
            <ArrowsOutSimple />
          </button>
        </>
      )}
      <Chat feed={v.feed} />
    </div>
  );
}
function Switch({
  label,
  on,
  change,
}: {
  label: string;
  on: boolean;
  change: () => void;
}) {
  return (
    <button
      role="switch"
      aria-checked={on}
      aria-label={label}
      className="switch"
      onClick={change}
    />
  );
}
function SettingsPage({ v }: { v: View }) {
  const [handle, H] = useState(v.settings.handle),
    [video, V] = useState(""),
    [key, K] = useState(""),
    [showKey, setShowKey] = useState(false),
    [direct, D] = useState(false),
    [error, E] = useState(""),
    [copied, C] = useState(false);
  const { settings: s, feed, status } = v;
  const keyAction = showKey ? "Sembunyikan API key" : "Tampilkan API key";
  const active = [
    "discovering",
    "connecting",
    "connected",
    "reconnecting",
    "select_live",
  ].includes(status);
  const run = async (action: string, id = direct ? video : "") => {
    setShowKey(false);
    E("");
    if (!isTauri()) return E("Jalankan Lalat Chat melalui npm run desktop.");
    if (action === "connect" && !key.trim() && !s.saved)
      return E("Masukkan API key YouTube Data API v3.");
    if (action === "connect" && !(direct ? id : handle).trim())
      return E(
        direct ? "Isi URL atau ID video." : "Isi handle channel YouTube.",
      );
    try {
      await invoke("run", {
        action,
        handle: handle.trim(),
        video: id.trim(),
        key: action === "connect" ? key.trim() : "",
      });
      if (action === "connect") K("");
    } catch (e) {
      E(String(e));
    }
  };
  const toggle = (k: string, on: boolean) => {
    E("");
    invoke("option", { k, on }).catch((e) => E(String(e)));
  };
  const copy = async () => {
    if (!v.url) return;
    E("");
    try {
      await navigator.clipboard.writeText(v.url);
    } catch {
      const input = document.querySelector<HTMLInputElement>("#url");
      input?.focus();
      input?.select();
      if (!input || !document.execCommand("copy"))
        return E("Pilih URL lalu tekan ⌘C.");
    }
    C(true);
    setTimeout(() => C(false), 1800);
  };
  return (
    <main>
      <header>
        <img src={fly} alt="" />
        <h1>
          Lalat <em>Chat</em>
        </h1>
        <span className={"status " + status}>{labels[status]}</span>
      </header>
      <div className="layout">
        <section>
          <h2>
            <YoutubeLogo weight="fill" color="#e63225" size={26} />
            YouTube Live
          </h2>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              run(active ? "stop" : "connect");
            }}
          >
            <label htmlFor="api-key">
              API key{" "}
              <span>
                <Key />
                {s.saved ? "Tersimpan di Keychain" : "macOS Keychain"}
              </span>
            </label>
            <div className="api-key-field">
              <input
                id="api-key"
                type={showKey ? "text" : "password"}
                aria-label="API key"
                autoComplete="off"
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                placeholder={s.saved ? "••••••••••••" : "Masukkan API key"}
                value={key}
                onChange={(e) => {
                  K(e.target.value);
                  if (!e.target.value) setShowKey(false);
                }}
              />
              <button
                type="button"
                disabled={!key}
                aria-label={keyAction}
                title={
                  s.saved && !key
                    ? "Hanya API key yang baru diketik bisa ditampilkan"
                    : keyAction
                }
                onClick={() => setShowKey((visible) => !visible)}
              >
                {showKey ? <EyeSlash /> : <Eye />}
              </button>
            </div>
            <label htmlFor="source">
              {direct ? "URL atau ID video" : "Handle channel"}
              <button type="button" className="link" onClick={() => D(!direct)}>
                {direct ? "Pakai handle" : "Pakai link video"}
              </button>
            </label>
            <input
              id="source"
              autoComplete="off"
              placeholder={direct ? "youtube.com/live/…" : "@namaChannel"}
              value={direct ? video : handle}
              onChange={(e) => (direct ? V : H)(e.target.value)}
            />
            <button className="primary">
              {active ? (
                <Stop weight="fill" />
              ) : (
                <PlugsConnected weight="bold" />
              )}
              {active
                ? "Disconnect"
                : ["error", "offline", "quota_exhausted"].includes(status)
                  ? "Retry"
                  : "Connect"}
            </button>
          </form>
          {(error || v.detail) && (
            <p className="notice" role="status">
              {error || v.detail}
            </p>
          )}
          {v.choices.map((x) => (
            <button
              className="choice"
              key={x.id}
              onClick={() => run("connect", x.id)}
            >
              {x.title}
            </button>
          ))}
          <hr />
          <h2>
            <Monitor />
            PRIVATE
            <button
              className="mini"
              onClick={() => toggle("visible", !v.visible)}
            >
              {v.visible ? <EyeSlash /> : <Eye />}
              {v.visible ? "Sembunyikan" : "Tampilkan"}
            </button>
          </h2>
          <div className="row">
            Selalu di atas
            <Switch
              label="Selalu di atas"
              on={s.top}
              change={() => toggle("top", !s.top)}
            />
          </div>
          <div className="row">
            Teruskan klik
            <button
              className="mini"
              onClick={() => toggle("locked", !v.locked)}
            >
              {v.locked ? <LockOpen /> : <Lock />}
              {v.locked ? "Unlock" : "Lock"}
            </button>
          </div>
          <hr />
          <h2>
            <Broadcast />
            BROADCAST
            <Switch
              label="Broadcast OBS"
              on={v.broadcast}
              change={() => toggle("broadcast", !v.broadcast)}
            />
          </h2>
          {v.broadcast ? (
            <>
              <label htmlFor="url">Browser Source OBS</label>
              <div className="url">
                <input
                  id="url"
                  readOnly
                  value={v.url}
                  placeholder="Menunggu URL lokal…"
                  onFocus={(e) => e.target.select()}
                />
                <button
                  aria-label={copied ? "URL tersalin" : "Salin URL"}
                  disabled={!v.url}
                  onClick={copy}
                >
                  {copied ? <Check /> : <Copy />}
                </button>
              </div>
            </>
          ) : (
            <p className="hint">Nonaktif · Chat tidak dikirim ke OBS.</p>
          )}
        </section>
        <aside>
          <div className="preview">
            <div className="bar">
              <strong>Pratinjau</strong>
              <div className="limits">
                {[5, 10].map((n) => (
                  <button
                    key={n}
                    aria-pressed={s.limit === n}
                    onClick={() => toggle("ten", n === 10)}
                  >
                    {n}
                  </button>
                ))}
              </div>
              pesan
            </div>
            <div className="stage">
              {feed.messages.length || feed.demo ? (
                <Chat feed={feed} />
              ) : (
                <div className="empty">
                  <div className="splash">
                    <img src={fly} alt="" />
                  </div>
                  <h3>{active ? "Menunggu chat" : "Siap nge-chat?"}</h3>
                  <p>
                    {active
                      ? "Pesan terbaru akan muncul di sini."
                      : "Hubungkan YouTube atau coba demo."}
                  </p>
                </div>
              )}
            </div>
            <footer>
              <button
                disabled={active}
                onClick={() => run(feed.demo ? "stop" : "demo")}
              >
                {feed.demo ? <Stop weight="fill" /> : <Play weight="fill" />}
                {feed.demo ? "Stop demo" : "Coba demo"}
              </button>
              <button disabled={active} onClick={() => run("burst")}>
                <Lightning weight="fill" />
                Burst ×12
              </button>
            </footer>
          </div>
        </aside>
      </div>
    </main>
  );
}
function Desktop() {
  const [view, set] = useState<View | null>(isTauri() ? null : initial);
  useEffect(() => {
    if (!isTauri()) return;
    // The private window receives a redacted view without the OBS URL.
    const current = getCurrentWindow();
    const off = current.listen<View>(current.label + "-view", (e) =>
      set(e.payload),
    );
    off
      .then(() => invoke<View>("snapshot"))
      .then((v) => set((prev) => prev ?? v));
    return () => {
      off.then((f) => f());
    };
  }, []);
  if (!view) return null;
  return location.search === "?private" ? (
    <PrivateOverlay v={view} />
  ) : (
    <SettingsPage v={view} />
  );
}
createRoot(document.getElementById("root")!).render(
  !isTauri() && /^\/[a-f0-9]{32}\/$/.test(location.pathname) ? (
    <BroadcastOverlay />
  ) : (
    <Desktop />
  ),
);
