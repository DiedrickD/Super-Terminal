# Audit Super Terminal Rust

## Versi 2.4.0 · 26 Desember 2026

### Kecepatan dan respons

Pada Windows x64 yang sama, versi 2.3.0 terpasang dan build rilis 2.4.0 masing-masing menjalani 10 uji aplikasi dengan profil terisolasi. Lima pengukuran pertama dilakukan per versi. Lima berikutnya dijalankan berselang-seling untuk memeriksa pengaruh beban komputer. Notulis nonaktif, tanpa panggilan model. Semua angka dalam milidetik, lebih kecil lebih cepat.

| Tahap | 2.3.0 median 10 uji | 2.4.0 median 10 uji | 2.3.0 berselang-seling | 2.4.0 berselang-seling |
|---|---:|---:|---:|---:|
| Mulai aplikasi sampai UI siap | 859,5 | 813,5 | 801 | 814 |
| Buka tab sampai prompt PowerShell | 727 | 647,5 | 700 | 690 |
| Respons perintah PowerShell setelah siap | 31,48 | 30,98 | 31,3 | 31,0 |
| Pindah akun | 4,85 | 3,78 | 3,65 | 4,75 |
| Pindah akun persentil ke-95 | 8,45 | 5,90 | 7,4 | 8,1 |

Setiap uji `--smoke-test` mencatat waktu mulai di `startup-ms.txt` dan hasil lain di `result.json` pada folder yang ditunjuk `%TEMP%\SuperTerminal-smoke-last.txt`. Respons diukur dari pengiriman enam perintah pendek hingga hasil diproses xterm.js, lalu diambil median. Ini mencakup PowerShell dan ConPTY. Waktu melihat karakter muncul saat mengetik tidak diukur. Setiap uji juga menghitung median dan persentil ke-95 dari 20 perpindahan akun. Pemeriksaan prompt pertama memakai interval 25 ms. Beban komputer berubah selama uji. Arah selisih waktu buka dan pindah akun berbalik pada seri berselang-seling sehingga belum ada bukti percepatan yang konsisten pada kedua tahap itu.

**Perubahan yang terukur dengan jelas terjadi saat status tab berganti.** Uji terpisah memakai HTML, CSS dan JavaScript antarmuka Rust di Chromium lewat Electron, dengan lima profil contoh dan enam tab simulasi pada profil yang dipilih. Setelah 10 kali pemanasan, status satu tab berganti antara berjalan dan selesai 100 kali. Setiap perubahan diikuti pembacaan lebar deretan tab untuk memaksa penghitungan tata letak. Tiga kali uji per versi memberi hasil berikut.

| Versi | Waktu 100 perubahan | Median |
|---|---|---:|
| 2.3.0 | 199,3 / 201,3 / 190,4 ms | 199,3 ms |
| 2.4.0 | 38,2 / 24,3 / 18,8 ms | 24,3 ms |

Versi 2.4.0 memperbarui judul dan penanda akun yang terpengaruh. Elemen tab lain tetap terpasang. Penghematan sekitar 88% hanya berlaku untuk simulasi pembaruan UI tersebut. Uji Windows dengan ConPTY juga memeriksa identitas elemen tab dan profil setelah perubahan status dan keberadaan tab sesudah 20 perpindahan. Pengukuran ini tidak mencakup proses inferensi model.

### Tampilan dan penggunaan sehari-hari

- Profil yang belum masuk memakai satu baris dengan tombol **Masuk**. Pada contoh lima profil dengan dua sesi keluar, empat profil utuh terlihat di area kerja sekitar 840 × 510 piksel, sebelumnya tiga.
- Notulis cukup diaktifkan dengan memilih akun. Model, penalaran dan terminal tambahan berada di bagian yang bisa dibuka. Pada ukuran terkecil tombol tindakan tetap terlihat saat isi pengaturan digulir. Uji visual juga mencakup area 1170 × 760 piksel.
- Catatan menampilkan asal, waktu, prompt, hasil, keputusan dan pertanyaan. Setiap bagian mempunyai teks dan ikon. Prompt panjang bisa dibuka terpisah. Riwayat lengkap hanya diminta ketika panel catatan terbuka. Perubahan status mengirim data singkat.
- Pengukuran ulang ukuran terminal dilewati selama dimensi, ukuran huruf dan skala layar sama. Data keluaran memakai dekoder Base64 bawaan jika tersedia. Penulisan JSON memakai buffer sebelum penggantian berkas.

