# Spesifikasi Aplikasi Immersion UPITRA

Versi 17 November 2026

## Ringkasan dan prinsip satu jalur

Usulannya satu aplikasi web, nama kerja **Portal Immersion UPITRA**, yang menjadi satu-satunya tempat proses Immersion berjalan, dari penyusunan kurikulum sampai tracer study. Setiap mahasiswa punya **satu Berkas Immersion per periode**. Berkas itu bergerak melewati 8 tahap dan 4 gate sesuai slide model bisnis. Biro Layanan Immersion memiliki alurnya dari awal sampai akhir, dan unit lain bekerja di dalam aplikasi lewat antrean tugasnya masing-masing.

Tujuh aturan "satu jalur" berikut mengikat seluruh desain. Setiap fitur yang melanggar salah satunya tidak dibangun.

1. **Satu sumber per data.** Setiap data punya satu sistem asal. Data akademik (IPK, SKS lulus, status aktif) dibaca dari SIAKAD dan tidak bisa diketik ulang. Data mitra hanya diisi di modul Mitra. Nilai hanya diinput di modul Asesmen, lalu dikirim ke SIAKAD satu kali.
2. **Satu pemilik per keputusan.** Setiap persetujuan punya tepat satu peran Accountable (lihat matriks RACI). Peran lain memberi masukan atau menerima informasi, tetapi tidak menyetujui ulang.
3. **Satu alur status per entitas.** Status hanya bergerak maju dalam satu urutan. Revisi selalu dikembalikan ke pengaju di alur yang sama, tanpa jalan pintas dan tanpa alur alternatif.
4. **Satu pintu masuk per aksi.** Pengajuan, unggah dokumen, dan persetujuan hanya lewat tombol di aplikasi. Email, WhatsApp, dan kertas bukan jalur resmi. Keputusan di luar aplikasi belum berlaku sampai dicatat di aplikasi oleh pemiliknya.
5. **Isi sekali, pakai berkali-kali.** Logbook mingguan menjadi bahan laporan, laporan menjadi bahan penilaian, dan penilaian menjadi rekognisi 40 SKS. Tidak ada formulir yang meminta ulang data yang sudah ada.
6. **Satu antrean tugas per orang.** Setiap pengguna melihat semua tugasnya di satu Inbox, lengkap dengan tenggat dan eskalasi otomatis.
7. **Gate diputuskan per angkatan, bukan per mahasiswa.** Kasus perorangan diselesaikan Prodi atau Biro sebelum gate. Pimpinan memutuskan satu paket gate per periode, dengan daftar nama yang lolos dan yang tidak.

**Istilah.** *Periode* = satu angkatan Immersion selama 1 tahun (2 semester, 40 SKS). *Skema* = Internship/Co-op, Research & Outreach, Entrepreneurship, atau Learning Experience. *Program* = satu skema yang dibuka pada satu periode, dengan kuota dan rubrik sendiri. *Learning Agreement (LA)* = kesepakatan tiga pihak (mahasiswa, Prodi, mitra) tentang proyek, CPL, dan mata kuliah yang dikonversi.

**Empat skema, satu alur.** Keempat skema adalah jalur magang yang berbeda, masing-masing dengan ketentuannya sendiri. Aplikasi tidak membuat empat alur terpisah. Alur status, tahap, dan gate sama untuk semua mahasiswa; yang berbeda hanya **Aturan Skema** yang dipasang ke tiap Program dan dibaca otomatis di titik-titik tertentu:

| Titik di alur utama | Yang diatur per skema | Contoh perbedaan (diisi Biro dan Prodi, bukan ditebak sistem) |
| --- | --- | --- |
| Tahap 3, cek eligibilitas | syarat minimum (IPK, SKS lulus, semester, mata kuliah prasyarat, dokumen) | Entrepreneurship mensyaratkan proposal usaha; Research & Outreach mensyaratkan calon dosen pembimbing riset |
| Tahap 3, formulir pendaftaran | isian dan dokumen wajib | CV dan portofolio, proposal usaha, proposal riset, rencana belajar |
| Tahap 4, matching | jenis "tempat" yang dicocokkan | perusahaan (Internship/Co-op), proyek riset atau desa binaan (Research & Outreach), inkubator dan usaha sendiri (Entrepreneurship), program belajar mitra (Learning Experience) |
| Tahap 4, Learning Agreement | templat LA dan pihak yang menandatangani | mentor industri, kepala lab, pendamping inkubator |
| Tahap 5 dan 6, pelaksanaan | jenis laporan dan frekuensinya, milestone wajib | logbook mingguan, laporan riset, laporan omzet dan validasi pasar |
| Tahap 7, asesmen | rubrik, komponen dan bobot nilai, pemetaan ke mata kuliah 40 SKS | bobot nilai mitra lebih besar di Internship, nilai produk usaha di Entrepreneurship |

Aturan Skema dikunci per periode begitu Gate Program Readiness lolos. Perubahan di tengah periode hanya berlaku untuk periode berikutnya, sehingga satu angkatan tidak pernah punya dua versi aturan. Mahasiswa memilih satu skema saat mendaftar. Pindah skema setelah Gate Eligibility hanya lewat pengunduran diri dari berkas lama dan pendaftaran ulang di periode berikutnya, bukan lewat jalur khusus.

## Peran dan hak akses

Ada 16 peran. Akses diberikan menurut peran dan cakupan: seorang Kaprodi hanya melihat mahasiswa prodinya, PIC Mitra hanya melihat kandidat dan peserta di organisasinya. Semua login lewat SSO kampus, kecuali pengguna mitra yang memakai akun undangan dengan verifikasi email dan OTP.

