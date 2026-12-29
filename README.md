<h1 align="center"><img src="app/logo.svg" width="34" height="34" alt=""> Super Terminal</h1>

<p align="center">
  <strong>Codex, Claude Code, dan Antigravity CLI dalam satu jendela Windows.</strong><br>
  Pindah agen lewat chat, bagi tugas di beberapa terminal, lalu periksa hasilnya lewat screenshot dan PDF.
</p>

<p align="center">
  <a href="#pasang-di-windows">Pasang versi 3.6.4</a> ·
  <a href="#pindah-agen-lewat-chat">Pindah agen</a> ·
  <a href="#kolaborasi-antaragen">Kolaborasi</a> ·
  <a href="#bukti-dan-pdf">Bukti</a> ·
  <a href="docs/panduan.md">Panduan lengkap</a>
</p>

![Panel Pekerjaan dengan kuota empat akun, tiga terminal terbuka, dan daftar tugas per hari](docs/images/pekerjaan.png)

*Tampilan Super Terminal Rust 3.6.4. Semua akun, percakapan, dan hasil uji dalam gambar memakai data contoh.*

## Pindah agen lewat chat

Claude Code sudah menemukan penyebab bug, tapi kuotanya menipis. Kamu ingin Codex meneruskan perbaikannya. Kirim satu pesan pendek di percakapan yang sudah berjalan.

```text
lanjut di akun Codex
```

Super Terminal membuka terminal tujuan dan menyiapkan catatan untuk agen berikutnya. Agen baru mendapat tujuan awal, prompt dan jawaban terakhir, langkah berikutnya, serta branch dan perubahan Git yang belum di-commit. Ia diminta mencocokkan catatan itu dengan isi folder sebelum bekerja.

![Terminal Claude Code menampilkan usulan perbaikan filter pesanan dan menu Pindah akun dengan pilihan Codex, Antigravity, dan Kerja](docs/images/pindah-agen.png)

| Pesan yang kamu kirim | Yang terjadi |
| --- | --- |
| `lanjut di akun lain` | Super Terminal otomatis memilih akun lain yang siap, dengan mempertimbangkan sisa kuota 5 jam dan mingguan. |
| `lanjut di akun Kerja` | Pekerjaan beralih ke profil bernama **Kerja**. Ganti namanya sesuai profilmu. |
| `lanjut di akun Antigravity` | Antigravity menerima catatan pekerjaan di percakapan baru. |
| `lanjut nanti` | Pekerjaan masuk daftar pengingat. Kamu bisa kembali setelah urusan lain selesai. |

Kamu juga bisa klik **Pindah akun** di atas terminal. Perpindahan dimulai atas permintaanmu. Kuota habis saja tidak memicu perpindahan.

