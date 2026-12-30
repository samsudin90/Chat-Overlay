# Lalat Chat

POC pembaca chat publik YouTube untuk macOS Apple Silicon. Buka `release/Lalat Chat.app`. Paket ZIP juga tersedia di folder yang sama. Tanda tangan ad hoc untuk uji lokal, tanpa notarization Apple.

## Uji cepat

1. Klik **Coba demo** tanpa API key untuk 12 pesan berurutan dari 12 penonton dengan avatar berbeda. **Burst ×12** mengganti sesi dengan 12 pesan sekaligus. Label DEMO juga muncul di output jika BROADCAST aktif.
2. Geser lewat pegangan PRIVATE. Tarik sudut kanan bawah untuk mengubah ukuran. **Lock** menyembunyikan pegangan dan meneruskan klik. **Unlock** tersedia di kontrol atau ikon lalat di menu bar. **Selalu di atas** terpisah.
3. Pilih 5 atau 10 pesan, lalu ulangi burst. Naiknya batas tidak mengembalikan pesan yang sudah dibuang. Perbesar tinggi jendela untuk melihat semua baris. Teks per pesan dibatasi tiga baris.
4. **Stop demo** atau **Disconnect** membuang sesi, pesan dan token lanjutan YouTube. URL OBS tetap sama. Tutup jendela utama untuk keluar.

## YouTube