| Peran | Diisi oleh | Yang bisa dilakukan | Yang sengaja tidak bisa |
| --- | --- | --- | --- |
| Mahasiswa | mahasiswa aktif | mendaftar, memilih skema dan preferensi, menandatangani LA, mengisi logbook dan laporan, melaporkan masalah, mengisi survei dan tracer | mengubah data akademik, melihat berkas mahasiswa lain |
| Dosen Pembimbing | dosen yang ditunjuk Kaprodi | memvalidasi logbook dan laporan, mencatat bimbingan, memberi nilai komponen akademik, membuka kasus | menyetujui eligibilitas atau penempatan |
| Kaprodi | ketua program studi | merancang pemetaan SKS dan mata kuliah, memvalidasi eligibilitas akademik, menyetujui kesesuaian CPL di LA, menunjuk pembimbing, menetapkan nilai akhir | menetapkan penempatan, memutus gate |
| Dekan | dekan fakultas | melihat dashboard fakultas, memberi catatan pada desain program dan paket gate | tidak punya tombol persetujuan (peran Terlibat) |
| PIC Mitra | admin di organisasi mitra | mengelola profil dan lowongan atau proyek, menerima atau menolak kandidat, menandatangani LA | melihat nilai akademik |
| Mentor Mitra | pembimbing lapangan | mengonfirmasi logbook, mengisi progress report, memberi penilaian kinerja | melihat data mahasiswa di luar bimbingannya |
| Staf Biro Layanan Immersion | staf biro | memverifikasi kelengkapan berkas, menjalankan matching, menjadwalkan kunjungan, memantau, menangani intervensi tingkat 1, menyusun rekap | menetapkan nilai, memutus gate |
| Kepala Biro Layanan Immersion | kepala biro | menetapkan penempatan, mengajukan paket gate, menutup kasus, mengelola Aturan Skema bersama Prodi | mengubah nilai yang sudah ditetapkan Kaprodi |
| Biro Kerja Sama | staf biro | onboarding mitra, mengelola MoU/PKS dan masa berlakunya | menetapkan penempatan |
| Wakil Rektor Akademik | WR Akademik | meninjau dan merekomendasikan keputusan gate, mengesahkan desain akademik program | mengubah data berkas |
| Rektor | rektor | menetapkan keputusan gate dengan tanda tangan elektronik | mengubah data berkas |
| BAA | Biro Administrasi Akademik | memasang KRS paket Immersion, menerima rekognisi dan memposting nilai ke SIAKAD, menerbitkan transkrip | mengubah nilai |
| Biro Keuangan | staf keuangan | menerbitkan tagihan atau status biaya, mengonfirmasi pelunasan, mengelola pembayaran ke mitra bila ada | mengubah status akademik |
| Biro Kemahasiswaan | staf kemahasiswaan | menangani kasus nonakademik, mencatat pendampingan dan rekam jejak perilaku | menutup kasus akademik |
| LPM | Lembaga Penjaminan Mutu | membaca semua data dan jejak audit, mengisi evaluasi PPEPP | mengubah data operasional |
| Biro IT | admin sistem | mengelola akun, peran, integrasi, dan cadangan data | mengubah data bisnis (setiap akses tercatat) |

Satu orang boleh memegang lebih dari satu peran (misalnya Kaprodi yang juga Dosen Pembimbing). Aplikasi mencegah orang yang sama mengajukan dan menyetujui item yang sama.

## Peta modul per tahap

Aplikasi terdiri dari 13 modul. Setiap tahap di slide dilayani tepat satu modul utama, dan setiap modul punya satu unit pemilik yang bertanggung jawab atas isi dan konfigurasinya.

| Kode | Modul | Tahap | Pemilik modul | Fitur rinci | Output yang dipakai tahap berikutnya |
| --- | --- | --- | --- | --- | --- |
| M0 | Fondasi | semua | Biro IT | SSO dan akun mitra, peran dan cakupan, Inbox tugas, mesin notifikasi, penyimpanan dokumen, tanda tangan elektronik, jejak audit, master data (prodi, periode, kalender) | layanan dasar untuk semua modul |
| M1 | Kurikulum dan Kebijakan | 1 Strategic Input | Prodi (isi), Biro Immersion (koordinasi) | daftar CPL per prodi, pemetaan 40 SKS ke mata kuliah, dokumen kebijakan akademik, rekap kapasitas mitra dari M3, arah pengembangan program | katalog CPL dan mata kuliah yang bisa dikonversi |
| M2 | Desain Program dan Aturan Skema | 2 Program Design | Biro Immersion | membuat Program per skema per periode, kuota, Aturan Skema (syarat, dokumen, templat LA, jenis laporan, rubrik, bobot), standar operasional, capacity planning dari kuota mitra | Program berstatus Siap Gate |
| M3 | Mitra dan Kerja Sama | lintas tahap 1, 4, 8 | Biro Kerja Sama | registrasi dan verifikasi mitra, MoU/PKS dan tanggal kedaluwarsa, lowongan atau proyek per skema dan kuota, titik absen (koordinat dan radius), akun PIC dan mentor, riwayat penilaian mitra | daftar tempat aktif untuk matching |
| M4 | Pendaftaran dan Kesiapan | 3 Student Readiness | Biro Immersion | halaman sosialisasi dan jadwal, profil mahasiswa (data SIAKAD terkunci + minat, CV, portofolio), pilih satu skema, cek eligibilitas otomatis dari Aturan Skema, verifikasi kelengkapan, validasi akademik Kaprodi, catatan Kemahasiswaan | Berkas berstatus Eligible |
| M5 | Matching dan Penempatan | 4 Matching & Placement | Biro Immersion | preferensi mahasiswa (maks. 3 pilihan), rekomendasi kecocokan minat-proyek-CPL, shortlist ke mitra, wawancara dan keputusan mitra, penetapan penempatan, LA digital tiga pihak, KRS paket oleh BAA, status biaya dari Keuangan | Berkas berstatus LA Ditandatangani |
| M6 | Pelaksanaan | 5 Immersion Execution | Biro Immersion | kalender kegiatan, logbook mingguan, presensi foto berlokasi, laporan sesuai skema, unggah luaran, catatan bimbingan, pengumuman per program | logbook dan laporan tervalidasi |
| M7 | Monitoring dan Intervensi | 6 Monitoring & Intervention | Biro Immersion | jadwal dan berita acara kunjungan, progress report mitra, peringatan dini otomatis (logbook telat, nilai formatif rendah, presensi), tiket kasus dengan satu penanggung jawab, evaluasi formatif | Berkas berstatus Pelaksanaan Selesai |
| M8 | Asesmen dan Rekognisi | 7 Assessment & Recognition | Prodi | penilaian per semester (pembimbing, mentor, Kaprodi), ujian akhir tahunan, kalkulasi nilai dengan bobot skema, konversi ke mata kuliah 40 SKS, pengiriman ke BAA dan SIAKAD | nilai terposting di SIAKAD |
| M9 | Outcome dan Peningkatan | 8 Outcome & Improvement | Biro Immersion | survei kepuasan mahasiswa dan mitra, ketercapaian CPL, tracer study, evaluasi PPEPP oleh LPM, daftar tindakan perbaikan yang masuk ke M1 dan M2 periode berikutnya | rekomendasi perbaikan |
| M10 | Gate dan Keputusan Pimpinan | 4 gate | Biro Immersion (pengaju) | paket gate otomatis dari data berkas, catatan Dekan, tinjauan WR Akademik, penetapan Rektor, SK digital, kunci data setelah keputusan | SK gate dan perpindahan status massal |
| M11 | Keuangan | 4, 5, 7 | Biro Keuangan | komponen biaya per program, tagihan, status lunas dari sistem keuangan, pembayaran ke mitra bila ada, penyelesaian administrasi sebelum rekognisi | status keuangan per berkas |
| M12 | Dashboard dan Laporan | semua | Biro Immersion (Biro IT untuk data) | dashboard per peran, laporan periode, ekspor untuk akreditasi dan PPEPP | bahan keputusan pimpinan |

