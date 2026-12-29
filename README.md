# Super Terminal

Satu jendela untuk semua pekerjaan Codex, Claude Code dan Antigravity CLI di Windows x64: apa yang sedang berjalan, apa yang menunggu kamu, dan apa yang sudah selesai.

## Super Terminal Rust 3.6.4

Panduan bergambar: [docs/Panduan-Super-Terminal.pdf](docs/Panduan-Super-Terminal.pdf). Teknologi dan hasil ukurnya: [docs/Teknologi-Super-Terminal.pdf](docs/Teknologi-Super-Terminal.pdf)

### Pekerjaan

Layar awal menampilkan semua percakapan 45 hari terakhir (maksimal 100 per akun), termasuk yang dibuka di luar aplikasi ini. Yang terbaru ada di atas, dikelompokkan per hari (**Hari ini**, **Kemarin**, lalu tanggalnya). Ikon di kiri menunjukkan statusnya, dan namanya muncul saat kursor diarahkan ke baris:

| Status | Artinya |
|---|---|
| **Terblokir** | Ada penghalang yang harus dibereskan dulu: akses, izin, login, layanan mati, atau menunggu orang lain |
| **Butuh kamu** | Tertahan sampai kamu bertindak: izin, akses Chrome atau repo, login, pertanyaan, error, kuota habis |
| **Hasil baru** | Agen selesai menjawab dan belum kamu lihat |
| **Berjalan** | Agen sedang bekerja di sini atau di jendela lain |
| **Lanjut nanti** | Kamu menundanya, lewat tombol atau dengan bilang "lanjut nanti" / "continue later" ke agen |
| **Dihentikan** | Agen dihentikan sebelum selesai: Esc, terminal ditutup, atau aplikasi ditutup |
| **Baru dikerjakan** | Sudah selesai dan sudah kamu buka, sampai 3 jam setelah dibuka |
| **Belum selesai** | Masih ada sisa pekerjaan |
| **Selesai** | Tidak ada lagi yang perlu dilakukan |

Sapaan dan pertanyaan lepas disembunyikan di **Lainnya → Obrolan**. Klik satu baris untuk melihat prompt terakhir, posisi, dan langkah berikutnya. Kalau statusnya keliru, pilih **Tandai selesai** atau **Buka lagi**. Pilihanmu berlaku sampai percakapan itu berubah.

**Terblokir** dan **Butuh kamu** juga menjadi saringan di atas daftar, dan bisa digabung dengan satu proyek.

### Blocker

Agen kadang menutup jawabannya dengan rapi padahal sebagian pekerjaan tertahan, misalnya karena sesi Teleport habis atau folder Google Drive belum dibagikan. Pekerjaan seperti itu masuk ke **Terblokir**, bukan **Selesai**, lengkap dengan penghalangnya, tindakan yang kamu perlukan, yang tertunda, dan tingkat kepentingannya.

Setelah beres, klik **Sudah beres, lanjutkan**. Agen diminta mengecek ulang lalu meneruskan pekerjaannya. Statusnya ditentukan oleh penulis rekap. Tanpa penulis rekap, aplikasi hanya mengenali kalimat umum seperti "belum punya akses". Pekerjaan yang terakhir aktif sebelum 20 Desember 2026 tidak dihitung terblokir. Tanggalnya bisa diubah di **Pengaturan**.

### Bukti

Mati secara bawaan. Klik **Bukti** di samping folder untuk memintanya di chat baru berikutnya, dengan atau tanpa PDF. Agen menulis hasil yang diharapkan, screenshot, dan benchmark ke `%LOCALAPPDATA%\SuperTerminal\bukti`. Aplikasi memeriksa bentuk laporannya, menampilkannya di detail pekerjaan, dan mencetak PDF lewat Microsoft Edge.

Bukti terkunci ke satu chat, bukan ke proyek. Setiap chat punya ID sendiri, misalnya `BKT-7F3A`, yang tampil di header terminal dan detail pekerjaan dan bisa dicari. Agen diminta menutup jawabannya dengan blok tetap:

```
BUKTI BKT-7F3A
1. LULUS | Daftar tersaring
2. BELUM | Cepat
Total: 1 lulus, 0 gagal, 1 belum
Screenshot: 2 | Benchmark: 1
Laporan: C:\...\bukti\<id>\laporan.json
```

### Lanjutkan

Tombol **Lanjutkan** membuka terminal. Kamu bisa memilih akun dan modelnya dulu:

