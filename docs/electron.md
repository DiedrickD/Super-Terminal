# Super Terminal 1.1.0 dengan Electron

[← Kembali ke Super Terminal Rust](../README.id.md)

Panduan ini berlaku untuk aplikasi Electron di folder [app](../app). Pintasannya bernama **Super Terminal**. Untuk versi Rust, buka **Super Terminal Rust** dan ikuti [panduan versi 3.6.4](panduan.md).

Profil **Utama** mengikuti sesi Codex bawaan di komputer ini. Jika akun Plus aktif, versi Electron membuka Codex otomatis saat pertama kali memilih profil. Gunakan menu panah atau pintasan untuk membuka terminal lain.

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

Jalankan dari folder utama repositori.

```powershell
npm.cmd ci
npm.cmd exec -- install-electron
npm.cmd test
npm.cmd start
```

Jalankan `npm.cmd run test:agents` untuk menguji Antigravity dan Claude Code dengan Codex dinonaktifkan. `npm.cmd run test:desktop` memakai sesi Plus bawaan dan satu profil uji kosong. Lihat hasil uji kedua di `build\desktop.log`. Keduanya tidak mengirim prompt ke model. `npm.cmd run build` membuat folder aplikasi di `build`. Untuk memasang ulang setelah mengubah kode, tutup aplikasi dan jalankan `.\scripts\install.ps1` dari PowerShell.

Dokumentasi resmi tersedia di [Autentikasi Codex](https://learn.chatgpt.com/docs/auth), [Codex App Server](https://learn.chatgpt.com/docs/app-server), [perintah CLI](https://learn.chatgpt.com/docs/developer-commands?surface=cli), dan [pengelolaan ChatGPT Plus](https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus).
