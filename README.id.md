<h1 align="center"><img src="app/logo.svg" width="34" height="34" alt=""> Super Terminal</h1>

<p align="center">
  <strong>Semua agen coding-mu dalam satu jendela. Kendalikan dari laptop atau HP.</strong><br>
  Codex, Claude Code, dan Antigravity bekerja berdampingan di Windows, dengan banyak akun sekaligus.
</p>

<p align="center">
  <a href="https://github.com/DiedrickD/Super-Terminal/releases/latest">Unduh versi 3.8.1</a> ·
  <a href="#pakai-dari-hp-android">Tutorial HP</a> ·
  <a href="docs/panduan.md">Panduan lengkap</a> ·
  <a href="README.md">English</a>
</p>

<p align="center"><img src="docs/images/super-terminal.webp" alt="Super Terminal di Windows dengan kuota empat akun, daftar pekerjaan, dan bukti hasil kerja agen, di samping aplikasi Android yang menampilkan dua pekerjaan yang butuh jawaban"></p>

<p align="center"><sub>Akun dan pekerjaan di semua gambar memakai data contoh.</sub></p>

## Jawab agen dari HP

<table>
  <tr>
    <td width="36%"><img src="docs/images/hp-jawab.webp" alt="Agen bertanya letak tombol Bayar, pengguna mengetuk satu pilihan, agen bekerja, lalu jawaban akhirnya muncul"></td>
    <td>
      <strong>Laptop di rumah, kamu di luar.</strong> Agen butuh keputusan, HP-mu memberi tahu, dan kamu cukup mengetuk jawabannya.<br><br>
      <strong>Hasilnya langsung kelihatan.</strong> Prompt-mu di kanan, <em>Jawaban akhir</em> agen di kartunya sendiri.<br><br>
      <strong>Tugas baru dari mana saja.</strong> Pilih folder dan akun, tulis tugasnya, dan agen di PC mulai bekerja.<br><br>
      <strong>Tidak perlu satu Wi-Fi.</strong> Koneksinya lewat internet, dan isinya dienkripsi dari PC sampai HP.<br><br>
      <a href="#pakai-dari-hp-android">Hubungkan HP-mu</a>
    </td>
  </tr>
</table>

## Pindah agen lewat chat

Ketik satu pesan di percakapan yang sedang kamu kerjakan.

```text
lanjut di akun Codex
```

Super Terminal membuka Codex, lalu Codex meneruskan dari posisi terakhir. Tujuan, jawaban terakhir, dan perubahan Git yang belum di-commit ikut dibawa, jadi kamu tidak perlu menjelaskan ulang.

![Terminal Claude Code menampilkan usulan perbaikan filter pesanan dan menu Pindah akun dengan pilihan Codex, Antigravity, dan Kerja](docs/images/pindah-agen.png)

<sub>Ringkasan pekerjaan ikut terkirim ke penyedia model tujuan. <a href="docs/panduan.md#data-yang-ikut-dibawa">Lihat isinya</a>.</sub>

## Tahu siapa yang menunggumu

<table>
  <tr>
    <td>
      Lima terminal terbuka di tiga agen. Mana yang selesai, dan mana yang macet?<br><br>
      <strong>Pekerjaan</strong> mengumpulkan semuanya di satu daftar. Kalau agen terhalang login atau izin, penyebabnya langsung tertulis. Bereskan, lalu klik <strong>Sudah beres, lanjutkan</strong>.<br><br>
      <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>J</kbd> membawamu ke yang butuh jawaban.
    </td>
    <td width="48%"><img src="docs/images/terblokir.png" alt="Tugas menunggu login staging dengan tombol Sudah beres, lanjutkan"></td>
  </tr>
</table>

## Minta bukti, bukan janji

<table>
  <tr>
    <td width="48%"><img src="docs/images/bukti.png" alt="Bukti BKT-7F3A dengan dua pemeriksaan lulus, satu belum diperiksa, dan gambar sebelum dan sesudah"></td>
    <td>
      "Sudah selesai" belum tentu selesai. Nyalakan <strong>Bukti</strong> sebelum memulai, dan agen melampirkan gambar sebelum dan sesudah, apa yang lulus, dan apa yang belum diperiksa.<br><br>
      Laporannya bisa dijadikan PDF. Isinya ditulis oleh agen, jadi <a href="docs/panduan.md#bukti-per-percakapan">tinjau dulu</a> sebelum membagikannya.
    </td>
  </tr>