- **Akun yang sama** melanjutkan percakapan aslinya dengan konteks penuh.
- **Akun atau agen lain** memulai percakapan baru. Agen itu membaca paket singkat (maksimal sekitar 9.700 karakter) berisi tujuan, prompt terakhir, posisi, jawaban terakhir dan keadaan Git, ditambah lokasi transkrip lengkap. Cara ini juga dipakai kalau folder asalnya sudah dihapus. Isi paket terkirim ke penyedia model tujuan.

**Lewat chat:** ketik `lanjut di akun Kerja` atau `lanjut di akun lain` ke agen yang sedang terbuka. Super Terminal langsung membuka terminal akun itu dengan percakapan yang sama. Tanpa nama, dipilih akun dengan sisa kuota terbanyak. Hanya kalimat pendek seperti itu yang dikenali. Di Claude Code prompt ini tidak dikirim ke model. Di Codex dan Antigravity permintaannya dibaca dari transkrip, lalu agen lama dihentikan.

**Lanjut nanti** diingatkan lewat notifikasi Windows tiap 4 jam saat tidak ada blocker, sampai kamu melanjutkannya atau memilih **Hapus pengingat**.

Sepuluh paket terakhir per folder tersimpan di `%LOCALAPPDATA%\SuperTerminal\handoff`.

### Rekap otomatis

Satu akun Claude Code atau Codex menulis judul, proyek, status dan posisi setiap percakapan. Pilih akun dan modelnya di **Pengaturan → Penulis rekap**, atau pilih **Mati**. Fitur ini mati di pemasangan baru. Akun yang dulu dipilih untuk Notulis tetap dipakai, dengan model `haiku` untuk Claude.

- Potongan percakapan 14 hari terakhir dari semua agen dikirim ke akun itu dan memakai kuotanya. Hanya percakapan yang berubah yang dikirim, maksimal 12 sekaligus.
- Prosesnya berjalan tanpa alat dan tanpa menyimpan sesi. Pola kata sandi dan token disamarkan sebisanya, jadi tetap hindari menulis rahasia di prompt.
- Tanpa penulis, aplikasi mengambil kalimat dari jawaban agen dan recap bawaan Claude Code.

### Akun

Akun yang sudah masuk terlihat di panel kiri. Akun Codex dan Claude juga menampilkan sisa kuota 5 jam dan mingguan serta waktu reset. Akun Codex menambahkan akhir periode dan jumlah reset tersimpan (↻). Kuota Claude ditanyakan ke Claude Code setiap 3 menit tanpa mengirim prompt. Cek ini tetap jalan walau `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` aktif, dengan telemetri dan laporan error dimatikan.

- **Klik akun** menampilkan terminal terakhirnya, atau membuka yang baru kalau belum ada.
- **Tombol +** di baris akun selalu membuka terminal baru.
- **Pindah akun** di atas terminal melanjutkan pekerjaan yang sama dengan akun lain.
- Folder untuk terminal baru dipilih di atas daftar akun.
- **⋯ → Keluar** mengakhiri sesi dan menghilangkan akun dari panel kiri. Riwayat percakapan tetap tersimpan.
- Klik **+** di samping **Akun** untuk masuk lagi ke profil lama atau menambah akun baru. Profil tambahan yang sudah keluar juga bisa dihapus dari menu ini.

| Layanan | Cara masuk | Akun ganda |
|---|---|---|
| Codex | ChatGPT di browser, kode perangkat, kunci API, access token | Ya, lewat `CODEX_HOME` |
| Claude Code | Langganan Claude, Anthropic Console, SSO | Ya, lewat `CLAUDE_CONFIG_DIR` |
| Antigravity | Google di browser, tautan dan kode | Tidak. CLI menyimpan satu login per pengguna Windows |

Sebagian login Anthropic Console disimpan untuk seluruh pengguna Windows sehingga bisa berlaku di akun Claude lain.

### Akses penuh

Semua agen yang dibuka dari aplikasi ini bekerja tanpa meminta izin. Codex memakai `--sandbox danger-full-access --ask-for-approval never`. Claude Code dan Antigravity memakai `--dangerously-skip-permissions`. Agen bisa mengubah dan menghapus file, menjalankan perintah, dan memakai internet. Buka hanya folder yang kamu percaya.

### Riwayat

**Riwayat** menampilkan setiap prompt dan hasilnya per hari, dari semua akun. Di rincian pekerjaan, **Semua prompt dan hasil** menampilkan satu percakapan utuh. Keduanya dibaca langsung dari transkrip CLI di komputer ini, tanpa memakai kuota.

