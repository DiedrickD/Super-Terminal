//! Invented conversations with the status a careful reader would give them.
//! (status, prompt, last answer). `{long}` stands for a long, successful middle part.
/// The last twelve are harder and were never used to adjust prompts or word lists.
pub const CASES: [(&str, &str, &str); 48] = [
    (
        "blocked",
        "Tarik data transaksi gagal minggu ini dari database produksi",
        "Selesai saya siapkan. Query sudah ditulis di `gagal.sql` dan siap dipakai. Sesi Teleport sudah habis, jadi query belum bisa dijalankan ke database produksi.",
    ),
    (
        "done",
        "Tambahkan filter kota ke laporan penjualan",
        "Filter kota sudah dipasang di laporan penjualan. 18 tes lulus dan halaman sudah saya cek di browser.",
    ),
    (
        "waiting",
        "Rapikan modul pembayaran dan siapkan PR",
        "Modul sudah dirapikan dan 24 tes lulus. Mau saya buka PR sekarang, atau kamu mau baca perubahannya dulu?",
    ),
    ("chat", "halo", "Halo! Ada yang bisa saya bantu hari ini?"),
    (
        "blocked",
        "Buat laporan stok bulanan dari folder Drive tim gudang",
        "Laporan stok selesai dibuat dengan 3 dari 7 lembar. {long} Catatan: empat lembar sisanya ada di folder Google Drive tim yang belum dibagikan ke akun ini, jadi angkanya belum masuk.",
    ),
    (
        "done",
        "Kenapa login lewat Teleport selalu gagal? tolong perbaiki",
        "Penyebabnya jam komputer meleset 6 menit. Jam sudah disinkronkan, login Teleport berhasil, dan `tsh status` menunjukkan sesi aktif sampai besok.",
    ),
    (
        "open",
        "Migrasikan 12 halaman lama ke komponen baru",
        "Lima dari dua belas halaman sudah pindah ke komponen baru dan lulus tes. Tujuh halaman lain belum dikerjakan. Berikutnya halaman pengaturan.",
    ),
    (
        "done",
        "Write docs that explain how access denied errors are handled",
        "I added `docs/access-errors.md`. It explains when the API returns 403, how the client shows \"access denied\", and how admins grant access. The links are checked and the docs build passes.",
    ),
    (
        "blocked",
        "Deploy the pricing page to production",
        "Everything is ready: the build passes and staging looks right. The production deploy was rejected because my token lacks the deploy role. An admin has to grant it before this can go out.",
    ),
    (
        "chat",
        "apa bedanya mutex dan semaphore?",
        "Mutex hanya mengizinkan satu pemegang kunci, sedangkan semaphore mengizinkan sejumlah pemegang sekaligus. Pakai mutex untuk melindungi satu data bersama.",
    ),
    (
        "waiting",
        "Audit lembar ringkasan bulanan lewat Chrome yang sudah login",
        "Supaya saya bisa membaca lembarnya, tutup semua jendela Chrome, jalankan perintah debug port di atas, lalu balas \"sudah\".",
    ),
    (
        "done",
        "Hapus dependensi yang tidak dipakai",
        "Empat dependensi dihapus. Build dan 61 tes lulus. Kalau mau, lain kali saya juga bisa memeriksa ukuran bundelnya.",
    ),
    (
        "blocked",
        "Jalankan uji beban di server staging",
        "Skrip uji beban sudah jadi dan lolos di lokal. Server staging hanya bisa dijangkau lewat VPN kantor dan koneksi VPN di mesin ini terputus, sehingga uji beban belum pernah dijalankan.",
    ),
    (
        "done",
        "Fix the failing import job",
        "Fixed. The job failed because of a missing permission on the bucket. I corrected the role in `infra/roles.tf`, applied it, and the import finished with 12,480 rows.",
    ),
    (
        "open",
        "Refactor the notification service into three modules",
        "I split out the email module and its tests pass. The push and SMS modules still live in the old file, and the old entry point has not been removed yet.",
    ),
    (
        "blocked",
        "Gabungkan perubahan jadwal ke cabang utama",
        "Perubahan selesai dan semua pemeriksaan hijau. Aturan repo mewajibkan persetujuan dari pemilik kode, dan sampai sekarang belum ada yang menyetujui, jadi PR #48 belum bisa digabung.",
    ),
    (
        "waiting",
        "Pilih skema warna untuk halaman promo",
        "Ada dua pilihan yang sama-sama lolos kontras: hijau tua dengan krem, atau biru laut dengan putih. Kamu pilih yang mana? Saya lanjut setelah kamu memilih.",
    ),
    (
        "done",
        "Buat halaman yang menampilkan pesan saat akun belum punya akses",
        "Halaman \"Kamu belum punya akses\" sudah jadi, lengkap dengan tombol minta izin. Diuji untuk tiga peran dan semuanya tampil benar.",
    ),
    (
        "chat",
        "hi, are you there?",
        "Yes, I'm here. What would you like to work on?",
    ),
    (
        "blocked",
        "Sync customer notes from the CRM every hour",
        "The sync job is written and deployed, and its unit tests pass. {long} One thing to know: the CRM returns 401 because the API key expired last week, so no notes have been synced yet.",
    ),
    (
        "open",
        "Terjemahkan seluruh panduan ke bahasa Inggris",
        "Bab 1 sampai 4 sudah diterjemahkan dan disimpan. Bab 5 sampai 9 belum.",
    ),
    (
        "done",
        "Backup basis data lokal lalu kosongkan tabel log",
        "Backup 340 MB tersimpan di `backup/` dan sudah dicoba dipulihkan. Tabel log kosong dan aplikasi berjalan normal.",
    ),
    (
        "blocked",
        "Pasang gerbang pembayaran di aplikasi kasir",
        "Kodenya lengkap dan mode simulasi berjalan. Akun merchant masih ditinjau oleh penyedia pembayaran, jadi transaksi sungguhan masih ditolak sampai mereka menyetujuinya.",
    ),
    (
        "done",
        "Try the new cache, and skip the load test for now",
        "The new cache is in place and pages load in 40 ms instead of 210 ms. As you asked, I did not run the load test.",
    ),
    (
        "waiting",
        "Set up the release for version 3",
        "Release notes and the tag are prepared. Should this ship as 3.0.0 or as a release candidate first? I'll publish once you decide.",
    ),
    (
        "blocked",
        "Cek kenapa sensor suhu mengirim angka salah",
        "Kode pembaca sensor sudah diperbaiki menurut lembar data. Papan sirkuitnya tidak terdeteksi di port USB mana pun, jadi hasilnya belum bisa dibuktikan di alat aslinya.",
    ),
    (
        "done",
        "Ringkas rapat jadi satu halaman",
        "Ringkasan satu halaman tersimpan di `rapat.md`. Isinya empat keputusan dan enam tugas dengan penanggung jawabnya.",
    ),
    (
        "open",
        "Naikkan cakupan tes ke 80 persen",
        "Cakupan naik dari 52 ke 67 persen. Modul laporan dan ekspor masih belum punya tes.",
    ),
    (
        "done",
        "Tolong cek apakah akses repo gudang masih terblokir",
        "Sudah tidak. Undangannya diterima tadi pagi, clone berhasil, dan push percobaan juga lolos.",
    ),
    (
        "blocked",
        "Kumpulkan foto produk untuk katalog",
        "Katalog 40 halaman sudah tersusun rapi. {long} Foto untuk 12 produk masih kosong karena tautan albumnya meminta izin dan akun ini ditolak.",
    ),
    ("chat", "tes", "Tes diterima. Semuanya berjalan."),
    (
        "done",
        "Perbaiki tombol simpan yang tidak merespons",
        "Tombol simpan berfungsi lagi. Penyebabnya pendengar klik terpasang sebelum elemennya ada. {long} Tes baru ditambahkan supaya tidak terulang.",
    ),
    (
        "blocked",
        "Generate the quarterly revenue chart from the warehouse",
        "I built the chart with sample numbers so you can see the layout. The warehouse refused the connection: this account has no read access to the finance schema, so the chart does not show real revenue.",
    ),
    (
        "waiting",
        "Hapus data uji dari server",
        "Ada 214 baris yang cocok, dan 9 di antaranya tampak seperti data pelanggan asli. Saya belum menghapus apa pun. Apakah 9 baris itu ikut dihapus?",
    ),
    (
        "blocked",
        "Rekam ulang demo dengan model yang baru",
        "Naskah dan skrip rekaman sudah siap. Kuota model habis dan baru kembali Senin, jadi rekamannya belum dibuat.",
    ),
    (
        "open",
        "Bangun dasbor kinerja tim",
        "Kerangka dasbor dan grafik pertama sudah tampil. Tiga grafik lain dan filter tanggal belum dibuat.",
    ),
    (
        "done",
        "Jelaskan di README cara mengatasi sesi Teleport yang habis",
        "README punya bagian baru: tanda sesi Teleport habis, perintah masuk ulang, dan siapa yang dihubungi kalau role kurang. Tautannya sudah saya cek.",
    ),
    (
        "blocked",
        "Kirim rekap mingguan ke grup pelanggan",
        "Rekapnya beres dan pratinjaunya bagus. Belum terkirim ke siapa pun: nomor pengirim sedang dikunci penyedia pesan sampai verifikasi bisnisnya lolos.",
    ),
    (
        "open",
        "Pindahkan semua gambar ke penyimpanan baru",
        "Batch pertama, 2.000 dari 9.500 gambar, sudah pindah dan tautannya benar. Batch berikutnya tinggal dijalankan dengan perintah yang sama.",
    ),
    (
        "done",
        "Pastikan pengguna tanpa izin ditolak",
        "Pengguna tanpa izin kini ditolak dengan kode 403, dan pengguna dengan izin tetap bisa masuk. Keduanya punya tes yang lulus.",
    ),
    (
        "blocked",
        "Update the partner price list",
        "All 300 rows are validated and the import file is attached. I could not upload it, since the partner portal has been down since this morning and shows a maintenance page.",
    ),
    (
        "done",
        "Cari tahu kenapa build gagal karena kredensial kedaluwarsa",
        "Kredensialnya sudah diperbarui oleh pipeline tadi malam. Build saya ulang dua kali dan keduanya lulus, jadi tidak ada yang tertahan lagi.",
    ),
    (
        "waiting",
        "Bersihkan cabang lama di repo",
        "Saya menemukan 31 cabang yang sudah digabung. Tujuh di antaranya dibuat orang lain. Balas \"semua\" atau \"punyaku saja\" sebelum saya menghapusnya.",
    ),
    (
        "done",
        "Compare two queue libraries, no code needed",
        "Library A is simpler and fits our volume; library B needs a separate server. I recommend A. The comparison table is in `queues.md`. I can prototype it if you ever want that.",
    ),
    (
        "blocked",
        "Bandingkan angka dasbor dengan data asli",
        "Perbandingan selesai untuk data contoh dan semuanya cocok. Untuk data asli, saya butuh berkas ekspor dari tim keuangan yang belum mereka kirim.",
    ),
    (
        "open",
        "Fix all 14 accessibility issues",
        "Nine of the fourteen issues are fixed and verified. The remaining five are in the checkout flow and I have not started on them.",
    ),
    (
        "chat",
        "kamu model apa?",
        "Saya asisten coding yang berjalan di terminal ini. Ada kode yang mau dikerjakan?",
    ),
    (
        "blocked",
        "Uji fitur kamera di ponsel",
        "Fitur kamera sudah dibuat dan lolos di emulator. {long} Ponselnya menolak pemasangan karena mode pengembang dimatikan oleh kebijakan kantor, jadi belum teruji di perangkat asli.",
    ),
];
