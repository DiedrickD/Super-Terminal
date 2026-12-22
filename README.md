# Super Terminal

Super Terminal menjalankan Codex, Antigravity CLI, Claude Code, dan PowerShell dalam tab di Windows x64. Pasang CLI yang ingin Anda gunakan. Antigravity dan Claude Code bisa dibuka tanpa memasang Codex atau masuk ke ChatGPT.

## Mulai memakai Antigravity dan Claude Code

1. Pilih folder kerja. Klik **Antigravity** atau **Claude Code** di layar awal, atau buka panah di samping **+** jika sudah ada tab.
2. Untuk login pertama, buka menu panah, pilih **Masuk ke Antigravity** atau **Masuk ke Claude Code**, lalu ikuti petunjuk CLI. Setelah verifikasi selesai, klik **+** untuk memulai sesi. Jika CLI sudah masuk atau memakai konfigurasi API, langsung buka tab biasa.
3. Untuk melanjutkan percakapan terakhir, pilih **Lanjutkan Antigravity** atau **Lanjutkan Claude Code** pada folder kerja yang sesuai. Kedua pilihan menjalankan `--continue`. Ketik `/resume` di dalam tab untuk memilih riwayat lain.

| Terminal | Pintasan | Perintah login | Lokasi bawaan |
|---|---|---|---|
| [Antigravity CLI](https://antigravity.google/docs/cli/reference/) | Ctrl+Shift+A | `agy login` | `%LOCALAPPDATA%\agy\bin\agy.exe` |
| [Claude Code](https://code.claude.com/docs/en/cli-reference) | Ctrl+Shift+K | `claude auth login` | `%USERPROFILE%\.local\bin\claude.exe` |
| PowerShell | Ctrl+Shift+P | — | Bawaan Windows |

Jika aplikasi tidak menemukan CLI, ikuti panduan instalasi [Antigravity](https://antigravity.google/docs/cli/getting-started/) atau [Claude Code](https://code.claude.com/docs/en/setup). Super Terminal juga mencari berkas `.exe` tersebut di folder absolut pada `PATH`. Buka ulang aplikasi setelah pemasangan.

**Akun dan kuota.** Profil di panel kiri mengelompokkan tab dan mengatur akun Codex. Berpindah profil tidak mengganti akun Google atau Claude. Kedua CLI memakai login, izin dan riwayat masing-masing pada pengguna Windows yang sama. Super Terminal tidak meneruskan pengaturan akses penuh atau `CODEX_HOME` ke keduanya. Untuk melihat pemakaian, ketik `/usage` di tab [Antigravity](https://antigravity.google/docs/cli/reference/) atau [Claude Code](https://code.claude.com/docs/en/commands). Angka di panel kiri hanya berlaku untuk Codex.

**Tab baru.** Klik **+** atau tekan **Ctrl+Shift+T** untuk membuka sesi baru dengan jenis terminal aktif. Saat memilih folder baru dari tab Antigravity atau Claude Code, sesi lama tetap berjalan dan aplikasi membuka tab baru di folder pilihan. Tekan **Ctrl+Tab** untuk berpindah dan **Ctrl+Shift+W** untuk menutup tab.

## Super Terminal Rust 2.2.0

Buka **Super Terminal Rust** dari Desktop atau Start. Versi Windows ini memakai Rust untuk profil, proses Codex, dan terminal ConPTY. WebView2 menampilkan antarmuka dan xterm.js. Panel kiri menampilkan jumlah terminal yang masih berjalan per akun. Tanda centang menandai akun yang sedang ditampilkan.

Memilih akun atau melihat kuota tidak lagi menjalankan Codex. Klik akun yang sudah masuk, lalu pilih salah satu tombol berikut.

- **Codex hemat** membuka tab tanpa menjalankan server MCP lokal opsional yang terdeteksi di konfigurasi Codex. Ini mode bawaan saat membuka tab Codex dengan **+**.
- **Codex lengkap** memuat alat sesuai konfigurasi Codex. Gunakan mode ini untuk pekerjaan yang memerlukan alat lokal seperti Playwright.
- **Riwayat** membuka pemilih percakapan tersimpan untuk akun dan folder kerja tersebut. Untuk melanjutkan dengan semua alat, klik panah di samping **+** lalu pilih **Riwayat · lengkap**.

Tab tetap berjalan saat Anda pindah akun. Untuk membebaskan RAM, tutup tab dengan **×** atau **Ctrl+Shift+W**. Proses di tab itu berhenti. Anda tetap login dan bisa langsung membuka tab baru. **Riwayat** memulihkan percakapan yang sudah tersimpan. Perintah yang terhenti perlu dijalankan kembali.

Jika pembaruan dipasang saat jendela masih terbuka, simpan pekerjaan dan buka ulang aplikasi saat semua terminal boleh berhenti. Pilihan mode berlaku per tab dan tidak mengubah berkas konfigurasi Codex.

Untuk membatalkan penambahan profil, pilih **Lihat login → Batalkan login**. Untuk profil tambahan lain, pilih **⋯ → Keluarkan akun**. Aplikasi akan meminta konfirmasi sebelum menutup terminal milik profil itu. Akun ChatGPT di layanan OpenAI dan riwayat lokal tetap ada.

Versi Rust mengimpor daftar profil satu kali ke `%LOCALAPPDATA%\SuperTerminal\profiles-v2.json`. Kedua versi memakai folder sesi Codex yang sama. Keluar dari satu profil dapat memengaruhi sesi profil itu di aplikasi lama. Jumlah terminal dihitung per jendela Rust. Terminal yang sudah berjalan di versi lama tetap dikelola oleh versi lama.

Lihat [hasil audit, pengujian, dan cara membangun versi Rust](AUDIT-RUST.md).

## Super Terminal 1.1.0 dengan Electron

Buka **Super Terminal** dari Desktop atau Start. Profil **Utama** mengikuti sesi Codex bawaan di komputer ini. Jika akun Plus aktif, versi Electron membuka Codex otomatis saat pertama kali memilih profil. Gunakan menu panah atau pintasan untuk membuka terminal lain.

## Tambah dan pindah akun Codex

1. Klik **Tambah akun** dan beri nama yang mudah dibedakan.
2. Pilih **Masuk dengan ChatGPT**. Di browser, pilih akun tujuan dan selesaikan verifikasi OpenAI. Edge InPrivate membantu memilih akun berbeda. Jika browser masih memilih akun sebelumnya, gunakan opsi ganti akun di halaman resmi.
3. Setelah masuk, periksa email profil. Dua profil dengan email yang sama bisa menunjukkan kuota akun yang sama.
4. Klik nama akun atau tekan **Alt+1** sampai **Alt+9**. **Bandingkan kuota** atau **Ctrl+Shift+L** membuka tabel. Klik baris untuk berpindah.

Saat berpindah akun, tab dan proses profil lain tetap berjalan. Status **Aktif** menandai profil yang sedang ditampilkan. **Berjalan** menandai profil lain yang masih punya terminal terbuka. Percakapan dan riwayat tetap di profil asal. Jika dua akun membuka folder kerja yang sama, keduanya bisa mengubah file yang sama.

Menutup aplikasi menghentikan terminal dan menyimpan pilihan profil. Untuk membuka riwayat Codex saat kembali, pilih panah di dekat tombol **+** lalu **Riwayat Codex**.

## Membaca kuota

Persentase menunjukkan sisa kuota Codex untuk rentang 5 jam dan mingguan yang dikembalikan server. Jadwal reset memakai WIB. Tanda — berarti rentang atau data belum tersedia. Status pembatasan dari server tetap berlaku. Aplikasi tidak memindahkan penggunaan antarprofil, membeli kredit, atau melakukan reset otomatis.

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

Gunakan Windows x64 dan Node.js 22.12 atau lebih baru. Versi CLI yang diuji mencakup Codex 0.179.0, Antigravity 1.6.1 dan Claude Code 2.1.330. Untuk profil ChatGPT gunakan Codex CLI resmi dari npm.

Untuk versi Rust, siapkan Rust x64 dan WebView2 Runtime. Jalankan dari folder proyek.

```powershell
npm.cmd ci
.\scripts\install-rust.ps1
```

Skrip menjalankan tes sebelum memperbarui aplikasi. Untuk menguji kedua CLI asli di profil sementara, gunakan `$env:ST_TEST_AGENTS='1'` lalu jalankan `.\native\target\release\super-terminal.exe --smoke-test` setelah instalasi. Uji ini membuka dua CLI tanpa mengirim prompt. Hapus pengaturan uji dengan `Remove-Item Env:ST_TEST_AGENTS` sesudahnya.

Untuk versi Electron, jalankan perintah berikut.

```powershell
npm.cmd ci
npm.cmd exec -- install-electron
npm.cmd test
npm.cmd start
```

Jalankan `npm.cmd run test:agents` untuk menguji Antigravity dan Claude Code dengan Codex dinonaktifkan. `npm.cmd run test:desktop` memakai sesi Plus bawaan dan satu profil uji kosong. Lihat hasil uji kedua di `build\desktop.log`. Keduanya tidak mengirim prompt ke model. `npm.cmd run build` membuat folder aplikasi di `build`. Untuk memasang ulang setelah mengubah kode, tutup aplikasi dan jalankan `.\scripts\install.ps1` dari PowerShell.

Dokumentasi resmi tersedia di [Autentikasi Codex](https://learn.chatgpt.com/docs/auth), [Codex App Server](https://learn.chatgpt.com/docs/app-server), [perintah CLI](https://learn.chatgpt.com/docs/developer-commands?surface=cli), dan [pengelolaan ChatGPT Plus](https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus).