### Notifikasi

Notifikasi Windows muncul setiap kali agen selesai, butuh kamu, atau gagal, berisi prompt terakhir dan hasilnya. Pekerjaan yang selesai di luar aplikasi juga diberitahukan. Terminal yang sedang kamu lihat tidak memunculkannya. Blocker memakai notifikasi peringatan sendiri dan diingatkan lagi tiap 4 jam. Dugaan izin Chrome dan izin folder dibaca dari tulisan di layar terminal, jadi bisa meleset. Antigravity tidak melaporkan status, jadi statusnya bisa terlambat sekitar 30 detik.

### Prioritas CPU

Super Terminal menjalankan Codex, Claude Code, dan Antigravity dengan prioritas CPU `BelowNormal`, termasuk saat melanjutkan percakapan. Proses yang dibuka agen, seperti tes dan kompilasi, mewarisi prioritas itu kecuali jika menentukan prioritas sendiri. Saat CPU sibuk, aplikasi lain mendapat giliran lebih dulu dan tes bisa selesai lebih lama.

Prioritas jendela Super Terminal, proses login, dan PowerShell yang kamu buka langsung tetap seperti biasa.

### Durasi, RAM, dan SSD terminal

Saat agen bekerja, **Jalan** di panel kiri menunjukkan durasi sejak status berjalan terakhir. Saat agen selesai, jamnya berhenti di lama kerja terakhir. Saat agen menunggu kamu, jamnya dijeda. Di bagian atas chat, **Dibuka** menunjukkan pukul berapa tab dibuka. Format waktunya menit dan detik, ditambah jam jika sudah satu jam.

Super Terminal membaca RAM privat proses CLI dan proses anak dalam grup Windows milik tab itu sekitar 3, 30, dan 120 detik setelah terminal dibuka. Sesudahnya angka tetap menunjukkan sampel terakhir. Arahkan penunjuk ke **RAM** untuk melihat waktu ukur dan jumlah proses. Klik untuk mengukur lagi. Angka memakai MB dan GB desimal. Memori tampilan bersama seperti WebView2 dan proses konsol terpisah tidak dibagi ke tab. Tanda **—** berarti sampel lengkap belum tersedia.

**SSD** menunjukkan data yang ditulis semua proses di terminal itu sejak dibuka. Windows ikut menghitung data antarproses, jadi angkanya batas atas.

### Penyimpanan

**Penyimpanan** di panel kiri menampilkan sisa SSD, ukuran data Super Terminal per akun, dan cache yang bisa diunduh ulang. **Bersihkan cache** menghapus `.tmp` dan `cache` milik profil Codex tambahan yang sedang tidak dipakai. Login, pengaturan, dan percakapan tidak disentuh, begitu juga folder CLI utama seperti `.codex`.

Satu menit setelah dibuka, aplikasi menghapus sendiri sisa unduhan plugin yang terputus dan cache akun yang sudah dihapus lebih dari sehari. Cek kuota tidak lagi mengunduh katalog plugin.

### Pintasan

| Pintasan | Fungsi |
|---|---|
| Ctrl+Shift+K | Lompat cepat ke terminal, akun, atau pekerjaan |
| Alt+1…9 | Pindah ke akun ke-1 sampai 9 |
| Ctrl+Shift+T | Terminal baru di akun aktif |
| Shift+Enter | Buat baris baru di chat tanpa mengirim pesan |
| Ctrl+Tab | Terminal berikutnya |
| Ctrl+Shift+J | Hal berikutnya yang butuh kamu |
| Ctrl+Shift+H / Y | Pekerjaan / Riwayat |
| Ctrl+Shift+F | Cari pekerjaan |
| Ctrl+Shift+P | PowerShell |
| Ctrl+Shift+W | Tutup terminal |
| Ctrl+Shift+B | Sembunyikan panel kiri |
| Ctrl+C | Salin teks yang dipilih. Tanpa pilihan, menghentikan program |
| Ctrl+V | Tempel teks, gambar, atau file. Klik kanan, Shift+Insert dan Ctrl+Shift+V juga bisa |
| Ctrl + / - / 0 | Ukuran tulisan |

### Data

Semua ada di `%LOCALAPPDATA%\SuperTerminal`: akun di `profiles-v3.json`, rekap di `digest.json`, perbaikan status dan nama proyek di `work.json`. Riwayat CLI hanya dibaca. Berkas versi lama (`profiles-v2.json`, `projects.json`, `notulis.json`) tidak diubah.