### Verifikasi dan tindak lanjut

- 27 uji Rust dan 17 uji JavaScript lulus. Dua uji Rust yang memerlukan sesi CLI dikecualikan dari proses otomatis. Satu uji terpisah memakai akun yang diizinkan untuk merangkum percakapan buatan. Dalam 8,64 detik hasilnya mempertahankan pilihan CSV dan UTF-8, tiga tes yang lulus dan keputusan kolom telepon yang belum disetujui. Satu contoh belum cukup untuk memperkirakan waktu tunggu rata-rata.
- Windows menerima permintaan notifikasi uji. Kemunculan banner di desktop bergantung pada pengaturan pengguna. Antigravity dan Claude Code berhasil dibuka. Pengiriman data dari kedua CLI diuji dengan masukan simulasi. Pengujian percakapan nyata pada keduanya masih diperlukan.
- Prioritas pengukuran berikutnya adalah latensi saat banyak tab mengalirkan teks, RAM dengan 100 catatan dan waktu tunggu antrean saat beberapa sesi selesai bersamaan. Untuk UI, uji berikutnya perlu mencakup pembaca layar, skala 150–200% dan kebutuhan pencarian catatan pada riwayat penuh.

## Versi 2.1.0 dan pemakaian RAM

Pengukuran dilakukan pada 22 Desember 2026 di Windows 11 x64 dengan Codex CLI 0.179.0. Windows melaporkan RAM privat yang sedang digunakan melalui `Win32_PerfRawData_PerfProc_Process.WorkingSetPrivate`. Angka berikut menjumlahkan nilai tersebut pada proses terkait dan mengecualikan proses pengukur. Nilai bisa berubah karena aktivitas, pemuatan alat, serta pengelolaan memori oleh Windows.

| Cakupan pengukuran | Kondisi | RAM privat |
|---|---|---:|
| Seluruh aplikasi 2.0, termasuk WebView2 dan proses anak | Empat tab Codex | 2.247,8 MiB |
| Seluruh aplikasi 2.0, pengukuran sesudah menutup tiga tab | Satu tab Codex | 396,1 MiB |
| Satu tab uji 2.1, termasuk proses anak | Codex lengkap, 19 proses | 622,7 MiB |
| Satu tab uji 2.1, termasuk proses anak | Codex hemat, 2 proses | 62,7 MiB |

Dua baris pertama menunjukkan dampak menutup tab. Dari total awal, Node.js memakai 1.550,9 MiB. Penutupan tab tidak mengeluarkan profil dari akun.

Dua baris terakhir membandingkan mode pada akun dan folder kerja yang sama. Masing-masing diuji terpisah menggunakan ConPTY tanpa mengirim prompt. Pengukuran diambil pada detik ke-18 sejak program uji dimulai, di luar jendela utama dan WebView2. Mode lengkap menjalankan tujuh proses Node.js dengan total 487,7 MiB. Mode hemat mengurangi RAM privat sekitar 90% dalam sampel ini. Pengukuran ini tidak memprediksi konsumsi saat model menjalankan pekerjaan.

- Memilih profil, memeriksa kuota, atau menyelesaikan login tidak membuka tab otomatis. Pengecekan kuota dibatasi hingga dua profil secara bersamaan.
- **Codex hemat** membaca konfigurasi yang berlaku untuk folder dan profil. Tab melewati server MCP lokal opsional dengan transport stdio. Pengaturan server wajib, server HTTP, dan server yang sudah dinonaktifkan tetap berlaku. Opsi diterapkan hanya pada proses tab itu. Lihat [konfigurasi MCP Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli).
- **Codex lengkap** memakai konfigurasi normal. Riwayat tersedia dalam dua mode melalui panah di samping **+**. Menutup tab menghentikan prosesnya. Percakapan yang sudah tersimpan bisa dilanjutkan dari akun dan folder yang sesuai.

Keempat belas tes unit lulus. Uji peluncuran Codex `measure_live_terminal` dijalankan terpisah selama 25 detik per mode. Kedua mode menghasilkan keluaran, tetap berjalan sampai akhir uji, dan berhenti saat tab uji ditutup. Pemeriksaan JavaScript, format Rust, dan Clippy lulus.

