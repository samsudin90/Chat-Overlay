# Lalat Chat — Brief POC untuk Codex

## 1. Tujuan
Buat desktop app macOS ringan untuk membaca live chat YouTube saat bermain Nintendo Switch 2 melalui OBS/capture card di MacBook Air M4 (RAM 16 GB). Chat mengambang di atas preview/proyektor gameplay dan secara default hanya terlihat oleh streamer, bukan penonton. Aplikasi mandiri, bukan plugin OBS. Fokus POC: YouTube saja, tanpa hosting berbayar, tanpa AI/TTS atau platform lain.

## 2. Keputusan stack
- Tauri v2 + Rust (backend dan native window), React + TypeScript (UI), Vite; gunakan CSS ringan, boleh shadcn/ui untuk settings, bukan template dashboard generik.
- Rust: Tokio, reqwest/serde untuk API JSON; implementasikan server-streaming YouTube menggunakan transport resmi yang didokumentasikan (HTTP streaming atau gRPC/tonic sesuai dokumentasi terkini).
- Satu service chat di Rust; distribusikan state ke private overlay via Tauri events, dan ke Browser Source OBS via server HTTP lokal (mis. Axum + SSE). Jangan fetch YouTube dari dua UI terpisah.
- Simpan setting lokal. API key disimpan aman di macOS Keychain atau secret store lokal; jangan commit atau kirim ke frontend/browser source/log.
- Target terlebih dahulu Apple Silicon macOS; pelajari dukungan transparent window sesuai versi Tauri yang dipin. Tauri runtime 2.12.1 ke atas telah menghapus keharusan macOSPrivateAPI untuk transparency; verifikasi versi yang dipakai.

## 3. Alur pengguna
1. Buka aplikasi; tampilan settings sederhana punya input API key (masked) dan handle channel YouTube, mis. @namaChannel.
2. Simpan handle dan channel ID. Klik Connect. Jika tidak sedang live, tampilkan status "Belum live" dan tombol Retry; jangan polling pencarian setiap detik.
3. Jika tepat satu live aktif, hubungkan otomatis. Jika lebih dari satu, tampilkan daftar judul agar pengguna memilih. Jika pencarian tidak menemukan live (mis. unlisted), sediakan fallback paste URL/video ID.
4. Munculkan overlay pribadi; posisi bebas, ukuran dapat di-resize. Saat edit mode, ada drag handle dan resize handle; saat lock mode, window click-through (klik diteruskan ke aplikasi di bawah). Sediakan tombol Unlock melalui control window/menu tray yang tetap bisa digunakan saat overlay dikunci. Always-on-top merupakan toggle terpisah.
5. Untuk siaran, aktifkan Broadcast Overlay secara eksplisit dan salin URL Browser Source lokal ke OBS; default OFF. Beri label jelas PRIVATE dan BROADCAST di control window, jangan menampilkan tombol kontrol pada overlay siaran. Stop/Disconnect menghentikan task dan status koneksi.