## Membangun Super Terminal Rust

Aplikasi memerlukan WebView2 Runtime. Untuk membangun, siapkan Rust dan Node.js, lalu jalankan dari folder proyek:

```powershell
npm.cmd ci
.\scripts\install-rust.ps1 -Run
```

Skrip ini menjalankan tes sebelum memasang. CLI dicari di `%LOCALAPPDATA%\agy\bin`, `%USERPROFILE%\.local\bin` dan folder absolut pada `PATH`. [Audit versi 2.x](AUDIT-RUST.md) masih tersedia sebagai arsip.

## Super Terminal 1.1.0 dengan Electron

Bagian ini sampai **Akses dan penyimpanan** menjelaskan versi Electron. Buka **Super Terminal** dari Desktop atau Start. Profil **Utama** mengikuti sesi Codex bawaan di komputer ini. Jika akun Plus aktif, versi Electron membuka Codex otomatis saat pertama kali memilih profil. Gunakan menu panah atau pintasan untuk membuka terminal lain.

## Tambah dan pindah akun Codex

1. Klik **Tambah akun** dan beri nama yang mudah dibedakan.
2. Pilih **Masuk dengan ChatGPT**. Di browser, pilih akun tujuan dan selesaikan verifikasi OpenAI. Edge InPrivate membantu memilih akun berbeda. Jika browser masih memilih akun sebelumnya, gunakan opsi ganti akun di halaman resmi.
3. Setelah masuk, periksa email profil. Dua profil dengan email yang sama bisa menunjukkan kuota akun yang sama.
4. Klik nama akun di panel kiri atau tekan **Alt+1** sampai **Alt+9** untuk berpindah.

Saat berpindah akun, tab dan proses profil lain tetap berjalan. Percakapan dan riwayat tetap di profil asal. Jika dua akun membuka folder kerja yang sama, keduanya bisa mengubah file yang sama.

## Membaca status pekerjaan

Saat Codex melaporkan bahwa respons sudah selesai, tab dan panel akun menampilkan **Selesai**. Kamu bisa langsung mengirim pesan berikutnya di tab yang sama. Saat Codex mulai mengerjakannya, status kembali menjadi **Berjalan**. **Menunggu** berarti Codex menunggu jawabanmu. **Gagal** menandai kesalahan.