Continuous improvement loop di slide berjalan lewat M9: setiap rekomendasi perbaikan menjadi tugas di Inbox pemilik M1 atau M2 dengan tenggat sebelum periode berikutnya dibuka.

### Rincian M6: presensi foto berlokasi

Mahasiswa absen masuk dan pulang dengan **foto yang diambil langsung dari kamera di aplikasi**. Saat foto diambil, aplikasi mencatat koordinat GPS, akurasi, dan waktu server, lalu membandingkannya dengan titik absen di tempat magang. Unggah foto dari galeri sengaja tidak disediakan: data lokasi (EXIF) di foto galeri mudah diedit atau terhapus, dan dua cara absen berarti jalur ganda.

| Bagian | Cara kerja |
| --- | --- |
| Titik absen | PIC Mitra menandai satu atau lebih titik di peta (koordinat + radius, usulan awal 100 m) saat membuat lowongan. Staf Biro Immersion memverifikasi sebelum lowongan dipublikasikan. Skema dengan lokasi berpindah (misalnya Research & Outreach di beberapa desa) boleh punya beberapa titik. |
| Jadwal | hari dan jam kerja mengikuti Learning Agreement; tombol absen hanya aktif di rentang jam itu |
| Absen masuk dan pulang | mahasiswa menekan Absen, kamera depan terbuka, foto diambil, lalu aplikasi mengirim foto + koordinat + akurasi + waktu server. Jam di HP tidak dipakai. |
| Hasil otomatis | **Sesuai titik** bila di dalam radius dan akurasi GPS cukup; **Di luar titik** bila di luar radius atau GPS lemah. Absen tetap tercatat, tidak ditolak, supaya mahasiswa tidak mencari jalan lain. |
| Verifikasi | absen Di luar titik masuk Inbox Mentor Mitra untuk dikonfirmasi atau ditolak dengan alasan, tenggat 3 hari kerja. Absen Sesuai titik tidak perlu dikonfirmasi satu per satu. |
| Kerja di luar lokasi | kunjungan klien, kerja jarak jauh, atau tugas lapangan diajukan mahasiswa sebagai **Izin Lokasi Lain** sebelum hari itu, diputuskan Mentor Mitra. Absen hari itu lalu dibandingkan dengan lokasi di izin. |
| Sakit atau izin | diajukan lewat tombol Izin dengan bukti, diputuskan Mentor Mitra. Tidak ada absen susulan lewat jalur lain. |
| Tampilan | mahasiswa melihat kalender kehadiran; mentor dan dosen pembimbing melihat peta titik absen dan foto per hari; Biro melihat persentase kehadiran per program |
| Hubungan ke tahap lain | persentase kehadiran tervalidasi menjadi syarat minimum skema untuk Gate Completion dan bisa menjadi komponen nilai bila rubrik skema menghendaki. Kehadiran di bawah ambang memicu peringatan dini (M7). |

**Data baru:** entitas *Titik Absen* (lowongan, nama, koordinat, radius) dan *Presensi* (berkas, tanggal, jenis masuk/pulang, foto, koordinat, akurasi, waktu server, hasil, konfirmasi mentor, alasan). Sumber kebenarannya M6, dan kolomnya tidak bisa diubah setelah terkirim.

**Batas yang perlu disadari:** GPS di dalam gedung bisa meleset puluhan meter, dan aplikasi lokasi palsu di HP tidak selalu terdeteksi dari aplikasi web. Karena itu foto wajah + waktu server + konfirmasi mentor dipakai bersama, bukan lokasi saja. Bila nanti dibangun aplikasi Android, deteksi lokasi palsu bisa diperketat.

**Privasi (UU 27/2022 tentang Pelindungan Data Pribadi):** lokasi hanya diambil saat tombol absen ditekan, tidak dilacak terus-menerus. Mahasiswa memberi persetujuan saat menandatangani LA. Foto presensi hanya bisa dilihat mentor, dosen pembimbing, dan Biro Immersion, dan dihapus otomatis setelah masa simpan yang ditetapkan (usulan: 1 tahun setelah rekognisi).

## State machine tiap entitas

Berkas Immersion hanya punya satu urutan status. Setiap tombol hanya muncul untuk peran yang berhak memindahkan status pada titik itu, sehingga tidak ada dua orang yang bisa memindahkan berkas yang sama ke arah berbeda.

Diagram state machine Berkas Immersion (versi teks):

```
Tahap 3   draf -> diajukan -> terverifikasi -> eligible
          (diajukan/terverifikasi -> draf bila "dikembalikan untuk revisi")
          [Gate Eligibility, diputuskan pimpinan]
Tahap 4   matching -> diterima_mitra -> ditempatkan -> la_lengkap
          [Gate Placement, diputuskan pimpinan]
Tahap 5-6 berjalan <-> intervensi ; berjalan -> selesai (syarat skema terpenuhi)
          [Gate Completion, diputuskan pimpinan]
Tahap 7-8 dinilai -> direkognisi (posting BAA ke SIAKAD) -> ditutup (survei, tracer)

Status akhir lain (Tahap 3 sampai 6): tidak_lolos, kedaluwarsa, mengundurkan_diri, dibatalkan
Gate Program Readiness berlaku untuk Program, bukan Berkas.
```

Revisi selalu kembali ke Draf dan masuk lagi lewat urutan yang sama. Intervensi adalah satu-satunya putaran di tengah pelaksanaan: berkas kembali ke Berjalan setelah kasus ditutup.

**Pindah tempat magang** tidak punya jalur khusus. Bila penempatan gagal, penanggung jawab kasus menutup penempatan lama, berkas kembali ke status Matching, lalu melewati Ditempatkan, LA Lengkap, dan Gate Placement susulan seperti berkas lain.

### Entitas lain

