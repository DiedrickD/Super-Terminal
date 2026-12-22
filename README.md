# Super Terminal

## Super Terminal Rust 2.2.2

Untuk memakai paket Windows x64 dari [GitHub Releases](https://github.com/DiedrickD/Super-Terminal/releases), ekstrak seluruh isi ZIP lalu buka **Super Terminal Rust.exe**. Biarkan `WebView2Loader.dll` di folder yang sama. Aplikasi memerlukan WebView2 Runtime dan Codex CLI.

Untuk membangun dari kode sumber, siapkan juga Rust dan Node.js. Jalankan perintah berikut dari folder proyek untuk membangun, menguji, dan memasang aplikasi.

```powershell
npm.cmd ci
.\scripts\install-rust.ps1 -Run
```

**Ctrl+Shift+T** membuka Codex hemat dan **Ctrl+Shift+P** membuka PowerShell. Antarmuka memuat xterm.js hanya saat Anda membuka tab pertama. **Ctrl+Shift+B** menyembunyikan atau menampilkan panel akun. Tekan **F1** untuk melihat semua pintasan.

Buka **Super Terminal Rust** dari Desktop atau Start. Versi Windows ini memakai Rust untuk profil, proses Codex, dan terminal ConPTY. WebView2 menampilkan antarmuka dan xterm.js. Panel kiri menampilkan status pekerjaan tiap akun. Tanda centang menandai akun yang sedang ditampilkan. Jumlah terminal yang terbuka ada di bagian bawah jendela.

Memilih akun atau melihat kuota tidak lagi menjalankan Codex. Klik akun yang sudah masuk, lalu pilih salah satu tombol berikut.

- **Codex hemat** membuka tab tanpa menjalankan server MCP lokal opsional yang terdeteksi di konfigurasi Codex. Ini mode bawaan saat membuka tab Codex dengan **+**.
- **Codex lengkap** memuat alat sesuai konfigurasi Codex. Gunakan mode ini untuk pekerjaan yang memerlukan alat lokal seperti Playwright.
- **Riwayat** membuka pemilih percakapan tersimpan untuk akun dan folder kerja tersebut. Untuk melanjutkan dengan semua alat, klik panah di samping **+** lalu pilih **Riwayat · lengkap**.

Tab tetap berjalan saat Anda pindah akun. Untuk membebaskan RAM, tutup tab dengan **×** atau **Ctrl+Shift+W**. Proses di tab itu berhenti. Anda tetap login dan bisa langsung membuka tab baru. **Riwayat** memulihkan percakapan yang sudah tersimpan. Perintah yang terhenti perlu dijalankan kembali.

Jika pembaruan dipasang saat jendela masih terbuka, simpan pekerjaan dan buka ulang aplikasi saat semua terminal boleh berhenti. Pilihan mode berlaku per tab dan tidak mengubah berkas konfigurasi Codex.

Untuk membatalkan penambahan profil, pilih **Lihat login → Batalkan login**. Untuk profil tambahan lain, pilih **⋯ → Keluarkan akun**. Aplikasi akan meminta konfirmasi sebelum menutup terminal milik profil itu. Akun ChatGPT di layanan OpenAI dan riwayat lokal tetap ada.

Versi Rust mengimpor daftar profil satu kali ke `%LOCALAPPDATA%\SuperTerminal\profiles-v2.json`. Kedua versi memakai folder sesi Codex yang sama. Keluar dari satu profil dapat memengaruhi sesi profil itu di aplikasi lama. Jumlah terminal dihitung per jendela Rust. Terminal yang sudah berjalan di versi lama tetap dikelola oleh versi lama.

Lihat [hasil audit, pengujian, dan cara membangun versi Rust](AUDIT-RUST.md).

## Super Terminal 1.0.1 dengan Electron

Aplikasi Windows x64 untuk memakai Codex CLI dengan akun ChatGPT Plus. Buka **Super Terminal** dari Desktop atau Start. Profil **Utama** mengikuti sesi Codex bawaan di komputer ini.

## Tambah dan pindah akun

1. Klik **Tambah akun** dan beri nama yang mudah dibedakan.
2. Pilih **Masuk dengan ChatGPT**. Di browser, pilih akun tujuan dan selesaikan verifikasi OpenAI. Edge InPrivate membantu memilih akun berbeda. Jika browser masih memilih akun sebelumnya, gunakan opsi ganti akun di halaman resmi.
3. Setelah masuk, periksa email profil. Dua profil dengan email yang sama bisa menunjukkan kuota akun yang sama.
4. Klik nama akun atau tekan **Alt+1** sampai **Alt+9**. **Bandingkan kuota** atau **Ctrl+Shift+L** membuka tabel. Klik baris untuk berpindah.

Saat berpindah akun, tab dan proses profil lain tetap berjalan. Percakapan dan riwayat tetap di profil asal. Jika dua akun membuka folder kerja yang sama, keduanya bisa mengubah file yang sama.

## Membaca status pekerjaan

Saat Codex melaporkan bahwa respons sudah selesai, tab dan panel akun menampilkan **Selesai**. Anda bisa langsung mengirim pesan berikutnya di tab yang sama. Saat Codex mulai mengerjakannya, status kembali menjadi **Berjalan**. **Menunggu** berarti Codex memerlukan masukan Anda. **Gagal** menandai kesalahan.

Jika beberapa tab memakai satu akun, panel akun mengutamakan pekerjaan yang berjalan atau menunggu masukan. Lihat setiap tab untuk memeriksa hasilnya. Status mengikuti sinyal [OSC 7501](https://www.superlogical.com/rex/docs/build/program-status) dari CLI. PowerShell dan CLI yang tidak mengirim sinyal tetap berstatus **Terbuka** sampai proses berakhir. Keluar dengan kode 0 menampilkan **Selesai**. Menutup tab terakhir mengembalikan status akun ke **Berhenti**.

Menutup aplikasi menghentikan terminal dan menyimpan pilihan profil. Untuk membuka riwayat saat kembali, pilih panah di dekat tombol **+** lalu **Lanjutkan riwayat**. Tombol folder membuka terminal baru di direktori pilihan.

## Membaca kuota

Persentase menunjukkan sisa kuota Codex untuk rentang 5 jam dan mingguan yang dikembalikan server. Jadwal reset memakai WIB. Tanda — berarti rentang atau data belum tersedia. Status pembatasan dari server tetap berlaku. Aplikasi tidak memindahkan penggunaan antarprofil, membeli kredit, atau melakukan reset otomatis.

Di **Super Terminal Rust**, lihat waktu reset otomatis di bawah setiap bilah kuota. Saat waktu itu lewat atau reset manual kedaluwarsa, aplikasi meminta data baru untuk akun tersebut. Buka **Bandingkan kuota** dengan **Ctrl+Shift+L** untuk melihat semua akun sekaligus.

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

Gunakan Windows x64, Node.js 22.12 atau lebih baru, dan Codex CLI resmi yang dipasang lewat npm. Versi Codex yang diuji adalah 0.179.0. Paket yang sudah dipasang memuat runtime Electron sendiri.

```powershell
npm.cmd ci
npm.cmd exec -- install-electron
npm.cmd test
npm.cmd start
```

Jalankan `npm.cmd run test:desktop` untuk uji integrasi lokal yang memakai sesi Plus bawaan dan satu profil uji kosong. Lihat hasilnya di `build\desktop.log`. Uji ini tidak mengirim prompt ke model. `npm.cmd run build` membuat folder aplikasi di `build`. Untuk memasang ulang setelah mengubah kode, tutup aplikasi dan jalankan `.\scripts\install.ps1` dari PowerShell.

Dokumentasi resmi tersedia di [Autentikasi Codex](https://learn.chatgpt.com/docs/auth), [Codex App Server](https://learn.chatgpt.com/docs/app-server), [perintah CLI](https://learn.chatgpt.com/docs/developer-commands?surface=cli), dan [pengelolaan ChatGPT Plus](https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus).