Jika beberapa tab memakai satu akun, panel akun mengutamakan pekerjaan yang berjalan atau menunggu masukan. Lihat setiap tab untuk memeriksa hasilnya. Status mengikuti sinyal [OSC 7501](https://www.superlogical.com/rex/docs/build/program-status) dari CLI. PowerShell dan CLI yang tidak mengirim sinyal tetap berstatus **Terbuka** sampai proses berakhir. Keluar dengan kode 0 menampilkan **Selesai**. Menutup tab terakhir mengembalikan status akun ke **Berhenti**.

Menutup aplikasi menghentikan terminal dan menyimpan pilihan profil. Untuk membuka riwayat Codex saat kembali, pilih panah di dekat tombol **+** lalu **Riwayat Codex**.

## Membaca kuota

Persentase menunjukkan sisa kuota Codex untuk rentang 5 jam dan mingguan yang dikembalikan server. Jadwal reset memakai WIB. Tanda ? berarti rentang atau data belum tersedia. Status pembatasan dari server tetap berlaku. Aplikasi tidak memindahkan penggunaan antarprofil, membeli kredit, atau melakukan reset otomatis.

Di **Super Terminal Rust**, kuota, waktu reset, dan reset manual semua akun ada di **Akun**. Tanda ↻ dan jumlahnya tetap terlihat saat panel ringkas, dan berwarna hijau kalau bisa dipakai sekarang. Klik kanan akunnya lalu pilih **Pakai reset** untuk membuka terminalnya, ketik `/usage`, dan pilih **Redeem reset**.

Jika akun Plus punya reset manual, panel akun menampilkan jumlahnya dan waktu kedaluwarsa terdekat jika tersedia. **Bisa reset** berarti salah satu kuota tersisa di bawah 80%, atau di bawah 100% dalam 48 jam terakhir sebelum reset kedaluwarsa. **Reset tersimpan** berarti aplikasi belum bisa memastikan syarat itu terpenuhi. Ketik `/usage` di tab Codex akun tersebut untuk memeriksa dan mengonfirmasi pemakaian sesuai [panduan reset OpenAI](https://help.openai.com/en/articles/20001498-how-resets-work-in-codex). Melihat panel tidak memakai jatah reset.

Selama aplikasi terbuka, semua profil dicek tiap 3 menit dan setelah Windows bangun. Tombol ↻ meminta pengecekan segera. Jika jaringan gagal, periksa waktu data terakhir. Codex mengelola sesi login dan penyegarannya. Saat autentikasi gagal, aplikasi meminta penyegaran resmi sekali lagi. Bila OpenAI mencabut sesi atau meminta verifikasi, selesaikan login ulang untuk profil tersebut.

**Akhir periode** berasal dari tanggal periode pada sesi lokal Codex jika tersedia dan cocok dengan akun. Tanggal ini dapat tertinggal setelah pembayaran. Perpanjangan otomatis bisa membuat periode berikutnya langsung berlaku. Untuk konfirmasi buka **Langganan ChatGPT**, pastikan email di browser sesuai, lalu lihat **Settings → Billing**. Untuk langganan via toko aplikasi, cek detail di toko masing-masing. Tanggal manual di menu **… → Pengaturan akun** menggantikan tampilan otomatis sampai dikosongkan.

## Akses dan penyimpanan

- Codex di dalam aplikasi dimulai dengan `--sandbox danger-full-access --ask-for-approval never`. Codex dapat mengubah atau menghapus file dan menjalankan perintah tanpa konfirmasi, sesuai hak pengguna Windows yang sedang masuk. Gunakan pada proyek tepercaya.
- Semua profil berjalan di pengguna Windows yang sama. Pemisahan folder login tidak membatasi akses file antarterminal.
- Profil Utama memakai `%USERPROFILE%\.codex`. Logout dari Codex lain yang memakai folder tersebut juga memengaruhi profil Utama.
- Profil tambahan masing-masing memakai `CODEX_HOME` tersendiri di `%LOCALAPPDATA%\SuperTerminal\profiles`. Codex menyimpan sesi dalam `auth.json`. Folder data aplikasi dibatasi bagi pengguna Windows ini dan SYSTEM. Jangan unggah atau bagikan folder itu. Kata sandi dan OTP diisi hanya di halaman resmi.
- Aplikasi membaca data akun dan kuota melalui Codex App Server lokal dengan stdio. Hanya tanggal periode yang diambil dari metadata sesi untuk ditampilkan. Kredensial autentikasi tidak dikirim ke panel akun. Berkas `profiles.json` memuat pengaturan, nama profil, tanggal manual, dan sidik jari email untuk menghindari tertukarnya tanggal manual.
- **… → Keluarkan akun** mengakhiri login Codex profil tambahan tersebut dan menghapus entri dari daftar. Riwayat lokal profil tetap ada di disk. Untuk berpindah, cukup klik akun lain.

## Pengembangan

Gunakan Windows x64 dan Node.js 22.12 atau lebih baru. Versi CLI yang diuji mencakup Codex 0.180.0, Antigravity 1.6.4 dan Claude Code 2.1.330. Untuk profil ChatGPT gunakan Codex CLI resmi dari npm.

Skrip `install-rust.ps1` menjalankan tes sebelum memperbarui aplikasi. Untuk menguji kedua CLI asli di profil sementara, gunakan `$env:ST_TEST_AGENTS='1'` lalu jalankan `.\native\target\release\super-terminal.exe --smoke-test` setelah instalasi. Uji ini membuka dua CLI tanpa mengirim prompt. Hapus pengaturan uji dengan `Remove-Item Env:ST_TEST_AGENTS` sesudahnya.

Untuk versi Electron, jalankan perintah berikut.

```powershell
npm.cmd ci
npm.cmd exec -- install-electron
npm.cmd test
npm.cmd start
```

Jalankan `npm.cmd run test:agents` untuk menguji Antigravity dan Claude Code dengan Codex dinonaktifkan. `npm.cmd run test:desktop` memakai sesi Plus bawaan dan satu profil uji kosong. Lihat hasil uji kedua di `build\desktop.log`. Keduanya tidak mengirim prompt ke model. `npm.cmd run build` membuat folder aplikasi di `build`. Untuk memasang ulang setelah mengubah kode, tutup aplikasi dan jalankan `.\scripts\install.ps1` dari PowerShell.

Dokumentasi resmi tersedia di [Autentikasi Codex](https://learn.chatgpt.com/docs/auth), [Codex App Server](https://learn.chatgpt.com/docs/app-server), [perintah CLI](https://learn.chatgpt.com/docs/developer-commands?surface=cli), dan [pengelolaan ChatGPT Plus](https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus).
