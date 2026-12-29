<h1 align="center"><img src="app/logo.svg" width="34" height="34" alt=""> Super Terminal</h1>

<p align="center">
  <strong>Semua agen coding-mu dalam satu jendela. Kendalikan dari laptop atau HP.</strong><br>
  Codex, Claude Code, dan Antigravity bekerja berdampingan di Windows, dengan banyak akun sekaligus.
</p>

<p align="center">
  <a href="#pasang-di-windows">Pasang versi 3.8.1</a> ·
  <a href="#pakai-dari-hp-android">Tutorial HP</a> ·
  <a href="docs/panduan.md">Panduan lengkap</a>
</p>

<p align="center"><img src="docs/images/super-terminal.webp" alt="Super Terminal di Windows dengan kuota empat akun, daftar pekerjaan, dan animasi lubang hitam, di samping aplikasi Android yang menampilkan dua pekerjaan yang butuh jawaban"></p>

<p align="center"><sub>Akun dan pekerjaan di semua gambar memakai data contoh.</sub></p>

## Yang bikin beda

- **[Kuota menipis? Ketik `lanjut di akun lain`.](#pindah-agen-lewat-chat)** Agen berikutnya menerima tujuan, jawaban terakhir, dan perubahan Git yang belum di-commit.
- **[Jawab agen dari HP.](#jawab-agen-dari-hp)** Beri izin, balas, atau mulai tugas baru dari mana saja. Isinya terenkripsi dari PC sampai HP.
- **[Tahu siapa yang menunggumu.](#tahu-siapa-yang-menunggumu)** Percakapan dari semua agen dan akun berkumpul di satu daftar.
- **[Minta bukti, bukan janji.](#minta-bukti-bukan-janji)** Agen melampirkan gambar sebelum dan sesudah, lalu Super Terminal menjadikannya PDF.
- **[Ada lubang hitamnya.](#lubang-hitam-yang-mengikuti-kerjamu)** Setiap terminal terbuka menjadi bintang yang mengorbitnya.
- **[Ringan dan cepat.](#ringan-dan-cepat)** Ditulis dengan Rust. Berkas programnya 4,9 MB.

## Pindah agen lewat chat

Sisa kuota 5 jam dan mingguan Codex serta Claude Code selalu terlihat di panel kiri. Misalnya Claude Code sudah menemukan penyebab bug, tapi kuotanya menipis. Kirim satu pesan pendek di percakapan yang sudah berjalan.

```text
lanjut di akun Codex
```

Super Terminal membuka terminal tujuan dan menyiapkan catatan untuk agen berikutnya. Isinya tujuan awal, prompt dan jawaban terakhir, langkah berikutnya, serta branch dan perubahan Git yang belum di-commit. Agen itu diminta mencocokkan catatan dengan isi folder sebelum bekerja.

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

## Jawab agen dari HP

<table>
  <tr>
    <td width="36%"><img src="docs/images/hp-jawab.webp" alt="Agen bertanya letak tombol Bayar, pengguna mengetuk satu pilihan, agen bekerja, lalu jawaban akhirnya muncul"></td>
    <td>
      <strong>Laptop di rumah, kamu di luar.</strong> Agen berhenti karena butuh keputusan. HP-mu memberi tahu, kamu ketuk satu jawaban, dan agen lanjut bekerja di PC.<br><br>
      <strong>Yang penting ada di atas.</strong> Pekerjaan terblokir dan pertanyaan agen selalu muncul lebih dulu.<br><br>
      <strong>Jelas siapa yang bicara.</strong> Prompt-mu ada di kanan. Hasilnya ada di kartu <em>Jawaban akhir</em>.<br><br>
      <strong>Bisa mulai dari nol.</strong> Ketuk <strong>+</strong>, pilih folder dan akun, lalu tulis tugasnya.<br><br>
      <strong>Tidak perlu satu Wi-Fi.</strong> Koneksinya lewat internet dan isinya dienkripsi dengan AES-256-GCM.<br><br>
      <a href="#pakai-dari-hp-android">Hubungkan HP-mu</a>
    </td>
  </tr>
</table>

## Tahu siapa yang menunggumu

<table>
  <tr>
    <td>
      Lima terminal terbuka di tiga agen. Mana yang selesai, dan mana yang macet?<br><br>
      <strong>Pekerjaan</strong> mengurutkan semuanya per hari, lengkap dengan proyek, status, dan langkah berikutnya. Kalau agen terhalang login atau izin, penyebabnya langsung tertulis. Bereskan, lalu klik <strong>Sudah beres, lanjutkan</strong>.<br><br>
      <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>J</kbd> membawamu ke yang butuh jawaban.<br>
      <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>K</kbd> melompat ke terminal, akun, atau pekerjaan.<br>
      <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F</kbd> mencari potongan prompt lama.
    </td>
    <td width="48%"><img src="docs/images/terblokir.png" alt="Tugas menunggu login staging dengan tombol Sudah beres, lanjutkan"></td>
  </tr>
</table>

## Minta bukti, bukan janji

<table>
  <tr>
    <td width="48%"><img src="docs/images/bukti.png" alt="Bukti BKT-7F3A dengan dua pemeriksaan lulus, satu belum diperiksa, dan gambar sebelum dan sesudah"></td>
    <td>
      "Sudah selesai" belum tentu selesai. Klik <strong>Bukti</strong>, pilih <strong>Bukti dan PDF</strong>, lalu klik <strong>+</strong> pada akun yang akan bekerja.<br><br>
      Agen menulis apa yang diperiksa, apa yang belum, dan melampirkan gambarnya. Setiap laporan punya ID yang bisa dicari, seperti <code>BKT-7F3A</code>.<br><br>
      Super Terminal memeriksa format laporan, bukan kebenarannya. <a href="docs/panduan.md#bukti-per-percakapan">Tinjau buktinya</a> sebelum membagikannya.
    </td>
  </tr>
</table>

## Bagi tugas ke beberapa agen

Buka beberapa terminal di folder yang sama, lalu beri tiap agen peran yang berbeda.

| Agen | Contoh prompt |
| --- | --- |
| **Claude Code** | Cari penyebab filter Terkirim menampilkan pesanan Dikemas. Tunjukkan letak masalahnya tanpa mengubah file. |
| **Codex** | Perbaiki filter di `src/pesanan.tsx`. Tambahkan tes dengan dua pesanan Terkirim dan dua pesanan Dikemas. |
| **Antigravity** | Setelah perbaikan siap, uji lewat browser. Bandingkan isi tabel sebelum dan sesudah. Cek juga daftar kosong. |

Kamu yang menentukan pembagiannya. Kalau dua agen perlu mengedit file yang sama, jalankan bergiliran atau gunakan Git worktree terpisah.

## Lubang hitam yang mengikuti kerjamu

<p align="center"><img src="docs/images/lubang-hitam.webp" width="720" alt="Lubang hitam dari karakter ASCII runtuh, meledak menjadi supernova, lalu terbentuk lagi"></p>

Ini bukan video. Kartu grafismu menghitung jalur cahaya yang dibelokkan lubang hitam, lalu menggambarnya sebagai karakter.

Setiap bintang yang mengorbit adalah satu terminal. Bintangnya melesat saat agen bekerja dan berubah kuning saat agen menunggumu. Klik lubang hitamnya untuk memicu supernova.

Animasinya memakai sekitar 10% dari satu inti CPU dan berhenti saat jendela diperkecil. Kamu bisa mematikannya di **Pengaturan**.

## Ringan dan cepat

| Yang diukur | Sebelum | Sesudah |
| --- | --- | --- |
| Tombol ditekan sampai muncul di terminal | 15,8 ms | **0,5 ms** |
| Membuka riwayat 7 hari | 942 ms | **100 ms** |
| Membaca ulang 229 percakapan | 133 ms | **28 ms** |

<sub>Diukur pada versi 3.4 di satu komputer, 26 dan 27 Desember 2026. <a href="docs/Teknologi-Super-Terminal.pdf">Cara mengukur dan teknologinya (PDF)</a>.</sub>

Agen berjalan dengan prioritas CPU lebih rendah, jadi aplikasi lain tetap lancar saat tes atau kompilasi sibuk.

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

## Pakai dari HP Android

<table>
  <tr>
    <td width="33%"><img src="docs/images/hp-sekarang.png" alt="Layar Sekarang dengan pekerjaan terblokir dan pertanyaan agen beserta tombol pilihannya"></td>
    <td width="33%"><img src="docs/images/hp-percakapan.png" alt="Percakapan dengan prompt di gelembung kanan dan jawaban akhir Codex di kartu bertanda centang"></td>
    <td width="33%"><img src="docs/images/hp-terminal.png" alt="Layar terminal Codex di HP dengan prompt di panel abu-abu"></td>
  </tr>
  <tr>
    <td valign="top"><strong>Sekarang.</strong> Jawab izin agen langsung dari kartunya.</td>
    <td valign="top"><strong>Percakapan.</strong> Prompt-mu di kanan, <em>Jawaban akhir</em> di kartu bertanda centang.</td>
    <td valign="top"><strong>Terminal.</strong> Layar agen di PC, lengkap dengan tombol panah, Enter, dan Esc.</td>
  </tr>
</table>

### 1. Siapkan PC

Cukup sekali. Kamu perlu Node.js 20 atau lebih baru dan akun [ngrok](https://ngrok.com/docs/getting-started/) gratis. Pasang ngrok dari Microsoft Store atau dengan perintah di bawah, lalu ganti `TOKEN_KAMU` dengan token dari [dasbor ngrok](https://dashboard.ngrok.com/get-started/your-authtoken).

```powershell
winget install --id 9MVS1J51GMK6 --source msstore
ngrok config add-authtoken TOKEN_KAMU
```

Aplikasi Android dikompilasi dari kode di repo ini. Siapkan JDK 17 atau lebih baru, Android SDK Platform 35, dan Build-Tools 35.0.0, misalnya lewat Android Studio. Jalankan dari folder `Super-Terminal`, lalu [pasang aplikasi Windows](#pasang-di-windows) seperti biasa.

```powershell
.\scripts\build-android.ps1
```

### 2. Hubungkan HP

1. Di PC, tekan <kbd>F1</kbd>, buka **Akses dan notifikasi HP**, lalu klik **Hubungkan HP**. QR dan PIN enam angka muncul.
2. Pindai QR dengan kamera HP dan buka tautannya. Kalau ngrok menampilkan peringatan, periksa alamatnya, lalu pilih **Visit Site**.
3. Ketuk **Unduh aplikasi**, pasang, lalu kembali ke halaman itu dan ketuk **Buka di aplikasi**.
4. Masukkan PIN dari PC. Izinkan notifikasi saat diminta.

HP perlu Android 8 atau lebih baru. HP dihubungkan sekali saja dan tidak harus memakai Wi-Fi yang sama. QR berlaku 5 menit untuk satu HP.

### 3. Pakai sehari-hari

| Kamu ingin | Caranya |
| --- | --- |
| Menjawab agen | Ketuk pilihan di kartu **Butuh kamu**, atau langsung dari notifikasinya. |
| Membaca hasil | Buka pekerjaannya. Jawaban panjang terbuka dari awal, dan prompt panjang dilipat. |
| Melanjutkan obrolan | Tulis di kolom bawah, lalu kirim. |
| Memulai tugas baru | Ketuk **+**, tulis tugasnya, pilih folder dan akun, lalu ketuk **Mulai**. |
| Melihat layar agen | Ketuk ikon terminal di kanan atas percakapan. |
| Merapikan daftar | Geser ke kanan untuk **Selesai**, ke kiri untuk **Lanjut nanti**. |
| Melihat kemajuan | Buka tab **Proyek**. |

> [!TIP]
> PC harus menyala, tersambung internet, dan menjalankan Super Terminal. Jendelanya boleh diperkecil. Aktifkan **Jaga PC tetap menyala** dan **Buka saat Windows menyala** di menu HP supaya bisa diakses kapan saja.

### Apakah koneksinya aman?

Isi percakapan dienkripsi dari PC sampai HP dengan AES-256-GCM. ngrok hanya meneruskan data yang tidak bisa dibacanya, dan PC tidak membuka port di router. Kunci dibuat saat HP dihubungkan. Untuk itu perlu QR dari layar PC dan PIN, yang batal setelah lima kali salah.

Risiko terbesarnya ada di HP itu sendiri. **Siapa pun yang bisa membuka aplikasinya bisa menyuruh agen di PC-mu.** Aktifkan **Kunci aplikasi** di pengaturan HP. Kalau HP hilang, klik **Putuskan** di PC dan aksesnya langsung berhenti. [Baca rincian dan batasannya](docs/panduan.md#keamanan).

---

[Dokumentasi dan pintasan](docs/panduan.md) · [Teknologi dan pengukuran versi 3.4 (PDF)](docs/Teknologi-Super-Terminal.pdf) · [Panduan Electron 1.1.0](docs/electron.md) · [Audit versi 2.x](AUDIT-RUST.md)
