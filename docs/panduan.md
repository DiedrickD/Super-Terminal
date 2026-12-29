# Panduan Super Terminal Rust 3.8.1

[← Kembali ke README](../README.id.md) · [Akun](#akun-dan-kuota) · [Pindah agen](#berpindah-akun-dan-agen) · [Pekerjaan](#pekerjaan-dan-riwayat) · [Bukti](#bukti-per-percakapan) · [Pintasan](#pintasan) · [Data](#akses-dan-data)

## Mulai bekerja

1. Ikuti [cara memasang](../README.id.md#pasang-di-windows). Jika memakai ChatGPT, siapkan Codex CLI resmi. Untuk Claude Code dan Antigravity, pastikan perintah `claude.exe` dan `agy.exe` tersedia sesuai layanan yang dipakai.
2. Klik **+** di samping **Akun** untuk menambah akun atau masuk lagi ke profil lama. Beri tiap profil nama yang mudah disebut saat berpindah lewat chat.
3. Klik folder di atas daftar akun. Pilih proyek yang sudah dikenal atau **Pilih folder lain…**. Folder ini berlaku untuk terminal baru.
4. Klik akun untuk membuka terminal terakhirnya. Jika belum ada, Super Terminal membuka terminal baru. Untuk memilih model lebih dulu, gunakan menu **⋯** di baris akun.

> [!WARNING]
> Agen berjalan dengan akses penuh. Gunakan hanya folder tepercaya dan periksa perubahan Git sebelum menyimpan hasil kerja. Menutup aplikasi menghentikan proses terminal yang masih berjalan.

## Akun dan kuota

| Layanan | Cara masuk | Akun ganda |
|---|---|---|
| Codex | ChatGPT di browser, kode perangkat, kunci API, access token | Ya, lewat `CODEX_HOME` |
| Claude Code | Langganan Claude, Anthropic Console, SSO | Ya, lewat `CLAUDE_CONFIG_DIR` |
| Antigravity | Google di browser, tautan dan kode | Tidak. CLI menyimpan satu login per pengguna Windows |

Sebagian login Anthropic Console disimpan untuk seluruh pengguna Windows sehingga bisa berlaku di akun Claude lain.

### Membaca sisa kuota

Untuk Codex dan Claude Code, angka **5 jam** dan **Minggu** menunjukkan persentase yang masih tersedia jika penyedia mengirim datanya. Jam dan tanggal di sebelah angka menunjukkan waktu reset dalam WIB. Arahkan kursor ke akun untuk melihat detail, termasuk waktu pemeriksaan terakhir. Klik ikon perbarui di samping **Akun** untuk mengecek lagi.

Super Terminal memperbarui kuota tiap tiga menit. Pemeriksaan Claude Code tidak mengirim prompt, termasuk saat `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` aktif. Label **s.d.** pada akun Codex menunjukkan akhir periode langganan jika datanya tersedia.

### Memakai reset manual Codex

Angka **↻** di sebelah nama akun menunjukkan jumlah reset tersimpan. Warna hijau berarti aplikasi memperkirakan reset bisa dipakai. Untuk mengonfirmasi, klik kanan akun, pilih **Pakai reset**, ketik `/usage` di terminal, lalu pilih **Redeem reset** jika tersedia. Membuka panel akun tidak memakai jatah reset.

**⋯ → Keluar** mengakhiri login dan menyembunyikan akun dari panel. Riwayat tetap ada. Lewat **+** di samping **Akun**, kamu bisa masuk lagi atau menghapus profil tambahan yang sudah keluar.

## Berpindah akun dan agen

| Tujuan | Cara melakukannya |
| --- | --- |
| Melihat terminal lain | Klik nama akun atau tekan **Alt+1** sampai **Alt+9**. Terminal lain tetap berjalan. |
| Membagi tugas | Pilih folder, lalu klik **+** di baris setiap akun. Beri tiap agen tugas dan batas file yang jelas. |
| Melanjutkan pekerjaan lama | Pilih satu pekerjaan, tentukan akun dan model, lalu klik **Lanjutkan**. |
| Mengalihkan chat yang sedang terbuka | Tunggu giliran agen selesai atau tekan **Esc** untuk menghentikannya. Klik **Pindah akun** dan pilih tujuan. |

### Perintah dari chat

Kirim sebagai satu pesan singkat setelah percakapan tersimpan. Hindari menambahkan instruksi lain dalam pesan yang sama.

- `lanjut di akun Kerja` memilih profil bernama **Kerja**.
- `lanjut di akun Claude Code` memilih akun Claude Code. Nama profil yang cocok persis diutamakan daripada nama layanan.
- `lanjut di akun lain` membandingkan akun yang sudah masuk selain akun aktif. Untuk akun dengan dua angka kuota, skor mengikuti angka yang lebih kecil antara sisa 5 jam dan sisa mingguan. Akun yang sedang dibatasi berada di urutan terakhir.

Claude Code dapat mengenali permintaan pindah lewat hook sebelum prompt diteruskan ke model. Untuk Codex dan Antigravity, Super Terminal membacanya dari transkrip lokal. Jika agen lama masih menjawab ketika permintaan beralih dikenali, aplikasi dapat mengirim **Esc** ke agen itu.

### Data yang ikut dibawa

Akun asal dapat melanjutkan percakapan asli selama folder awal masih ada. Saat akun berubah atau folder awal sudah hilang, Super Terminal membuat percakapan baru dan menyiapkan catatan Markdown. Agen tujuan diminta memeriksa keadaan folder serta `git status` sebelum meneruskan tugas.

Catatan bisa berisi tujuan, prompt terbaru, kutipan jawaban, langkah berikutnya, folder, branch, commit terakhir, perubahan Git, dan lokasi transkrip lengkap. Aplikasi juga mencantumkan agen lain yang terbuka di folder itu. Agen tetap bisa menulis ke file yang sama. Gunakan worktree terpisah bila perubahan berpotensi bertabrakan.

Isi catatan dapat terkirim ke penyedia model tujuan. Super Terminal berusaha menyamarkan rahasia yang dikenali. Jangan memasukkan kredensial atau data yang tidak boleh dibagikan ke prompt. Aplikasi menyimpan sepuluh catatan terbaru per folder proyek, masing-masing sekitar 9.700 karakter atau kurang.

## Pekerjaan dan riwayat

**Pekerjaan** menampilkan percakapan 45 hari terakhir, hingga 100 per akun, termasuk yang dibuka di luar Super Terminal. Daftar diurutkan dari aktivitas terbaru dan dikelompokkan per hari. Klik pekerjaan untuk melihat prompt, posisi terakhir, dan langkah berikutnya. Gunakan **Ctrl+Shift+F** untuk mencari judul, proyek, prompt, atau ID bukti.

| Status | Artinya |
|---|---|
| **Terblokir** | Pekerjaan tertahan karena masalah akses, layanan yang mati, atau ketergantungan pada orang lain |
| **Butuh kamu** | Agen menunggu jawaban, izin, login, atau tindakanmu saat terjadi error atau kuota habis |
| **Hasil baru** | Agen selesai menjawab dan belum kamu lihat |
| **Berjalan** | Agen sedang bekerja di sini atau di jendela lain |
| **Lanjut nanti** | Kamu menundanya, lewat tombol atau dengan bilang "lanjut nanti" / "continue later" ke agen |
| **Dihentikan** | Pekerjaan terputus karena Esc, terminal ditutup, atau aplikasi ditutup |
| **Baru dikerjakan** | Sudah selesai dan sudah kamu buka, sampai 3 jam setelah dibuka |
| **Belum selesai** | Masih ada sisa pekerjaan |
| **Selesai** | Tidak ada lagi yang perlu dilakukan |

Gabungkan filter proyek dengan **Terblokir** atau **Butuh kamu**. Buka **Lainnya → Obrolan** untuk sapaan dan pertanyaan lepas. Jika klasifikasi keliru, pilih **Tandai selesai** atau **Buka lagi**. Koreksi berlaku sampai isi percakapan berubah. **Ganti proyek** memperbaiki pengelompokan.

**Riwayat** menampilkan prompt dan jawaban lintas akun per hari. Di rincian pekerjaan, **Semua prompt dan hasil** membuka satu percakapan. Keduanya membaca transkrip lokal tanpa memakai kuota model.

### Saat pekerjaan tertahan

Untuk tugas **Terblokir**, periksa **Yang menghalangi**, **Yang perlu kamu lakukan**, dan **Yang tertunda**. Setelah kendala selesai, klik **Sudah beres, lanjutkan** agar agen memeriksa ulang. Di **Pengaturan → Blocker mulai tanggal**, tanggal awal bawaan adalah 20 Desember 2026. Kosongkan untuk menyertakan pekerjaan yang lebih lama.

Ketik `lanjut nanti` atau klik **Lanjut nanti** untuk menunda. Saat tidak ada pekerjaan terblokir, Super Terminal dapat mengingatkan setiap empat jam sampai kamu melanjutkan atau memilih **Hapus pengingat**.

### Rekap otomatis dan notifikasi

Di **Pengaturan → Penulis rekap**, pilih akun Codex atau Claude Code dan modelnya. Pilih **Mati** untuk berhenti. Pada instalasi baru, fitur ini mati. Pilihan lama untuk Notulis tetap dipakai saat memperbarui aplikasi.

Saat aktif, penulis menerima potongan percakapan 14 hari terakhir dari semua agen dan memakai kuota akun yang dipilih. Hanya percakapan yang berubah yang dikirim, maksimal 12 sekaligus. Penulis bekerja tanpa alat dan tanpa menyimpan sesi. Tanpa penulis, aplikasi mengambil cuplikan jawaban atau rekap bawaan Claude Code. Pendeteksian kendala secara lokal bisa melewatkan beberapa kasus.

**Notifikasi Windows** memberi tahu saat agen selesai, membutuhkan jawaban, gagal, atau terblokir. Notifikasi dapat memuat prompt dan hasil. Matikan di **Pengaturan** saat berbagi layar. Terminal yang sedang kamu lihat dikecualikan. Status Antigravity bisa terlambat sekitar 30 detik karena aplikasi membacanya dari transkrip.

## Akses dan notifikasi HP

Tekan **F1 → Akses dan notifikasi HP**. PC perlu menyala, terhubung ke internet, dan menjalankan Super Terminal. Setelah memperbarui aplikasi, buka ulang saat pekerjaan di terminal sudah aman untuk dihentikan.

### Pantau dan balas dari Android

Siapkan Node.js 20 atau lebih baru di `Program Files\nodejs` dan [ngrok](https://ngrok.com/docs/getting-started/) yang sudah dihubungkan ke akunmu di PC. HP memerlukan Android 8 atau lebih baru.

1. Di PC, tekan **F1 → Akses dan notifikasi HP → Hubungkan HP**. QR dan PIN enam angka akan muncul.
2. Pindai QR dengan kamera HP dan buka tautannya di Chrome. Jika ngrok menampilkan peringatan, periksa alamatnya lalu pilih **Visit Site**. Unduh dan pasang aplikasinya. Android akan meminta izin memasang aplikasi dari Chrome.
3. Kembali ke halaman itu dan ketuk **Buka di aplikasi**, atau buka aplikasi dan pilih **Pindai QR**. Masukkan PIN dari PC. QR hanya berlaku sekali selama 5 menit dan dibatalkan setelah 5 PIN yang salah.
4. Izinkan notifikasi. Di **Pengaturan** aplikasi, pilih **Izinkan tetap berjalan** supaya HP tidak menunda pemberitahuan.

Aplikasi Android sudah termasuk di paket rilis. Jika memasang dari kode sumber, jalankan `scripts\build-android.ps1` sebelum `scripts\install-rust.ps1`. Perbarui aplikasi dengan berkas dari PC yang sama, karena Android hanya menerima pembaruan dengan tanda tangan yang sama.

HP tetap terhubung sampai aksesnya dicabut. HP dan PC tidak perlu memakai Wi-Fi yang sama.

| Sekarang | Percakapan | Terminal |
|---|---|---|
| ![Layar Sekarang dengan pekerjaan terblokir dan pertanyaan agen beserta tombol pilihannya](images/hp-sekarang.png) | ![Percakapan dengan prompt di gelembung kanan dan jawaban akhir Codex di kartu bertanda centang](images/hp-percakapan.png) | ![Layar terminal Codex di HP dengan prompt di panel abu-abu](images/hp-terminal.png) |

| Di HP | Gunanya |
|---|---|
| **Sekarang** | Yang butuh jawabanmu, yang sedang berjalan, dan hasil baru. Geser ke kanan untuk menandai selesai atau ke kiri untuk **Lanjut nanti**. |
| **Proyek** | Kemajuan tiap proyek dan langkah berikutnya. Kolom cari menemukan proyek dan pekerjaan. |
| **+** | Tugas baru. Pilih folder dan akun, lalu tekan **Mulai**. Agen berjalan di PC. |
| Percakapan | Prompt-mu ada di gelembung kanan. **Jawaban akhir** agen ada di kartu bertanda centang, dan **Belum selesai** berarti agen berhenti sebelum tuntas. Prompt panjang dilipat. |
| Pilihan agen | Ketuk salah satu jawaban. Jika agen meminta Enter, PC menekannya setelah memastikan kursor ada di pilihanmu. |
| Terminal | Tombol di kanan atas percakapan menampilkan layar agen. Peringatan limit dan baris status Codex disembunyikan. |
| Notifikasi | Jawab izin agen atau tulis balasan tanpa membuka aplikasi. |
| Widget | Ringkasan pekerjaan di layar utama. Pasang dari **Pengaturan → Pasang widget**. |

#### Agar bisa diakses kapan saja

HP hanya bisa menjangkau PC yang menyala, terhubung ke internet, dan menjalankan Super Terminal. Jendelanya boleh diperkecil. Dua pilihan di **F1 → Akses dan notifikasi HP** membantu:

- **Jaga PC tetap menyala** mencegah PC tidur sendiri. Pilihan ini aktif saat HP pertama dihubungkan. Menutup layar laptop tetap bisa menidurkannya.
- **Buka saat Windows menyala** membuka Super Terminal di taskbar setelah kamu masuk ke Windows.

Saat PC tidak terjangkau, HP menampilkan data terakhir beserta jamnya dan tersambung lagi sendiri. Paket gratis ngrok dibatasi [20.000 permintaan dan 1 GB per bulan](https://ngrok.com/docs/pricing-limits/free-plan-limits).

#### Keamanan

HP yang terhubung bisa memberi perintah ke agen, dan agen punya akses penuh ke PC. Siapa pun yang memegang HP itu dalam keadaan terbuka punya kemampuan yang sama.

| Bagian | Perlindungannya |
|---|---|
| Isi percakapan dan perintah | Dienkripsi dari PC sampai HP dengan AES-256-GCM. ngrok bisa melihat waktu, ukuran data, alamat IP, dan ID acak HP, tetapi tidak isinya. |
| Menghubungkan HP | Perlu rahasia 256-bit di dalam QR dan PIN enam angka. QR berlaku 5 menit untuk satu HP dan batal setelah 5 PIN yang salah. |
| Perintah yang direkam lalu dikirim ulang | Ditolak. Setiap perintah punya nomor sekali pakai dan terikat ke koneksi yang sedang terbuka. |
| Jaringan di rumah | Relay hanya mendengarkan di `127.0.0.1`. Tidak ada port router yang dibuka. |

Batasannya:

- Alamat ngrok bisa dibuka siapa saja yang mengetahuinya. Tanpa HP yang terhubung, yang terlihat hanya halaman unduhan.
- Kunci HP disimpan di `%LOCALAPPDATA%\SuperTerminal\mobile.json` tanpa enkripsi tambahan, jadi program lain di akun Windows yang sama bisa membacanya. Di HP, kunci ada di penyimpanan pribadi aplikasi dan tidak ikut dicadangkan.
- Kunci tidak berganti selama HP terhubung. Jika kunci bocor, lalu lintas yang pernah direkam bisa dibuka. Putuskan lalu hubungkan lagi untuk membuat kunci baru.
- Halaman unduhan dikirim lewat ngrok dengan HTTPS biasa. Untuk menghindarinya, pasang `mobile\super-terminal.apk` lewat kabel USB.
- Kode ini belum diaudit pihak luar.

Rahasiakan QR dan PIN.

Aktifkan **Kunci aplikasi** di pengaturan HP untuk meminta sidik jari, wajah, atau PIN. Selama kunci aktif, notifikasi tidak punya tombol jawaban dan widget hanya menampilkan jumlah.

Jika HP hilang, klik **Putuskan** di samping namanya di PC. HP itu langsung kehilangan akses.

### Notifikasi tambahan lewat ntfy

Bagian **Notifikasi tambahan lewat ntfy** bekerja terpisah dari aplikasi Android. Gunakan untuk iPhone atau HP yang tidak memasang aplikasinya. Jika keduanya aktif, satu kejadian bisa memicu dua notifikasi.

1. Pasang [ntfy untuk Android atau iPhone](https://docs.ntfy.sh/subscribe/phone/) dan izinkan notifikasi.
2. Di Android, pindai QR di menu HP dengan pemindai yang mendukung tautan `ntfy://`. Di iPhone atau jika QR tidak terbuka, tekan **+** di ntfy dan masukkan nama topik lengkap berawalan `st-` pada server `ntfy.sh`.
3. Klik **Kirim tes** di PC. Tunggu pesan muncul di HP. Konfirmasi di PC hanya menunjukkan server menerima tes.
4. Jika statusnya mati, klik **Aktifkan notifikasi**. Perubahan langsung berlaku. **Matikan notifikasi** menghentikan pengiriman otomatis. Tombol tes tetap bisa dipakai.

Notifikasi HP terpisah dari notifikasi Windows. Aplikasi mengirim nama agen dan status umum saat tab agen selesai, menunggu jawaban, terblokir, atau gagal, termasuk saat jendela aktif. Antigravity mengandalkan pemindaian transkrip sehingga beberapa perubahan singkat bisa terlewat. Pengiriman memerlukan curl bawaan Windows. Pesan yang gagal saat offline tidak dikirim ulang.

Topik acak disimpan di `%LOCALAPPDATA%\SuperTerminal\phone.json`. [Topik ntfy.sh bersifat publik](https://docs.ntfy.sh/). Siapa pun yang mengetahui nama topik dapat membaca dan mengirim pesan. Jangan ikuti perintah atau tautan dari notifikasi. Jika topik tersebar, klik **Ganti topik**, hapus langganan lama di HP, lalu ulangi langkah di atas. Super Terminal tidak mengirim prompt, hasil pekerjaan, atau nama proyek lewat ntfy.

## Bukti per percakapan

1. Sebelum memulai tugas, klik **Bukti → Dengan bukti** atau **Bukti → Bukti dan PDF**. Klik **+** pada akun tujuan untuk membuka chat baru. Pilihan kembali mati setelah dipakai.
2. Minta hasil yang bisa diamati. Misalnya, “Uji filter Terkirim dengan empat pesanan. Tampilkan tabel sebelum dan sesudah, hitung baris yang salah, lalu coba daftar kosong.”
3. Buka **Pekerjaan** dan pilih percakapan tersebut. Cari kode seperti `BKT-7F3A` bila ada banyak percakapan dengan judul serupa. Klik kode untuk menyalinnya.
4. Periksa kriteria yang lulus, gagal, atau belum diperiksa. Klik gambar untuk memperbesar. Periksa juga cara pengukuran dan satuan pada perbandingan angka.
5. Gunakan **Salin ringkasan**, **Buka folder**, atau **Buka PDF**. Jika awalnya hanya memilih bukti, kamu bisa menekan **Buat PDF** belakangan. Pembuatan PDF memakai Microsoft Edge.

Satu ID terikat ke satu percakapan. Chat lama mempertahankan pilihan awalnya. Untuk menambahkan bukti ke pekerjaan yang dimulai tanpa mode ini, buka chat pengujian baru di folder yang sama. Aplikasi memeriksa struktur `laporan.json` dan file pendukung. Kebenaran hasil pengujian tetap perlu kamu periksa.

Contoh ringkasan yang bisa disalin dari laporan filter pesanan

```text
BUKTI BKT-7F3A
1. LULUS | Pesanan berstatus Dikemas tidak ikut tampil
2. LULUS | Kedua pesanan terkirim tetap terlihat
3. BELUM | Daftar tanpa pesanan
Total: 2 lulus, 0 gagal, 1 belum
Screenshot: 2 | Benchmark: 1
Laporan: C:\…\SuperTerminal\bukti\<id>\laporan.json
```

## Terminal dan kinerja

Aplikasi menggunakan Rust, Microsoft ConPTY, WebView2, dan xterm.js. Terminal aktif memakai WebGL saat tersedia. Di **Pengaturan**, aktifkan **Muat semua alat MCP di Codex** jika alat yang dibutuhkan tidak muncul. Memuat lebih banyak alat dapat menambah waktu mulai dan pemakaian memori.

- **CPU.** Sesi agen baru dan yang dilanjutkan memakai prioritas `BelowNormal`. Proses anak mewarisinya kecuali bila meminta prioritas sendiri. Tes bisa selesai lebih lama ketika CPU sibuk. Jendela utama, login, dan PowerShell yang dibuka langsung mempertahankan prioritas biasa.
- **Jalan** menunjukkan lama giliran agen saat ini. Waktunya dijeda saat menunggu jawaban. **Dibuka** menunjukkan jam mulai terminal.
- **RAM** menjumlahkan memori privat CLI dan proses anaknya. Pengukuran berlangsung sekitar 3, 30, dan 120 detik setelah dibuka. Klik angka untuk mengukur lagi. Arahkan kursor untuk melihat waktu dan jumlah proses. Memori WebView2 dan konsol bersama berada di luar hitungan ini.
- **SSD** menghitung data yang ditulis semua proses dalam terminal sejak dibuka. Windows juga menghitung data antarproses, jadi nilainya merupakan batas atas.
- **Penyimpanan** memperlihatkan ruang SSD dan penggunaan per akun. **Bersihkan cache** membersihkan cache yang bisa diunduh ulang dan file `.tmp` dari profil Codex tambahan yang sedang tidak dipakai. Login, riwayat, dan profil utama tetap ada.

## Pintasan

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

Gambar yang ditempel disimpan sebagai PNG lokal. Terminal menerima lokasi file agar agen yang mendukung lampiran dapat membacanya. Saat kamu menempelkan file dari Explorer, terminal menerima lokasinya. Klik kanan saat teks dipilih akan menyalin pilihan.

## Akses dan data

Codex diluncurkan dengan `--sandbox danger-full-access --ask-for-approval never`. Claude Code dan Antigravity memakai `--dangerously-skip-permissions`. Semua profil memakai hak pengguna Windows yang sama. Pemisahan akun tidak membatasi akses file antarterminal.

Data aplikasi berada di `%LOCALAPPDATA%\SuperTerminal`. Jangan unggah folder ini ke Git atau membagikan isinya tanpa memeriksanya dulu.

| Lokasi | Isi |
| --- | --- |
| `profiles-v3.json` dan `profiles/` | Pengaturan akun dan direktori profil tambahan |
| `digest.json` dan `work.json` | Rekap, koreksi status, pengingat, dan nama proyek |
| `handoff/` | Catatan untuk melanjutkan pekerjaan di akun lain |
| `bukti/` | Laporan, screenshot, dan PDF per chat |
| `tempel/` | Gambar yang ditempel. Gambar buatan aplikasi yang lebih tua dari 30 hari dibersihkan saat menyimpan gambar berikutnya. |

Super Terminal membaca riwayat di lokasi milik masing-masing CLI. File versi lama `profiles-v2.json`, `projects.json`, dan `notulis.json` tetap disimpan saat migrasi.

## Pengembangan dan pengujian

Lihat [skrip instalasi](../scripts/install-rust.ps1) dan [konfigurasi Rust](../native/Cargo.toml). Codex dicari di instalasi npm resmi dan folder pengguna yang didukung. Claude Code dicari di `%USERPROFILE%\.local\bin` dan Antigravity di `%LOCALAPPDATA%\agy\bin`. Keduanya juga bisa ditemukan di folder absolut pada `PATH`.

Dari direktori utama repositori, setelah `npm.cmd ci` dan dengan Rust tersedia di `PATH`, jalankan pengujian berikut.

```powershell
npm.cmd test
cargo.exe test --manifest-path .\native\Cargo.toml --release --locked
```

Skrip instalasi menjalankan uji aplikasi Windows sebelum mengganti versi terpasang. Untuk membuka Claude Code dan Antigravity asli selama pengujian tanpa mengirim prompt, jalankan langkah tambahan berikut setelah instalasi.

```powershell
$env:ST_TEST_AGENTS = '1'
try {
    $uji = Start-Process -FilePath .\native\target\release\super-terminal.exe -ArgumentList '--smoke-test' -WindowStyle Hidden -PassThru -Wait
    if ($uji.ExitCode -ne 0) { throw 'Uji aplikasi gagal.' }
    $folder = (Get-Content -LiteralPath "$env:TEMP\SuperTerminal-smoke-last.txt" -Raw).Trim()
    Get-Content -LiteralPath (Join-Path $folder 'result.json') -Raw
} finally {
    Remove-Item Env:ST_TEST_AGENTS
}
```

### Arsip

- [Panduan bergambar versi 3.4.2 (PDF)](Panduan-Super-Terminal.pdf). Urutan pekerjaan dan beberapa menu sudah berubah.
- [Teknologi dan hasil pengukuran versi 3.4 (PDF)](Teknologi-Super-Terminal.pdf)
- [Audit versi 2.x](../AUDIT-RUST.md)
- [Super Terminal 1.1.0 dengan Electron](electron.md)