Aktifkan [YouTube Data API v3](https://console.cloud.google.com/apis/library/youtube.googleapis.com) dan buat API key di [Credentials](https://console.cloud.google.com/apis/credentials). Batasi key ke API tersebut. Masukkan di aplikasi, isi @handle, lalu klik **Connect**. Key baru menggantikan entri Keychain `id.lalatgaming.chat` / `youtube` saat Connect. Untuk menghapus key gunakan Keychain Access. Jangan masukkan key ke file proyek, URL OBS atau tangkapan layar.

Handle dan ID channel terakhir yang berhasil diresolusi disimpan bersama preferensi di `~/Library/Application Support/id.lalatgaming.chat/settings.json`. Jika tidak ada live, **Retry** menjalankan pencarian baru. Jika ada beberapa live, pilih judul. Gunakan **Pakai link video** untuk URL YouTube atau ID 11 karakter, termasuk siaran unlisted yang dapat diakses. Jalur ini melewati pencarian channel.

Satu worker Rust memanggil channels.list, search.list dan videos.list sesuai kebutuhan. Transport [streamList gRPC](https://developers.google.com/youtube/data/live/streaming-live-chat) memakai TLS dan x-goog-api-key. Hanya pesan teks ditampilkan. Reconnect stream memakai nextPageToken dan jeda 2–64 detik ditambah jitter. Deduplikasi mencakup 2.000 ID terakhir. Kesalahan pencarian membutuhkan Retry manual. Untuk akses ditolak, periksa pembatasan key dan visibilitas chat. OAuth, chat khusus anggota dan posting tidak didukung.

[Kuota Google](https://developers.google.com/youtube/data/determine_quota_cost) mencantumkan default 100 pencarian per hari, 10.000 unit gabungan untuk endpoint umum dan 5 unit per pemanggilan streamList. Sambungan ulang dapat menambah pemakaian. Periksa batas proyek sebenarnya di Google Cloud.

## OBS

- Gunakan sumber capture card untuk game. Display Capture seluruh Mac bisa merekam PRIVATE dan kontrol, bahkan ketika BROADCAST mati. Mulai dari rekaman lokal singkat dan periksa hasilnya.
- Coba Windowed Projector di Space yang sama jika overlay tertutup layar penuh native. Tauri dan tauri-runtime terkunci di 2.13.1 dengan transparent aktif tanpa macOSPrivateAPI.
- BROADCAST mati setiap aplikasi dibuka. Aktifkan dengan sengaja. Salin seluruh URL lokal termasuk garis miring akhir ke **Sources → Browser** (misalnya 420 × 800). Cukup pasang sekali setelah memperbarui dari versi URL sementara. Port dan token disimpan di `~/Library/Application Support/id.lalatgaming.chat/obs.json` khusus pengguna Mac ini. Jaga kerahasiaan URL. Jika port sedang dipakai, tutup proses yang memakainya lalu aktifkan BROADCAST lagi. Jika OBS dibuka lebih dulu dan halaman kosong, refresh Browser Source setelah Lalat Chat berjalan.
- Axum hanya mendengarkan di 127.0.0.1. Browser Source berlangganan SSE tanpa kontrol, pengaturan atau API key. Matikan BROADCAST untuk mengosongkan output sambil mempertahankan PRIVATE. Jika URL gagal tersalin, pilih kolom URL dan tekan ⌘C.
- Aset asli tersedia di `src/assets/insects/fly.png`. Daftarkan ID tambahan di `src-tauri/src/chat/avatars.rs` dan simpan PNG di `src/assets/insects/`. Pemetaan hash ID channel ke ID ilustrasi dicatat di avatars-pack.tsv dalam folder konfigurasi. Pertahankan ID lama.

## Pengembangan

Gunakan Xcode Command Line Tools, Rust stable dan Node 24 dengan npm. Jalankan dari direktori proyek.

```sh
npm ci
npm run desktop
```

Mode desktop membangun frontend lebih dulu. Jalankan ulang setelah perubahan UI. `npm run dev` hanya untuk pratinjau web tanpa IPC native. Bila membangun dari SSD dengan metadata AppleDouble, gunakan target Cargo di disk internal.

```sh
export CARGO_TARGET_DIR="$HOME/Library/Caches/id.lalatgaming.chat/target"
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --tests -- -D warnings
npm run release
```

Tes SSE membuka port loopback sementara. Build frontend diperlukan sebelum kompilasi Rust karena server OBS menyematkan dist. Skrip rilis membuat paket lokal di release/ pada Mac ARM64.

## Hasil verifikasi

- Build TypeScript/Vite dan paket macOS arm64 berhasil. Tanda tangan ad hoc terverifikasi dan ZIP lolos uji integritas. PNG di src/assets/insects/fly.png identik dengan avatar-lalat.png.
- Sebelas tes Rust lulus, termasuk persistensi URL setelah restart dan konflik port. Cakupannya meliputi pilihan live, parsing video, error API, simulasi putus dan token, normalisasi, pemetaan avatar, batas 5/10 dengan replay ID, serta HTTP/SSE loopback. Tes SSE memeriksa OFF → ON → OFF sambil mempertahankan pesan privat.
- Pada aplikasi macOS, demo berurutan dan burst menampilkan lima pesan terakhir, teks Unicode dan HTML literal. Perubahan ukuran dan posisi tersimpan. Status tombol Lock/Unlock berubah dan BROADCAST kembali mati setelah aplikasi dimulai ulang.
- Belum diverifikasi dengan API key asli, live YouTube, izin Keychain, klik menembus ke aplikasi lain, Unlock lewat menu bar, transparansi di atas proyektor, atau output OBS. Pengujian tidak mengirim chat maupun memulai siaran.

## Uji lapangan yang tersisa

1. Bandingkan OBS saja dan OBS dengan PRIVATE selama minimal 15 menit menggunakan scene, capture card, resolusi dan encoder yang sama. Catat CPU dan RAM di Activity Monitor serta rendering lag dan encoding lag di OBS → View → Stats.
2. Periksa keterbacaan dan transparansi di atas permainan gelap dan terang. Uji Lock dengan klik pada proyektor, lalu Unlock lewat menu bar. Verifikasi rekaman lokal dengan BROADCAST mati, aktif, lalu mati lagi.
3. Sambungkan live publik sebagai pembaca. Untuk verifikasi 60 menit, buat live unlisted sendiri secara manual, tempel tautan dan kirim komentar biasa dari perangkat sendiri. Periksa sambungan ulang dan pastikan pesan tidak rangkap. Jangan gunakan live orang lain untuk pengujian beban.