| Entitas | Urutan status | Cabang yang diizinkan |
| --- | --- | --- |
| Program | Draf → Ditinjau Prodi → Siap Gate → Dibuka → Pendaftaran Ditutup → Berjalan → Selesai → Dievaluasi | Tidak Dibuka (gagal Gate Program Readiness) |
| Mitra | Diundang → Mengisi Profil → Diverifikasi BKS → Aktif | Nonaktif (PKS kedaluwarsa, otomatis) |
| PKS/MoU | Draf → Ditandatangani → Berlaku → Kedaluwarsa | Diperpanjang (versi baru, alur yang sama) |
| Lowongan atau Proyek | Draf → Diajukan → Dipublikasikan → Penuh → Ditutup | Dikembalikan ke Draf |
| Learning Agreement | Draf (otomatis dari penempatan) → TTD Mahasiswa → TTD Mitra → TTD Kaprodi = Berlaku | Amandemen: versi baru lewat urutan tanda tangan yang sama, versi lama diarsip |
| Logbook | Belum Diisi → Diisi → Dikonfirmasi Mentor → Divalidasi Pembimbing | Dikembalikan ke Diisi; Terlambat (penanda, bukan status) |
| Laporan | Belum Diunggah → Diunggah → Diperiksa Mentor → Diterima Pembimbing | Dikembalikan ke Diunggah |
| Kasus | Dibuka → Ditriase (penanggung jawab ditetapkan) → Ditangani → Selesai → Ditutup | Eskalasi ke atasan penanggung jawab, kasus tetap satu |
| Penilaian | Dibuka → Komponen Terisi → Ditetapkan Kaprodi → Terposting | Koreksi Nilai: diajukan Kaprodi, diputus BAA |
| Paket Gate | Disusun (otomatis) → Diajukan → Direkomendasikan WR Akademik → Ditetapkan Rektor (SK terbit) | Dikembalikan ke Biro dengan catatan |
| Tindakan Perbaikan | Dibuka → Dikerjakan → Diverifikasi LPM → Selesai | Ditunda ke periode berikutnya dengan alasan |

## Workflow persetujuan dan 4 gate

Setiap persetujuan berjalan berurutan dalam satu rantai: pengaju, pemeriksa, satu pemutus. Tidak ada persetujuan paralel dan tidak ada dua orang yang menyetujui hal yang sama. Hasil tiap langkah hanya tiga: **Setujui**, **Kembalikan untuk revisi** (wajib alasan, kembali ke pengaju), atau **Tolak** (wajib alasan, berkas berakhir).

### Rantai persetujuan harian

| Item | Diajukan oleh | Diperiksa oleh | Diputuskan oleh | Tenggat usulan |
| --- | --- | --- | --- | --- |
| Pemetaan CPL dan 40 SKS | Kaprodi | Biro Immersion (kelengkapan) | WR Akademik (pengesahan desain akademik) | 10 hari kerja |
| Program dan Aturan Skema | Biro Immersion | Kaprodi terkait (catatan) | masuk Gate Program Readiness | sesuai jadwal gate |
| Registrasi mitra dan PKS | PIC Mitra | Staf Biro Kerja Sama | Kepala Biro Kerja Sama | 10 hari kerja |
| Pendaftaran mahasiswa | Mahasiswa | Staf Biro Immersion (kelengkapan dan cek otomatis) | Kaprodi (validasi akademik) | 5 hari kerja |
| Penerimaan kandidat | Biro Immersion (shortlist) | Mentor Mitra (wawancara) | PIC Mitra | 7 hari kerja |
| Penetapan penempatan | Staf Biro Immersion | Kaprodi (kesesuaian CPL) | Kepala Biro Immersion | 3 hari kerja |
| Learning Agreement | sistem (dari penempatan) | mahasiswa, PIC Mitra, Kaprodi menandatangani berurutan | Kaprodi (tanda tangan terakhir) | 5 hari kerja |
| Logbook mingguan | Mahasiswa | Mentor Mitra (konfirmasi kegiatan) | Dosen Pembimbing (validasi akademik) | 7 hari |
| Laporan berkala | Mahasiswa | Mentor Mitra | Dosen Pembimbing | 7 hari |
| Kasus atau intervensi | siapa pun yang terlibat | Staf Biro Immersion (triase) | satu penanggung jawab menurut jenis kasus (lihat RACI) | 2 hari kerja untuk respons awal |
| Nilai semester dan nilai akhir | Dosen Pembimbing dan Mentor (komponen) | sistem (kelengkapan dan bobot) | Kaprodi | 10 hari kerja |
| Rekognisi 40 SKS | Kaprodi (dari nilai final) | Keuangan (status lunas, otomatis) | BAA (posting ke SIAKAD) | 5 hari kerja |

Tenggat di atas adalah usulan awal yang perlu disepakati unit masing-masing.

### Empat gate

Gate berlaku untuk satu periode sekaligus. Biro Immersion menekan **Ajukan Paket Gate**; aplikasi menyusun paketnya otomatis dari data, jadi tidak ada laporan yang diketik terpisah. Dekan memberi catatan (tanpa tombol setuju), WR Akademik meninjau dan merekomendasikan, Rektor menetapkan dengan tanda tangan elektronik. Setelah ditetapkan, status semua berkas dalam paket berpindah sekaligus dan data yang diputuskan dikunci.

| Gate | Letak | Isi paket otomatis | Kriteria lolos | Jika tidak lolos |
| --- | --- | --- | --- | --- |
| Program Readiness | setelah Tahap 2 | daftar Program per skema, Aturan Skema, kuota vs kapasitas mitra, pemetaan SKS yang sudah disahkan, status PKS mitra | setiap Program punya pemetaan 40 SKS sah, rubrik lengkap, kuota mitra dengan PKS aktif minimal sama dengan target peserta | Program yang gagal tidak dibuka; Program lain tetap jalan |
| Eligibility | setelah Tahap 3 | daftar berkas Eligible, Tidak Eligible, dan alasannya, sebaran per skema dan prodi | semua berkas di daftar Eligible sudah divalidasi Kaprodi dan lolos cek otomatis | nama yang dicoret pimpinan berpindah ke Tidak Lolos dengan alasan tercatat |
| Placement | setelah Tahap 4 | daftar penempatan, LA tertandatangani, KRS paket, status biaya | setiap berkas punya LA lengkap tiga tanda tangan, KRS terpasang, status biaya jelas | berkas tanpa LA lengkap tetap di Tahap 4 dan masuk paket susulan |
| Completion | setelah Tahap 6 | daftar berkas Pelaksanaan Selesai, kelengkapan logbook dan laporan, kasus terbuka | tidak ada kasus terbuka, logbook dan laporan wajib tervalidasi, jam atau milestone minimum skema terpenuhi | berkas tetap di Tahap 6 dengan tugas perbaikan |

**Paket susulan.** Bila beberapa berkas belum siap saat gate utama, Biro mengajukan paket susulan berisi nama-nama tersebut lewat tombol yang sama. Ini tetap satu jalur karena isinya disusun dari kriteria yang sama dan diputuskan oleh pemutus yang sama.