> [!NOTE]
> Saat kamu melanjutkan dengan akun asal, Super Terminal membuka kembali percakapan asli jika foldernya masih ada. Saat berganti akun atau agen, percakapan baru membawa ringkasan. Isinya bisa terkirim ke penyedia model tujuan. [Lihat data yang ikut dibawa](docs/panduan.md#berpindah-akun-dan-agen).

## Kolaborasi antaragen

Misalnya, saat kamu memilih filter **Terkirim**, pesanan yang masih **Dikemas** ikut muncul. Buka tiga terminal di folder proyek yang sama lewat tombol **+** pada tiap akun. Kamu bisa membagi tugas seperti ini.

| Agen | Contoh prompt |
| --- | --- |
| **Claude Code** | Cari penyebab filter Terkirim menampilkan pesanan Dikemas. Tunjukkan letak masalahnya tanpa mengubah file. |
| **Codex** | Perbaiki filter di `src/pesanan.tsx`. Tambahkan tes dengan dua pesanan Terkirim dan dua pesanan Dikemas. |
| **Antigravity** | Setelah perbaikan siap, uji lewat browser. Bandingkan isi tabel sebelum dan sesudah. Cek juga daftar kosong. |

Saat Codex mengubah kode, Antigravity bisa menyiapkan data uji. Kamu menentukan pembagian tugasnya. Kalau dua agen perlu mengedit file yang sama, jalankan bergiliran atau gunakan Git worktree terpisah.

## Bukti dan PDF

Untuk menyimpan hasil pengujian Antigravity, klik **Bukti** di samping folder, pilih **Bukti dan PDF**, lalu klik **+** di baris Antigravity. Pilihan ini berlaku untuk **satu chat baru**. Setelah agen selesai, buka detailnya di **Pekerjaan**.

<table>
  <tr>
    <th width="50%">Hasil uji filter pesanan</th>
    <th width="50%">Pengujian ongkir yang terblokir</th>
  </tr>
  <tr>
    <td><img src="docs/images/bukti.png" alt="Bukti BKT-7F3A dengan dua pemeriksaan lulus, satu belum diperiksa, dan gambar sebelum dan sesudah"></td>
    <td><img src="docs/images/terblokir.png" alt="Tugas menunggu login staging dengan tombol Sudah beres, lanjutkan"></td>
  </tr>
  <tr>
    <td valign="top">Dua baris yang salah sudah hilang. Daftar kosong masih perlu diuji. Klik gambar untuk memperbesar atau <strong>Buka PDF</strong> untuk membaca laporan.</td>
    <td valign="top">Sesi staging habis. Setelah login kembali, klik <strong>Sudah beres, lanjutkan</strong> agar agen memeriksa akses dan meneruskan pengujian.</td>
  </tr>
</table>

Setiap laporan punya ID yang bisa dicari, seperti `BKT-7F3A`. Agen menulis hasil dan pengukurannya. Super Terminal memeriksa format laporan. [Tinjau buktinya](docs/panduan.md#bukti-per-percakapan) sebelum membagikannya.

## Pasang di Windows

Siapkan **Windows x64**, Git, Rust stable, Node.js beserta npm, WebView2 Runtime, dan setidaknya satu CLI yang ingin kamu pakai. Jalankan dari PowerShell.

```powershell
git clone https://github.com/DiedrickD/Super-Terminal.git
Set-Location Super-Terminal
npm.cmd ci
.\scripts\install-rust.ps1 -Run
```

Skrip mengompilasi aplikasi dan menjalankan tes sebelum memasang **Super Terminal Rust**. Buka **Akun → +** untuk masuk, pilih folder proyek, lalu klik akun untuk memulai.

> [!WARNING]
> **Gunakan hanya pada proyek tepercaya.** Super Terminal menjalankan agen dengan akses penuh tanpa meminta konfirmasi per perintah. Agen dapat menjalankan program, mengubah atau menghapus file, dan memakai internet dengan hak pengguna Windows kamu. [Baca tentang akses dan data](docs/panduan.md#akses-dan-data).

## Saat banyak terminal terbuka

- **Cari yang menunggu kamu.** Tekan <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>J</kbd> untuk langsung ke pekerjaan berikutnya yang perlu jawaban.
- **Temukan percakapan lama.** Tekan <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>K</kbd> untuk melompat ke terminal, akun, atau pekerjaan. Gunakan <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F</kbd> untuk mencari potongan prompt.
- **Cek kuota sebelum mulai.** Panel **Akun** menampilkan sisa kuota serta waktu reset Codex dan Claude Code jika tersedia. Tanda **↻** di akun Codex menunjukkan reset manual yang tersimpan.
- **Kirim screenshot.** Salin gambar, lalu tekan <kbd>Ctrl</kbd> + <kbd>V</kbd> di terminal. Gunakan <kbd>Shift</kbd> + <kbd>Enter</kbd> untuk menambah baris di chat.
- **Pantau beban laptop.** Klik angka RAM untuk mengukur ulang. Agen berjalan dengan prioritas CPU `BelowNormal` agar aplikasi lain tetap mendapat giliran saat tes atau kompilasi sedang sibuk.

Ada yang bergerak di sebelah kanan daftar pekerjaan? Setiap bintang yang mengorbit mewakili terminal terbuka. Coba klik lubang hitamnya saat animasi aktif.

---

[Dokumentasi dan pintasan](docs/panduan.md) · [Teknologi dan pengukuran versi 3.4 (PDF)](docs/Teknologi-Super-Terminal.pdf) · [Panduan Electron 1.1.0](docs/electron.md) · [Audit versi 2.x](AUDIT-RUST.md)