Uji integrasi pada berkas 2.1.0 terpasang memakai dua profil sementara, WebView2 dan PowerShell. Uji memeriksa pilihan mode pada simulasi akun siap pakai, perpindahan tanpa membuka tab otomatis, indikator terminal, pembatalan login, serta penutupan dan penghapusan profil uji. Antarmuka siap dalam 781 ms. Median 20 perpindahan akun sebesar 3,35 ms. Ketiga pintasan mengarah ke berkas 2.1.0.

## Hasil audit awal versi 2.0

Pengujian dilakukan di Windows 11 x64 pada 22 Desember 2026. Versi Rust dipasang berdampingan dengan Electron 1.0. Pintasan **Super Terminal Rust** tersedia di Desktop, menu Start, dan folder proyek. Enam profil berhasil diimpor, Akun 3 tetap dipilih, dan Akun 7 tidak ada dalam daftar. Enam proses lama masih berjalan saat pemeriksaan terakhir.

## Temuan dan perubahan

| Area | Temuan di aplikasi lama | Perubahan yang diuji di versi Rust |
|---|---|---|
| Login yang belum selesai | Daftar sudah menyimpan profil sebelum login berhasil. Perintah penghapusan ditolak ketika login atau pemeriksaan kuota aktif. | Profil baru bersifat sementara. Pembatalan menghentikan upaya login. Penghapusan membatalkan pemeriksaan profil tersebut sebelum melanjutkan. |
| Terminal yang sedang berjalan | Indikator akun terpilih menggantikan status proses. Beberapa pesan kesalahan masuk ke dialog yang sedang tertutup. | Tanda centang menunjukkan pilihan. Titik hijau dan jumlah proses muncul pada setiap akun yang memiliki terminal. Titik abu-abu dan tulisan **Berhenti** muncul ketika hitungan nol. |
| Penutupan terminal | Pengguna harus menutup setiap tab sebelum mengeluarkan akun. | Konfirmasi menyebut jumlah terminal yang akan ditutup. Rust memeriksa konfirmasi dan menghentikan proses pada profil tujuan saja. Profil bawaan dilindungi. |
| Perpindahan akun | Setiap pilihan menulis berkas dan seluruh panel digambar ulang. | Pilihan terakhir disimpan setelah jeda 220 ms atau saat aplikasi ditutup secara normal. Baris yang tidak berubah dipertahankan. Terminal tidak dibuat ulang saat kembali ke tab yang sudah berjalan. |
| Kuota | Pengambilan data dan perpindahan akun bisa saling mengganggu. | Profil terpilih diprioritaskan. Maksimum tiga pemeriksaan berjalan bersamaan. Permintaan untuk profil yang sama digabung. Pemeriksaan rutin setiap tiga menit dan saat Windows aktif kembali. |
| Keluaran terminal | Saluran keluaran tidak membatasi jumlah data yang menunggu pemrosesan oleh tampilan. | Setiap terminal mempunyai batas delapan blok, masing-masing hingga 32 KiB. xterm.js mengonfirmasi data sesudah diproses. |
| Penyimpanan | Dua aplikasi dapat saling menimpa konfigurasi jika keduanya menulis berkas yang sama. | Versi Rust mengimpor satu kali ke `profiles-v2.json`. Perubahan ditulis ke berkas sementara lalu diganti secara atomik. Berkas versi lama tidak ditimpa. |

## Hasil pengukuran

| Pengukuran | Hasil |
|---|---:|
| Dari awal fungsi utama hingga antarmuka mengirim sinyal siap, peluncuran versi terpasang | 990 ms |
| Dari perintah peluncuran Windows sampai jendela terdeteksi, satu kali pengamatan | 1,37 detik |
| Median 20 perpindahan antara dua profil uji | 3,85 ms |
| Persentil ke-95 perpindahan yang sama | 6,9 ms |
| Pembukaan PowerShell sampai prompt terdeteksi di profil uji | 394 ms |
| Median enam perintah PowerShell singkat setelah pemanasan | 15,6 ms |
| Ukuran berkas EXE terpasang | 2.774.016 byte |

Uji perpindahan menggunakan jendela WebView2 tersembunyi, dua profil uji tanpa login, dan satu tab PowerShell yang sudah berjalan. Pengukuran mencakup konfirmasi pilihan dari Rust sampai pengolahan pembaruan antarmuka. Waktu gambar tampil di monitor, pembukaan proses Codex baru, akses jaringan, dan respons model berada di luar pengukuran ini. Tidak ada perbandingan kecepatan langsung terhadap Electron.