**Pertanyaan terbuka:** apakah Rektor ingin menetapkan keempat gate, atau mendelegasikan Gate Eligibility dan Placement kepada WR Akademik? Delegasi mempercepat proses tanpa menambah jalur, karena pemutusnya tetap satu orang per gate.

## Matriks RACI satu pemilik

Setiap baris punya tepat satu **A**, dan hanya pemegang A yang melihat tombol keputusan untuk aktivitas itu. R = mengerjakan, A = memutuskan dan bertanggung jawab, C = dimintai masukan di aplikasi, I = menerima notifikasi. Sel kosong berarti tidak terlibat.

| Aktivitas | Biro Immersion | Prodi | Mitra | Biro Kerja Sama | WR Akademik | Rektor | BAA | Keuangan | Kemahasiswaan | Mahasiswa | Dekan |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1. Pemetaan CPL dan 40 SKS | C | R |  |  | A |  | I |  |  |  | C |
| 1. Rekap kapasitas mitra | A |  | C | R |  |  |  |  |  |  |  |
| 2. Desain Program dan Aturan Skema | A | R | C | C | I |  |  | C |  |  | C |
| Gate Program Readiness | R | C |  |  | R | A | I | I |  |  | C |
| Onboarding mitra dan PKS | I |  | R | A |  |  |  |  |  |  |  |
| Lowongan atau proyek mitra | C |  | A | I |  |  |  |  |  |  |  |
| 3. Sosialisasi dan pendaftaran | A | I |  |  |  |  |  |  | C | R | I |
| 3. Validasi akademik eligibilitas | R | A |  |  |  |  | C |  | C | I |  |
| Gate Eligibility | R | C |  |  | R | A | I |  |  | I | C |
| 4. Seleksi kandidat oleh mitra | R |  | A |  |  |  |  |  |  | I |  |
| 4. Penetapan penempatan | A | C | C |  |  |  |  |  |  | I | I |
| 4. Learning Agreement | R | A | R |  |  |  |  |  |  | R |  |
| 4. KRS paket Immersion | I | C |  |  |  |  | A |  |  | I |  |
| 4. Tagihan dan status biaya | I |  |  |  |  |  |  | A |  | R |  |
| Gate Placement | R | C |  |  | R | A | I | I |  | I | C |
| 5. Logbook dan laporan | I | A | R |  |  |  |  |  |  | R |  |
| 5. Pendampingan mahasiswa | A | R | R |  |  |  |  |  | C |  |  |
| 6. Kunjungan dan monitoring | A | R | C |  |  |  |  |  |  | I | I |
| 6. Kasus akademik | R | A | C |  |  |  |  |  | I | I | I |
| 6. Kasus nonakademik | R | I | C |  |  |  |  |  | A | I | I |
| 6. Kasus hubungan mitra | R | I | C | A |  |  |  |  |  | I |  |
| Gate Completion | R | C |  |  | R | A | I | I |  | I | C |
| 7. Nilai komponen dan nilai akhir | I | A | R |  |  |  | I |  |  | I |  |
| 7. Rekognisi 40 SKS di SIAKAD | I | R |  |  |  |  | A | C |  | I |  |
| 8. Survei, tracer, ketercapaian CPL | A | R | R | C | I |  |  |  |  | R | I |
| 8. Evaluasi PPEPP | R | R |  |  | I | I |  |  |  |  | I |
| 8. Tindakan perbaikan periode berikutnya | A | R |  | C | I |  |  |  |  |  | I |

Catatan: pada Evaluasi PPEPP, A dipegang **LPM** (tidak ditulis sebagai kolom karena hanya muncul di baris ini). Biro IT berperan R untuk seluruh integrasi dan tidak memegang A pada aktivitas bisnis mana pun. Di keempat gate WR Akademik ditulis R karena meninjau dan merekomendasikan, sedangkan Rektor memegang A karena menetapkan; bila delegasi disepakati, A pindah ke WR Akademik dan kolom Rektor menjadi I.

## Data model

Pusat data model adalah **Berkas Immersion**: satu baris per mahasiswa per periode, dan semua entitas operasional menggantung padanya. Kolom "Sumber kebenaran" menunjukkan satu-satunya tempat data itu boleh diubah.

| Entitas | Field kunci | Relasi | Sumber kebenaran |
| --- | --- | --- | --- |
| Mahasiswa | NIM, nama, prodi, semester, IPK, SKS lulus, status aktif | punya banyak Berkas | SIAKAD (dibaca, tidak diedit) |
| Pegawai dan dosen | NIP/NIDN, nama, unit, jabatan | memegang Peran | sistem kepegawaian atau SSO |
| Peran Pengguna | pengguna, peran, cakupan (prodi, fakultas, mitra), masa berlaku | milik Pengguna | M0, diatur Biro IT |
| Prodi dan CPL | kode prodi, daftar CPL, deskripsi | punya banyak Pemetaan SKS | M1, diisi Kaprodi |
| Pemetaan SKS | prodi, skema, mata kuliah, SKS, CPL yang dicapai, versi | total 40 SKS per prodi per skema | M1 |
| Periode | nama, tanggal buka dan tutup tiap tahap, status | punya banyak Program dan Gate | M2 |
| Skema | 4 jenis tetap | punya banyak Aturan Skema | master data |
| Aturan Skema | skema, periode, syarat eligibilitas, dokumen wajib, templat LA, jenis laporan dan frekuensi, rubrik dan bobot, versi | dikunci saat Gate Program Readiness | M2 |
| Program | periode, skema, kuota, aturan yang dipakai, status | punya banyak Lowongan dan Berkas | M2 |
| Mitra | nama, jenis (industri, lembaga riset, desa, inkubator), kontak, status verifikasi, skor evaluasi | punya PKS, Lowongan, Pengguna Mitra | M3 |
| PKS/MoU | mitra, nomor, ruang lingkup, tanggal mulai dan berakhir, dokumen | wajib aktif untuk setiap Lowongan | M3 |
| Lowongan atau Proyek | mitra, program, deskripsi, kompetensi, kuota, lokasi, mentor | menerima banyak Penempatan | M3, diisi PIC Mitra |
| **Berkas Immersion** | mahasiswa, periode, program (skema), status, tahap, dosen pembimbing, tanggal-tanggal status | inti, satu per mahasiswa per periode | M4 sampai M8 |
| Dokumen Berkas | berkas, jenis dokumen, berkas unggahan, status verifikasi, versi | milik Berkas | M4 |
| Hasil Eligibilitas | berkas, tiap syarat, lolos atau tidak, nilai yang dibaca, waktu cek | milik Berkas | dihitung sistem dari SIAKAD dan Aturan Skema |
| Preferensi | berkas, lowongan, urutan 1 sampai 3 | milik Berkas | M5 |
| Penempatan | berkas, lowongan, mentor, tanggal mulai dan selesai, status | satu aktif per Berkas | M5 |
| Learning Agreement | penempatan, isi proyek, CPL, mata kuliah konversi, tiga tanda tangan, versi | satu per Penempatan | M5 |
| Logbook | berkas, minggu ke-, kegiatan, jam, bukti, konfirmasi mentor, validasi pembimbing | banyak per Berkas | M6 |
| Laporan | berkas, jenis (menurut skema), periode, dokumen, status | banyak per Berkas | M6 |
| Kunjungan | berkas atau mitra, tanggal, petugas, berita acara | banyak per Berkas | M7 |
| Kasus | berkas, jenis (akademik, nonakademik, mitra), tingkat, penanggung jawab, status, tindakan | banyak per Berkas | M7 |
| Penilaian | berkas, semester, komponen, penilai, skor, bobot | banyak per Berkas | M8 |
| Rekognisi | berkas, mata kuliah, SKS, nilai huruf, status posting SIAKAD | satu set per Berkas | M8, diposting BAA |
| Tagihan | berkas, komponen, jumlah, status lunas | banyak per Berkas | sistem keuangan (dibaca) |
| Paket Gate | periode, jenis gate, daftar berkas atau program, catatan, rekomendasi WR, keputusan Rektor, nomor SK | satu per gate per periode (plus susulan) | M10 |
| Survei dan Tracer | responden, jenis, jawaban, waktu | per Berkas atau per Mitra | M9 |
| Tindakan Perbaikan | temuan, sumber (survei, PPEPP), pemilik, tenggat, status | menyasar M1 atau M2 periode berikutnya | M9 |
| Jejak Audit | siapa, kapan, entitas, nilai lama dan baru, alasan | semua entitas | otomatis, tidak bisa dihapus |