</table>

## Ringan dan cepat

Ditulis dengan Rust, dan berkas programnya hanya 4,9 MB. Tombol yang kamu tekan muncul di terminal dalam **0,5 ms**, diukur pada versi 3.4. [Lihat cara mengukurnya (PDF)](docs/Teknologi-Super-Terminal.pdf).

## Pasang di Windows

Kamu perlu Windows x64 dan setidaknya satu CLI agen: Codex, Claude Code, atau Antigravity. WebView2 Runtime yang dipakai sudah ada di Windows 11.

1. Unduh **Super-Terminal-3.8.1-windows-x64.zip** dari [rilis terbaru](https://github.com/DiedrickD/Super-Terminal/releases/latest), lalu ekstrak.
2. Buka **Super Terminal Rust.exe**. Programnya belum punya tanda tangan digital, jadi Windows bisa menampilkan peringatan. Pilih **More info**, lalu **Run anyway**, atau bangun sendiri dengan cara di bawah.
3. Klik **+** di samping **Akun** untuk masuk, pilih folder proyek, lalu klik akun untuk memulai.

> [!WARNING]
> **Gunakan hanya pada proyek tepercaya.** Agen berjalan dengan akses penuh tanpa meminta konfirmasi per perintah, jadi bisa mengubah atau menghapus file di PC-mu. [Baca tentang akses dan data](docs/panduan.md#akses-dan-data).

<details>
<summary>Bangun dari kode sumber</summary>

Siapkan Git, Rust stable, dan Node.js. Skripnya menjalankan tes sebelum memasang aplikasi.

```powershell
git clone https://github.com/DiedrickD/Super-Terminal.git
Set-Location Super-Terminal
npm.cmd ci
.\scripts\install-rust.ps1 -Run
```

Untuk membangun aplikasi Android juga, siapkan JDK 17 atau lebih baru, Android SDK Platform 35, dan Build-Tools 35.0.0. Jalankan `.\scripts\build-android.ps1` sebelum skrip pemasangan.

</details>

## Pakai dari HP Android

### 1. Siapkan PC

Cukup sekali. Pasang [Node.js](https://nodejs.org/) 20 atau lebih baru dan buat akun [ngrok](https://ngrok.com/docs/getting-started/) gratis. Ganti `TOKEN_KAMU` dengan token dari [dasbor ngrok](https://dashboard.ngrok.com/get-started/your-authtoken).

```powershell
winget install --id 9MVS1J51GMK6 --source msstore
ngrok config add-authtoken TOKEN_KAMU
```

### 2. Hubungkan HP

1. Di PC, tekan <kbd>F1</kbd>, buka **Akses dan notifikasi HP**, lalu klik **Hubungkan HP**. QR dan PIN muncul.
2. Pindai QR dengan kamera HP dan buka tautannya. Kalau ngrok menampilkan peringatan, periksa alamatnya, lalu pilih **Visit Site**.
3. Ketuk **Unduh aplikasi**, pasang, lalu kembali ke halaman itu dan ketuk **Buka di aplikasi**.
4. Masukkan PIN dari PC dan izinkan notifikasi.

Selesai. HP Android 8 atau lebih baru ini tersambung sendiri selama PC menyala, terhubung ke internet, dan Super Terminal terbuka. [Lihat semua yang bisa dilakukan dari HP](docs/panduan.md#pantau-dan-balas-dari-android).

### Apakah koneksinya aman?

Isi percakapan dienkripsi dari PC sampai HP dengan AES-256-GCM, jadi ngrok tidak bisa membacanya. PC tidak membuka port di router. Menghubungkan HP perlu QR dari layar PC dan PIN, yang batal setelah lima kali salah.

**Siapa pun yang bisa membuka aplikasinya bisa menyuruh agen di PC-mu.** Aktifkan **Kunci aplikasi** di pengaturan HP. Kalau HP hilang, klik **Putuskan** di PC dan aksesnya langsung berhenti. [Baca rincian dan batasannya](docs/panduan.md#keamanan).

## Lisensi

[MIT](LICENSE). Bebas dipakai, diubah, dan dibagikan, asalkan catatan hak cipta dan lisensinya ikut disertakan. Komponen pihak ketiga memakai lisensinya masing-masing.