## Cakupan pengujian

- Sepuluh tes unit Rust lulus, termasuk migrasi satu arah, pembatalan login, benturan pemeriksaan kuota dengan penghapusan, perlindungan profil utama, kegagalan logout, pemisahan data akun, dan validasi alamat login.
- Sepuluh tes bawaan Electron lulus. Pemeriksaan Rust dengan Clippy dan pemeriksaan format lulus.
- Uji integrasi menjalankan WebView2 dan ConPTY dengan PowerShell sungguhan di folder sementara. Uji ini memeriksa keluaran perintah, perpindahan akun, penghentian proses, penghapusan login tertunda, dan konfirmasi menutup tab saat pemeriksaan kuota berlangsung.
- Uji tampilan memakai data contoh pada ukuran 1280 × 720 dan 840 × 550 piksel. Pemeriksaan Windows pada aplikasi terpasang mengonfirmasi enam baris Plus dengan persentase kuota. Akun 3 menunjukkan satu terminal. Proses Codex 0.179.0 terdeteksi di bawah proses Rust.
- Alur login baru dihentikan sebelum verifikasi pengguna. Uji tidak keluar dari akun sungguhan dan tidak mengirim prompt ke model.

## Penyimpanan dan batasan

`%LOCALAPPDATA%\SuperTerminal\profiles.json` tetap dipakai aplikasi lama. Setelah impor pertama, penambahan dan perubahan nama di salah satu daftar tidak otomatis muncul di daftar lain. Profil bawaan memakai `%USERPROFILE%\.codex`. Profil tambahan tetap memakai `%LOCALAPPDATA%\SuperTerminal\profiles\<id>`. Kedua versi mengakses sesi Codex pada folder yang sama. Logout dapat memengaruhi akun itu di kedua versi. Mengeluarkan profil mempertahankan riwayat dan folder lokal.

Indikator menghitung proses terminal yang hidup di jendela Rust, termasuk PowerShell. Terminal yang sedang menunggu input tetap dihitung. Proses milik Electron dan jendela terminal lain dikelola secara terpisah. Sesi yang sudah berjalan tidak berpindah antaraplikasi.

Konfigurasi Codex mempertahankan mode **Akses penuh** dari versi lama. Gunakan hanya pada folder tepercaya. Pengecekan akun memakai [Codex App Server](https://learn.chatgpt.com/docs/app-server) melalui stdio. Antarmuka menerima status profil dan kuota. Data autentikasi Codex tetap berada dalam folder profil. Tanggal langganan dari data sesi hanya petunjuk. Konfirmasikan tagihan melalui pengaturan ChatGPT.

## Bangun dan pasang ulang

Kode Rust berada di `native/src`. Antarmuka berada di `native/ui` dan memakai aset bersama dari `app`. Versi terpasang menjalankan Rust, WebView2 Runtime, dan Codex CLI. Pembuatan paket menggunakan aset npm yang terpasang dan rcedit untuk ikon Windows.

Di komputer ini toolchain Rust GNU x64, Binutils, dan Cargo berada di `%LOCALAPPDATA%\SuperTerminal-Toolchain`. Skrip instalasi mengatur lingkungannya hanya selama proses build. Pada komputer lain siapkan Rust x64, Codex CLI, WebView2 Runtime, serta dependensi npm melalui `npm.cmd ci` pada folder proyek.

Jalankan perintah berikut dari folder SuperTerminal untuk membangun dan memasang aplikasi.

```powershell
.\scripts\install-rust.ps1 -Run
```

Skrip menjalankan build rilis, tes unit, dan uji integrasi sebelum menyalin aplikasi. Mulai versi 2.1.0, skrip dapat mengganti EXE saat jendela lama terbuka jika WebView2Loader.dll tetap sama. Aplikasi yang sedang berjalan tetap memakai kode lama sampai ditutup. Buka ulang sesudah pekerjaan di semua tab selesai. Jika DLL juga perlu diganti, tutup jendela setelah menyimpan pekerjaan lalu jalankan instalasi kembali.

Untuk menjalankan uji integrasi secara terpisah gunakan `native\target\release\super-terminal.exe --smoke-test` setelah build dan pemasangan DLL. Lokasi hasil uji paling baru tersimpan di `%TEMP%\SuperTerminal-smoke-last.txt`.