**Aturan integritas yang menutup jalur ganda:** satu mahasiswa hanya boleh punya satu Berkas aktif per periode; satu Berkas hanya boleh punya satu Penempatan aktif; Lowongan tidak bisa dibuat bila PKS mitranya tidak aktif; nilai tidak bisa diubah setelah diposting kecuali lewat Koreksi Nilai yang diajukan Kaprodi dan diputus BAA.

## Integrasi SIAKAD, keuangan, dan SSO

Aturannya sederhana: setiap data hanya mengalir satu arah dari sistem asalnya, dan setiap integrasi punya satu pemilik di sisi unit. Bila sistem lain belum menyediakan API, Biro IT menyediakan impor file terjadwal sebagai jembatan sementara, tetap satu arah.

| Sistem | Arah | Data | Kapan | Pemilik di unit |
| --- | --- | --- | --- | --- |
| SSO kampus | masuk | identitas login mahasiswa dan pegawai | setiap login | Biro IT |
| SIAKAD | masuk | profil mahasiswa, IPK, SKS lulus, status aktif, riwayat mata kuliah | saat pendaftaran, saat cek eligibilitas, dan sinkron harian | BAA |
| SIAKAD | masuk | daftar mata kuliah dan kurikulum prodi | saat Kaprodi menyusun pemetaan SKS | BAA |
| SIAKAD | keluar | KRS paket Immersion per semester | setelah Gate Placement, dipicu BAA | BAA |
| SIAKAD | keluar | nilai akhir per mata kuliah konversi (40 SKS) | setelah Kaprodi menetapkan nilai, diposting BAA | BAA |
| Sistem kepegawaian | masuk | data dosen, jabatan Kaprodi, Dekan, pimpinan | sinkron harian | Biro SDM atau Biro IT |
| Sistem keuangan | keluar | tagihan program per mahasiswa | setelah penempatan ditetapkan | Biro Keuangan |
| Sistem keuangan | masuk | status pembayaran | sinkron harian | Biro Keuangan |
| Tanda tangan elektronik | dua arah | LA, SK gate, berita acara | saat dokumen ditandatangani | Biro IT |
| Email dan WhatsApp | keluar | notifikasi saja, setiap pesan berisi tautan ke aplikasi | setiap kejadian | Biro IT |
| Gudang data atau BI kampus | keluar | data agregat untuk dashboard pimpinan dan akreditasi | harian | Biro IT |

Yang sengaja tidak ada: tidak ada impor nilai dari spreadsheet, tidak ada input data akademik manual, dan tidak ada balasan email yang dianggap persetujuan. **Pertanyaan terbuka:** sistem SIAKAD dan keuangan apa yang dipakai UPITRA saat ini, dan apakah keduanya sudah punya API?

## Notifikasi dan SLA

Notifikasi hanya memberi tahu dan selalu menautkan ke tugas di Inbox; tindakan tidak pernah dilakukan dari email atau WhatsApp. Bila tenggat lewat, eskalasi naik satu tingkat ke atasan langsung pemilik tugas, bukan ke unit lain, sehingga tanggung jawab tidak berpindah.

| Kejadian | Penerima | Kanal | Tenggat | Eskalasi bila lewat |
| --- | --- | --- | --- | --- |
| Periode dan Program dibuka | mahasiswa prodi terkait | aplikasi, email | - | - |
| Berkas diajukan | Staf Biro Immersion | Inbox | 3 hari kerja | Kepala Biro Immersion |
| Berkas lolos verifikasi | Kaprodi | Inbox, email | 5 hari kerja | Dekan (informasi) dan Kepala Biro Immersion |
| Berkas dikembalikan untuk revisi | Mahasiswa | Inbox, email, WhatsApp | 5 hari kerja | berkas otomatis berstatus Kedaluwarsa |
| Shortlist dikirim ke mitra | PIC Mitra | email | 7 hari kerja | Biro Kerja Sama menghubungi mitra |
| Penempatan ditetapkan, LA siap | Mahasiswa, PIC Mitra, Kaprodi | Inbox, email | 5 hari kerja | Kepala Biro Immersion |
| Paket gate diajukan | Dekan, WR Akademik, Rektor | Inbox, email | sesuai jadwal gate | Kepala Biro Immersion mengingatkan langsung |
| Keputusan gate ditetapkan | semua pihak dalam paket | aplikasi, email | - | - |
| Logbook mingguan belum diisi | Mahasiswa | WhatsApp, aplikasi | Senin pukul 12.00 | peringatan dini ke Dosen Pembimbing |
| Logbook menunggu konfirmasi | Mentor Mitra | email | 7 hari | Staf Biro Immersion |
| Logbook menunggu validasi | Dosen Pembimbing | Inbox | 7 hari | Kaprodi |
| Peringatan dini (2 logbook telat, nilai formatif rendah, presensi kurang) | Dosen Pembimbing, Staf Biro Immersion | Inbox | 2 hari kerja | Kepala Biro Immersion |
| Kasus dibuka | penanggung jawab kasus | Inbox, email | respons 2 hari kerja | atasan penanggung jawab |
| Penilaian dibuka | Dosen Pembimbing, Mentor Mitra | Inbox, email | 10 hari kerja | Kaprodi |
| Nilai ditetapkan | BAA, Mahasiswa | Inbox | 5 hari kerja (posting) | Kepala BAA |
| Survei dan tracer | Mahasiswa, Mitra, alumni | email, WhatsApp | 14 hari | pengingat otomatis 2 kali |