## 4. Tampilan chat
- 5 komentar terbaru sebagai default; pilihan 5 atau 10. Pesan baru masuk di bawah, lama naik dan keluar ketika limit tercapai. Auto-scroll, tidak perlu history panjang atau animasi berat.
- Avatar kecil, display name dan pesan, wrap teks, arah teks dan emoji Unicode yang aman. Untuk pesan panjang, batasi tinggi/max lines agar tidak menutupi layar. Gunakan plain text, jangan render HTML dari penonton.
- Window/background keseluruhan transparan, setiap pesan cukup kontras untuk terbaca di atas gameplay terang atau gelap. Tidak ada blur/glassmorphism, gradient, neon, panel dashboard atau animasi berlebihan.
- Identitas Lalat Gaming: gaya komik/sticker tengil, palet hitam arang, krem hangat dan merah tomat. Garis tebal, ekspresi usil, siluet mudah dibaca di ukuran kecil. Gunakan font sans yang jelas. Contoh ukuran avatar 32–40 logical px; nama jelas, pesan lebih dominan. Layout responsif sesuai ukuran window.
- Aset POC yang sudah disetujui pengguna: **avatar-lalat.png**, PNG RGBA transparan, 1254 × 1254. Download dari [aset avatar lalat yang sudah disetujui](https://chatgpt.com/library?file_id=libfile_fde3_f-2d5074b6d7dc81918aa77e98449665e4_2e38248414108191bdfc8cf65757756e&account_id=personal) dan letakkan di `src/assets/insects/fly.png`. Gunakan gambar ini sebagai referensi visual, bukan membuat avatar generik lain. Jika agen tidak bisa mengakses link, minta file PNG yang sudah diberikan di chat; jangan pura-pura aset tersedia.
- POC dapat menggunakan satu aset fly terlebih dahulu. Target set berikutnya: 12 avatar serangga orisinal (lalat, nyamuk, kecoak, semut, kumbang, capung, dll.) bergaya sama; belum perlu generate semua sampai POC bekerja. Mapping deterministik dari authorDetails.channelId dengan hash stabil ke daftar aset. Nama display bukan identifier unik. Bila aset baru ditambah, jaga mapping yang sudah dipakai melalui ID aset stabil. Tidak memerlukan AI atau request gambar saat live.

## 5. Integrasi YouTube
API resmi YouTube Data API v3. Penggunaan POC pribadi, baca chat publik; jangan scraping internal atau menciptakan komentar pada akun orang lain.
1. `channels.list?part=id,snippet&forHandle=...` -> channel ID.
2. `search.list?part=snippet&channelId=...&eventType=live&type=video` -> video ID live aktif yang ditemukan. Simpan channel ID agar tidak lookup ulang tanpa kebutuhan. Search punya batas kuota tersendiri; jalankan ketika Connect/Retry, bukan loop cepat.
3. `videos.list?part=liveStreamingDetails,snippet&id=...` -> `liveStreamingDetails.activeLiveChatId`. Jika tidak ada chat aktif, tampilkan status yang tepat. Fallback input video ID langsung melewati pencarian channel.
4. `liveChatMessages.streamList` dengan `liveChatId` dan part `id,snippet,authorDetails`, gunakan API key untuk chat publik. Pesan masuk melalui koneksi server-streaming, bukan request baru per komentar. Alternatif polling resmi `liveChatMessages.list` hanya jika diperlukan; hormati `pollingIntervalMillis` dan lanjutkan `nextPageToken`. Jangan menggunakan loop request per detik.
5. Deduplicate berdasarkan message ID; simpan resume token, reconnect saat putus dengan exponential backoff + jitter, hentikan jika live berakhir/kuota habis, bedakan invalid key, forbidden/private, offline dan network error. Hormati limit dan error API. Jangan mengirim output demo bercampur data live.
6. Chat private/member-only berpotensi membutuhkan OAuth; bukan scope POC. Jangan menambah Google login sebelum kebutuhan jelas. Setup API: buat/enable YouTube Data API v3 di Google Cloud, buat key dibatasi ke API tersebut. Hindari memasukkan key ke URL OBS atau screenshot/log.

Kuota berdasarkan dokumentasi Google saat brief dibuat: default 10.000 unit per hari untuk endpoint umum, search.list mempunyai pembatas tersendiri 100 panggilan harian, streamList tercantum 5 unit per panggilan. Ini bukan batas panjang live; sesi satu jam bisa berjalan selama koneksi aktif dan kuota tersedia. Cek kembali kuota aktual proyek dan penghitungan pada implementasi; jangan klaim tidak terbatas.

## 6. Arsitektur dan state
- Rust: `youtube/` (channel resolution, live discovery, chat transport), `chat/` (normalized message, ring buffer, dedupe, session state), `overlay/` (Tauri events, local HTTP/SSE), `settings/` dan `main.rs`.
- React: `SettingsPage`, `PrivateOverlay`, `BroadcastOverlay`, shared `ChatRow`/theme. Aset/font dipaketkan lokal. Jangan menjalankan dua ingestion worker.
- Model pesan: id, authorChannelId (opsional jika API tidak tersedia), displayName, text, publishedAt, type. Untuk POC fokus text messages; event lain boleh diabaikan secara eksplisit, bukan gagal parse.
- State: idle, discovering, select_live, connecting, connected, reconnecting, offline, quota_exhausted, error. Connect/Disconnect idempotent; pembatalan worker lama saat berganti channel dan bersihkan buffer sebelumnya.
- Browser Source: bind server hanya ke 127.0.0.1, gunakan port lokal yang tampil di settings dan URL/route token acak selama session, serve static app dan SSE endpoint; jangan expose API key/settings privat. Default server/route broadcast tidak menampilkan pesan sampai user mengaktifkan. Setelah dinonaktifkan, overlay OBS harus kosong; tidak ada screen capture tambahan.
- Private window: transparent, frameless, always-on-top toggle, resizable, drag region dan setIgnoreCursorEvents; capability Tauri minimal, kontrol lock dari window/tray terpisah. Jika OBS fullscreen projector berada di macOS Space terpisah atau always-on-top bertabrakan, uji windowed projector yang memenuhi layar; jangan mengklaim pasti bisa melayang di fullscreen native. Simpan posisi/ukuran, validasi masih pada layar saat startup/resolusi berubah.

## 7. Pengujian / acceptance criteria
A. Demo offline tanpa API: generator fake message yang jelas berlabel DEMO, kirim 12 pesan berurutan dan burst, cek limit 5/10, autoscroll, nama/pesan/emoji, resize, drag, always-on-top, transparansi dan unlock dari tray. Cek key tidak diperlukan.
B. Live publik milik channel lain (read-only): gunakan handle atau link live yang sudah aktif, pastikan nama dan chat asli masuk; lakukan mock test multiple live/no live/invalid API key/network disconnect/duplicate/token. Jangan post komentar atau melakukan load test pada live orang lain.
C. OBS end-to-end: pengguna buat sesi YouTube unlisted untuk kanal sendiri secara manual (jangan go live otomatis). Kalau discovery tidak menemukan unlisted, paste URL. Capture card tetap source gameplay, bukan display capture seluruh Mac. Kirim pesan uji dari akun/perangkat pengguna dengan normal; cek chat tampil 1 jam/reconnect tanpa request ganda. Rekam lokal dulu untuk memastikan private overlay tidak terlihat pada hasil rekaman/program output, lalu aktifkan Browser Source dengan sengaja dan cek chat terlihat. Matikan broadcast, pastikan chat hilang dari output tetapi private tetap ada.
D. Performa: bandingkan OBS saja vs OBS + overlay pada scene/capture/settings yang sama; Activity Monitor RAM/CPU dan OBS View > Stats rendering/encoding lag. Target tidak menambah lag secara nyata, bukan janji angka RAM. Ring buffer kecil; batasi render dan tidak ada animasi terus-menerus. Test minimal 15 menit lokal dan live 60 menit ketika pengguna siap; jika belum melakukan live benar-benar, tandai tes belum dilakukan.

## 8. Tahapan implementasi
1. Bootstrap Tauri + React dan make demo data; buktikan overlay transparent / move / resize / lock / unlock dengan OBS projector sebelum mengintegrasikan API.
2. Hubungkan API publik dari Rust, implementasi discovery handle dan fallback video ID, unit tests normalisasi/dedupe/limit/reconnect.
3. Tambahkan browser source server lokal, berbagi satu state, toggle default OFF, tes dua mode.
4. Polish identitas visual berdasarkan avatar yang dilampirkan, settings dan error states. Lanjutkan asset pack hanya setelah proof of concept.
5. Dokumentasikan cara run dev, build macOS, konfigurasi API key, OBS Browser Source, troubleshooting dan hasil tes yang benar-benar dijalankan.

Tidak perlu: akun aplikasi, database cloud, login wajib, payment, server publik, multi-platform TikTok/Twitch, TTS/AI, chat moderation/posting, distribusi App Store, integrasi klip/censor. Semua itu di luar POC. Gunakan nama Lalat Chat sebagai working title, bukan keputusan final brand.

## 9. Referensi resmi
- https://developers.google.com/youtube/data/reference/rest/v3/channels/list
- https://developers.google.com/youtube/data/reference/rest/v3/search/list
- https://developers.google.com/youtube/data/reference/rest/v3/videos
- https://developers.google.com/youtube/data/reference/rest/v3/liveChatMessages/streamList
- https://developers.google.com/youtube/data/live/streaming-live-chat
- https://developers.google.com/youtube/data/reference/rest/v3/liveChatMessages/list
- https://developers.google.com/youtube/data/determine_quota_cost
- https://v2.tauri.app/reference/javascript/api/namespacewindow/
- https://v2.tauri.app/release/tauri-runtime/v2.12.1/
- https://obsproject.com/kb/power-of-projectors

Brief ini berisi requirement POC, bukan klaim bahwa implementasi sudah selesai atau sudah dites. Mulai dari fase 1, dan laporkan keterbatasan yang ditemukan sebelum memperbesar scope.