Angka tenggat dan batas peringatan dini adalah usulan awal. Semuanya bisa diatur per periode di M2, sehingga perubahan tidak membutuhkan pengembangan ulang.

## Dashboard dan laporan

Setiap peran membuka aplikasi ke satu halaman utama: Inbox di atas, dashboard di bawahnya. Semua angka dihitung dari data operasional yang sama, jadi tidak ada laporan yang disusun ulang secara manual.

| Dashboard | Pengguna | Isi utama |
| --- | --- | --- |
| Berkas Saya | Mahasiswa | posisi berkas di 8 tahap, tugas berikutnya dan tenggatnya, logbook, nilai sementara, SKS yang sudah direkognisi |
| Bimbingan | Dosen Pembimbing, Mentor Mitra | daftar mahasiswa bimbingan, logbook menunggu, peringatan dini, jadwal penilaian |
| Prodi | Kaprodi | corong per tahap untuk prodinya, validasi menunggu, sebaran skema dan mitra, nilai dan ketercapaian CPL |
| Operasional | Biro Layanan Immersion | corong seluruh periode (daftar, eligible, ditempatkan, berjalan, selesai, direkognisi), tugas lewat tenggat per unit, kasus terbuka, kuota vs keterisian per program, kesiapan paket gate |
| Mitra | PIC Mitra, Biro Kerja Sama | kandidat dan peserta, PKS yang akan kedaluwarsa dalam 90 hari, skor evaluasi mitra, kapasitas periode berikutnya |
| Pimpinan | Rektor, WR Akademik, Dekan | ringkasan per gate, peserta per skema dan fakultas, tingkat penyelesaian, rekognisi 40 SKS, kepuasan mitra, hasil tracer |
| Mutu | LPM | ketercapaian CPL, hasil survei, status tindakan perbaikan PPEPP, jejak audit |
| Keuangan | Biro Keuangan | tagihan dan pelunasan per program, berkas tertahan karena administrasi |

**Indikator utama per periode:** jumlah peserta per skema; persentase berkas yang lolos tiap gate; median hari dari pendaftaran ke LA ditandatangani; persentase logbook tepat waktu; jumlah dan lama penyelesaian kasus; persentase peserta yang mendapat rekognisi penuh 40 SKS; kepuasan mitra dan mahasiswa; persentase lulusan yang bekerja atau lanjut studi dalam 6 bulan (tracer).

**Laporan siap unduh:** SK dan lampiran tiap gate, rekap periode untuk pimpinan, data pendukung akreditasi dan IKU, laporan PPEPP, dan daftar mitra beserta kinerjanya.

## Roadmap MVP dan fase

Urutan pembangunan mengikuti urutan pemakaian: setiap modul siap tepat sebelum tahapnya dijalani periode pertama. Selama modul belum ada, prosesnya **belum dibuka**, bukan dijalankan sementara di spreadsheet, supaya tidak lahir jalur kedua yang nanti sulit dihapus.

Roadmap (versi teks, estimasi usulan per bulan sejak proyek dimulai):

| Fase | Bulan | Isi | Lolos bila |
| --- | --- | --- | --- |
| 0 Persiapan | 1 | aturan skema, RACI, tenggat disahkan; akses SIAKAD, kepegawaian, keuangan; desain layar diuji | aturan skema tertulis dan akses SIAKAD tersedia |
| 1 MVP (Tahap 2-4) | 2-4 | fondasi (SSO, peran, Inbox, notifikasi email, dokumen, audit); Program dan Aturan Skema, mitra, pendaftaran, eligibilitas; matching, penempatan, LA digital, gate dan SK | uji pakai lolos di Biro dan satu prodi pilot |
| 2 Pelaksanaan | 5-6 | KRS paket, status biaya; logbook, laporan, presensi, kunjungan, progress report, peringatan dini; kasus, WhatsApp, dashboard Biro | siap sebelum peserta mulai di lokasi |
| 3 Asesmen | 7-9 | penilaian per semester; konversi 40 SKS, posting ke SIAKAD, koreksi nilai; rekap rekognisi | uji posting nilai ke SIAKAD lolos |
| 4 Peningkatan | 10-12 | kurikulum dan CPL penuh; survei, tracer, PPEPP; dashboard pimpinan dan mutu | - |

Tahap 1 di MVP cukup berupa pemetaan 40 SKS yang diisi Kaprodi di modul Program; modul kurikulum penuh datang di Fase 4. Durasi tiap fase adalah estimasi kasar untuk tim kecil dan perlu dicocokkan dengan tanggal mulai periode pertama.

### Pertanyaan terbuka untuk diputuskan

- [ ] Apakah Rektor menetapkan keempat gate, atau Gate Eligibility dan Placement didelegasikan ke WR Akademik?
- [x] Sistem SIAKAD dan keuangan apa yang dipakai, dan apakah sudah punya API?
- [ ] Kapan periode Immersion pertama dimulai? Tanggal ini menentukan batas Fase 1.
- [ ] Apa syarat eligibilitas, dokumen wajib, jenis laporan, dan bobot nilai resmi untuk tiap skema?
- [x] Apakah ada biaya program yang ditagihkan ke mahasiswa atau dibayarkan ke mitra?
- [ ] Dibangun sendiri oleh Biro IT, oleh vendor, atau di atas platform yang sudah dimiliki kampus?

## Perbandingan dengan website Immersion yang ada

Website di folder `D:\NEW WEBSITE\Website Biro IT\Immersion` (React + Vite, backend Rust, data JSON atau PostgreSQL) sudah mencakup kedelapan tahap sebagai menu, dan menunya sudah dikonsolidasi menjadi 4 siklus dengan URL lama dialihkan. Kekurangan utamanya ada di bawah layar: hanya ada 4 peran, status bisa diisi bebas tanpa urutan, dan beberapa persetujuan unit lain dicentang oleh admin. Akibatnya prinsip satu pemilik dan satu alur belum ditegakkan oleh sistem. Dicek pada 17 November 2026 dari kode sumber, tanpa menjalankan aplikasinya.

### Per area

| Area di spesifikasi | Kondisi di website sekarang | Status |
| --- | --- | --- |
| Struktur menu per tahap | menu 4 siklus (Perencanaan, Seleksi & Penempatan, Pelaksanaan, Evaluasi & Mutu), URL lama dialihkan di `App.tsx` | Sudah |
| Keamanan dasar | login dengan hash Argon2, sesi 8 jam, pembatasan login, jejak audit setiap perubahan | Sudah |
| Peran dan hak akses | hanya Admin, Koordinator, Dosen, Mahasiswa. Belum ada Kaprodi, PIC/Mentor Mitra, BAA, Keuangan, Kemahasiswaan, WR Akademik, Rektor, LPM | Sebagian |
| Periode, Program, Aturan Skema | 4 skema dengan kuota dan bobot nilai (`SkemaDesign`). Belum ada entitas Periode, syarat eligibilitas per skema, dokumen wajib, dan templat LA per skema | Sebagian |
| Berkas Immersion dan state machine | data tersebar di `PengajuanMagang` dengan beberapa kolom status teks (`status`, `status_readiness`, `validasi_prodi`, `status_matching`, `status_learning_agreement`). Server menerima nilai status apa pun tanpa memeriksa urutan | Belum |
| Eligibilitas dari SIAKAD | IPK diisi mahasiswa sendiri saat mendaftar (bila kosong dianggap 3,50 di server dan 3,8 di layar), lalu dipakai menghitung skor kesiapan. SKS disimpan di master lokal | Belum |
| Matching dan Learning Agreement | ada, tetapi persetujuan Biro Immersion, Prodi (CPL), dan Biro Kerja Sama berupa tiga centang yang semuanya diubah lewat satu endpoint `/placement` oleh Admin atau Koordinator | Sebagian |
| Gate | halaman Decision Gates ada, tetapi keputusan gate tidak mengubah status mahasiswa, tanggal keputusan selalu 2026-10-15 (`main.rs` baris 2044), dan nama pejabat diketik bebas dengan nilai awal nama Rektor | Sebagian |
| Logbook | logbook harian dengan lampiran dan validasi dosen. Belum ada konfirmasi Mentor Mitra | Sebagian |
| Presensi foto berlokasi | belum ada. Koordinat mitra (`lat`, `long`) sudah tersimpan dan bisa menjadi dasar titik absen | Belum |
| Monitoring dan intervensi | monitoring berkala dan kasus intervensi ada, tetapi kasus belum dibedakan per jenis dan penanggung jawab | Sebagian |
| Asesmen dan rekognisi 40 SKS | penilaian, sidang, rekognisi, dan yudisium ada. Belum ada posting nilai ke SIAKAD lewat BAA | Sebagian |
| Outcome dan PPEPP | halaman Outcome & Improvement dengan audit PPEPP ada | Sudah |
| Keuangan | belum ada | Belum |
| Notifikasi | lonceng di aplikasi yang diperbarui tiap 60 detik. Email dan WhatsApp belum ada | Sebagian |

### Jalur ganda yang ditemukan

1. **Logbook bisa diisi dua pihak.** Mahasiswa mengisi di dashboardnya, tetapi Admin dan Koordinator juga bisa membuat logbook atas nama mahasiswa di halaman Logbook Harian (`LogbookHarian.tsx`). Usulan: hanya mahasiswa yang bisa membuat logbook.
2. **Satu orang menyetujui atas nama tiga unit.** Centang persetujuan Biro Immersion, Prodi, dan Biro Kerja Sama dikirim lewat endpoint yang sama oleh admin. Usulan: tiap persetujuan menjadi tombol terpisah yang hanya muncul untuk peran pemiliknya.
3. **Dua kolom perusahaan.** Mahasiswa sudah memilih perusahaan saat mendaftar (`perusahaan_id`), lalu penempatan final disimpan di kolom lain (`perusahaan_final_id`), dan layar menampilkan salah satunya secara bergantian. Usulan: saat mendaftar mahasiswa hanya mengisi preferensi, dan perusahaan baru melekat pada Penempatan.
4. **Data dosen pembimbing tidak dari data plotting.** Di dashboard mahasiswa nama pembimbing ditentukan dari nama perusahaan ("Telkom" atau "BCA") di `MahasiswaDashboard.tsx` baris 343 dan 440, sehingga bisa berbeda dari plotting yang sebenarnya.
5. **Pindah mitra lewat luar aplikasi.** Layar mahasiswa meminta mereka "menghubungi Administrator Biro Immersion". Usulan: tombol pengajuan kasus pindah penempatan, sesuai alur di bagian state machine.
6. **Tidak ada batas satu pengajuan per mahasiswa.** Server tidak menolak pengajuan kedua dari mahasiswa yang sama.
7. **Halaman lama masih ada di kode.** Delapan file halaman lama (antara lain `StudentReadinessPage`, `MatchingPlacementPage`, `SeminarHasil`, `MonevNilaiIndustri`) tidak lagi dipakai menu, tetapi masih memanggil fungsi ubah data. Usulan: dihapus supaya pengembang tidak memperbaiki halaman yang salah.
8. **Tanggal tertulis mati.** Tanggal pengajuan, akun baru, bimbingan, yudisium, dan keputusan gate selalu diisi 2026-10-15 di server.

### Urutan perbaikan yang disarankan

1. Tambah entitas Periode dan jadikan pengajuan sebagai **Berkas Immersion** dengan satu kolom status, berikut daftar perpindahan status yang diizinkan per peran di server.
2. Tambah peran Kaprodi, PIC/Mentor Mitra, BAA, WR Akademik, dan Rektor, lalu pecah tiga centang persetujuan menjadi tombol milik masing-masing peran.
3. Ambil IPK dan SKS dari SIAKAD (atau impor terjadwal dari BAA bila API belum ada), dan hapus isian IPK dari formulir mahasiswa.
4. Hubungkan keputusan gate ke daftar berkas, dengan tanggal dari server dan penanda tangan dari akun yang login.
5. Tutup jalur ganda nomor 1, 3, 4, 5, 6, dan 8 di atas, lalu hapus halaman lama.
6. Tambah presensi foto berlokasi memakai koordinat mitra yang sudah ada, lalu konfirmasi Mentor Mitra di logbook.
