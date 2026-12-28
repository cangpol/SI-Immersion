# Portal Immersion UPITRA

Aplikasi web proses magang Immersion. Aturan proyek: [CLAUDE.md](CLAUDE.md). Spesifikasi: [docs/spesifikasi.md](docs/spesifikasi.md).

## Prasyarat
Rust stable (minimal 1.85), Node 20+, Docker (untuk PostgreSQL dan MinIO).

## Menjalankan secara lokal

```bash
# 1. PostgreSQL 17 + MinIO (compose dev juga menjalankan IdP tiruan dan Mailpit untuk tes)
cp deploy/.env.example deploy/.env        # lalu ganti nilai GANTI_*
docker compose --env-file deploy/.env -f deploy/docker-compose.dev.yml up -d

# 2. Backend (http://localhost:8080)
cp backend/.env.example backend/.env      # samakan kata sandi dengan deploy/.env
# (gunakan 127.0.0.1, bukan localhost, di URL basis data: lihat catatan di backend/.env.example)
cd backend && cargo run

# 3. Frontend (http://localhost:5173), terminal lain
cd frontend && npm ci && npm run dev
```

Buka http://localhost:5173: kartu status menampilkan "Backend sehat". Cek DB: `curl localhost:8080/api/ready`.

## Basis data

Skrip `deploy/initdb/01-roles.sh` membuat dua role saat volume Postgres pertama kali dibuat: `immersion_migrator` (pemilik skema) dan `immersion_app` (dipakai backend; tidak punya UPDATE/DELETE pada `riwayat_status` dan `jejak_audit`). Bila volume sudah ada sebelum skrip ini, hapus dengan `docker compose ... down -v` lalu naikkan lagi.

```bash
cargo install sqlx-cli --version 0.8.6 --no-default-features --features postgres,native-tls   # sekali saja
cd backend
sqlx migrate run --database-url "$MIGRATOR_DATABASE_URL"    # nilai ada di backend/.env
# data contoh (hanya lokal): akun tiap peran, 2 prodi, 2 mitra, 7 mahasiswa (mhs22: 79 SKS, mhs23: 80 SKS)
docker exec -i immersion-dev-postgres-1 sh -c 'psql -U $POSTGRES_USER -d $POSTGRES_DB -v ON_ERROR_STOP=1' < seeds/dev.sql
# tes basis data memakai role migrator (butuh CREATEDB)
DATABASE_URL="$MIGRATOR_DATABASE_URL" cargo test
```

## Fondasi backend

- Semua galat API berformat `{ "kode", "pesan" }` (`error.rs`); handler mengembalikan `GalatApi`, masukan JSON memakai `JsonAman`.
- Handler yang mengubah data wajib memanggil `audit::catat(&mut tx, &konteks, Entri{..})` di dalam transaksi yang sama dengan perubahannya. Request yang mengubah data tanpa catatan audit dilaporkan sebagai ERROR di log.
- Dokumen OpenAPI: `GET /api/docs/openapi.json`. Setelah mengubah endpoint: jalankan backend lalu `npm run gen:api` di `frontend/`.
- Setelah mengubah kueri `sqlx::query!`: `cargo sqlx prepare --database-url "$MIGRATOR_DATABASE_URL" -- --all-targets` dan komit `backend/.sqlx/` (dibutuhkan CI yang berjalan offline).

## Autentikasi dan otorisasi

- Login: SSO kampus (OIDC, `/api/auth/oidc/masuk`), akun mitra (kata sandi Argon2id + OTP email, jeda bertahap per akun + IP; lihat "Kata sandi akun mitra"), dan login pengembangan (`POST /api/auth/dev/masuk {"email": ...}`, hanya `APP_ENV=development`; akun contoh ada di `backend/seeds/dev.sql`).
- Sesi: cookie `sesi` (HttpOnly, Secure, SameSite=Lax, 8 jam) dan cookie `csrf` (terbaca JS). Request selain GET wajib mengirim isi cookie `csrf` sebagai header `X-CSRF-Token`.
- Handler memakai extractor `Pengguna`, lalu `wajib_peran(...)` dan `wajib_dalam_cakupan(...)`. Aturan siapa boleh melihat berkas mana hanya ada di `backend/src/auth/cakupan.rs`.
- Email OTP: dikirim lewat SMTP bila dikonfigurasi. Tanpa SMTP, development menulis kode ke log backend, dan production menjawab 503 pada login mitra (lihat "Email lewat SMTP" di bawah dan RUNBOOK bagian 11).
- Handler yang mengubah data wajib mengisi `peran` pada `audit::Entri` dengan peran yang dipakai untuk aksi itu.

### Batas laju dan jeda login

| Batas per menit (env) | Bawaan | IP di `JARINGAN_KAMPUS` (env) |
| --- | --- | --- |
| Login mitra per akun + IP (`AUTH_RATE_LIMIT_AKUN_PER_MENIT`) | 10 | 10 |
| Rute masuk per IP (`AUTH_RATE_LIMIT_PER_MENIT`) | 120 | 600 (`AUTH_RATE_LIMIT_KAMPUS_PER_MENIT`) |
| Semua API per IP (`RATE_LIMIT_PER_MENIT`) | 600 | 3.000 (`RATE_LIMIT_KAMPUS_PER_MENIT`) |

- `JARINGAN_KAMPUS`: daftar CIDR dipisah koma, berisi alamat IP yang **dilihat server** (biasanya IP publik NAT kampus). Prefiks minimal /8 (IPv4) atau /32 (IPv6). IPv6 dihitung per /64. Satu login mitra memakai 2 permintaan; `/api/auth/keluar` tidak ikut batas rute masuk. Batas laju disimpan di memori, jadi berlaku per instance backend.
- **Jeda bertahap** (`auth/jeda.rs`, tabel `percobaan_masuk`, tidak ada lagi kunci akun untuk semua IP): kesalahan kata sandi atau OTP ke-1 sampai ke-4 tidak ditahan; ke-5 ditahan 1 menit, ke-6 5 menit, ke-7 dan seterusnya 15 menit (429 `percobaan_ditahan` + `Retry-After`). Reset setelah login lengkap atau 24 jam tanpa percobaan. Percobaan dihitung sebelum diperiksa, sehingga tebakan serentak tidak lolos. Email tak terdaftar diperlakukan sama, dan yang disimpan hanya hash email.
- Satu OTP paling banyak ditebak 5 kali (dihitung atomik); satu akun paling banyak menerima **10 OTP login per jam** (429 `otp_terlalu_sering`) dan, terpisah, 10 kode reset per jam.
- **Risiko yang diketahui:** penyerang dengan banyak IP mendapat percobaan baru dari tiap IP. OTP email tetap menahan login dengan tebakan yang benar. Pelindung lintas IP (CAPTCHA) belum ada.
- Unggah dan absen masih memakai batas per IP tersendiri (20 per menit untuk unggah); belum mengenal jaringan kampus.

### Kata sandi akun mitra

- **Kata sandi sementara wajib diganti.** Undangan PIC, undangan Mentor, dan aktifkan kembali memasang `pengguna.wajib_ganti_sandi`. Sesudah masuk, akun itu hanya boleh `POST /api/auth/mitra/sandi` dan keluar; rute lain, termasuk `/api/saya`, menjawab 403 `wajib_ganti_sandi` (diperiksa di satu tempat, `auth/middleware.rs`). Migrasi menandai semua kata sandi mitra yang sudah ada, karena sebelumnya tidak ada cara menggantinya.
- **Kata sandi umum ditolak** (`auth/sandi_umum.rs`, berlaku saat ganti dan reset): daftar 46.715 entri minimal 12 karakter dari SecLists yang ditanam di biner (asal, penyaringan, dan lisensi di `backend/data/sandi_umum.LISENSI.txt`), potongan 1 sampai 4 karakter yang diulang, deretan angka, abjad, atau baris papan ketik, dan isian yang hurufnya hanya "immersion", "upitra", atau "portal". Tidak membedakan huruf besar; tidak ada layanan luar. Ini tidak menangkap semua kata sandi lemah. Kata sandi yang sudah terpasang tidak diperiksa ulang.
- **Ganti** (`auth/sandi.rs`, layar `/ganti-sandi`, tautan di Pengaturan): 12 sampai 128 karakter, bukan kata sandi lama, bukan email. Sesi lain dan semua OTP dicabut. Salah mengetik kata sandi lama ikut jeda bertahap.
- **Lupa kata sandi** (layar `/lupa-sandi`): `POST /api/auth/mitra/lupa-sandi` selalu menjawab 202 berisi `tantangan_id` (acak untuk email tak terdaftar), dan kode dibuat serta dikirim **sesudah** menjawab supaya lama jawaban tidak membocorkan keberadaan akun. Akibatnya kegagalan kirim hanya tercatat di log (kodenya dihapus, jadi tidak memakan jatah). `POST /api/auth/mitra/reset-sandi` mencabut semua sesi dan OTP serta melepas jeda akun itu; sesudahnya pengguna masuk seperti biasa.
- Kode reset dan OTP login tidak saling berlaku (`otp_login.tujuan`), jatahnya terpisah, dan permintaan reset tidak membatalkan OTP login maupun kode reset sebelumnya. Dengan begitu orang yang hanya tahu email seseorang tidak bisa menggagalkan loginnya. Ia masih bisa menghabiskan jatah reset, sehingga reset akun itu tertahan paling lama sekitar satu jam.
- Audit: `ganti_sandi`, `ganti_sandi_gagal`, `minta_reset_sandi`, `otp_reset_dikirim`, `otp_dibatasi`, `reset_sandi`, `reset_sandi_gagal`, `percobaan_ditahan`. Tanpa kata sandi, kode, atau email.

### Akun mahasiswa otomatis (login SSO pertama)

- **`state` terikat ke browser:** `/api/auth/oidc/masuk` memasang cookie `sso_state` (HttpOnly, SameSite=Lax, Secure di production, hanya untuk `/api/auth/oidc`, 10 menit). Callback tanpa cookie yang cocok ditolak (`sso_state_tidak_valid`) tanpa menghanguskan state (mencegah login CSRF). Karena itu host pada `OIDC_REDIRECT_URL` harus sama dengan host yang dipakai membuka portal (mis. jangan campur `localhost` dan `127.0.0.1`). Hanya satu login SSO yang bisa berjalan per browser: tab yang memulai paling akhir yang berlaku.
- Urutan pemetaan (`auth/oidc.rs::cari_atau_tautkan`): `sso_subjek` yang sudah tertaut, lalu akun kampus dengan email terverifikasi (hanya ditautkan, perannya tidak ditambah), lalu mahasiswa **aktif** di cermin SIAKAD. Yang terakhir membuat akun, memberi peran `mahasiswa`, dan mengisi `mahasiswa_siakad.pengguna_id`.
- Pencocokan lewat email (kolom `email` di cermin SIAKAD) atau NIM dari klaim bernama `OIDC_KLAIM_NIM` (kosong = pencocokan NIM mati; tidak ada nama bawaan). Klaim harus ada di ID token. Email terverifikasi dari IdP wajib, juga untuk pencocokan lewat NIM.
- Ditolak dengan pesan "belum terdaftar" yang sama (sebabnya hanya di log, tanpa data pribadi): mahasiswa nonaktif atau sudah punya akun; NIM dan email menunjuk orang berbeda; satu email dimiliki beberapa mahasiswa; email dipakai akun mitra atau akun nonaktif. Mahasiswa yang menjadi nonaktif sesudah punya akun tetap bisa masuk; syarat pendaftaran yang menahannya.
- `immersion_app` hanya punya hak tulis pada kolom `pengguna_id` di cermin SIAKAD; IPK, SKS, semester, status aktif, dan email tetap hanya ditulis `immersion_sinkron`.

### Pengguna dan Peran (Biro IT, `/modul/pengguna`)

- Aksi `beri_peran` (`POST /api/pengguna/{id}/peran`) dan `cabut_peran` (`POST /api/pengguna/peran/{id}/cabut`, alasan wajib), dengan cakupan dan masa berlaku (tanggal WIB). Aturannya hanya di `workflow/peran.rs`; tiap perubahan masuk `riwayat_status` dan `jejak_audit`. Biro IT tidak bisa memberi atau mencabut peran miliknya sendiri, juga lewat CSV.
- Peran Mahasiswa (dari SIAKAD), PIC Mitra (undangan BKS), dan Mentor Mitra (Tim Mentor) hanya ditampilkan di layar ini.
- Mencabut peran yang sedang berlaku mengisi `berlaku_sampai` dan akses langsung hilang; peran yang belum mulai berlaku dihapus (tercatat di audit). Mencabut Dosen Pembimbing yang masih membimbing diizinkan: berkasnya masuk lagi ke daftar dan peringatan Inbox Staf Biro, yang lalu memakai `ganti_pembimbing`. Dosen hanya diperlakukan sebagai pembimbing bila perannya berlaku **di prodi mahasiswa itu** (fungsi SQL `pembimbing_aktif`, dipakai `muat_objek_berkas` dan daftar yang menyaring dosen), jadi aksesnya langsung hilang walau ia masih dosen di prodi lain. Kunjungan dan kasus yang menunjuknya sebagai petugas atau penanggung jawab tetap bisa ia buka sampai dialihkan.
- Pengguna kampus baru hanya didaftarkan lewat **Impor CSV** (`POST /api/pengguna/impor?mode=pratinjau|terapkan`, maks. 2.000 baris, satu baris per peran). Kolom: `nama,email,peran` (wajib), `kode_prodi,fakultas,nidn,berlaku_mulai,berlaku_sampai`. Baris `dosen_pembimbing` memerlukan NIDN agar dosennya muncul saat Staf Biro memilih. Baris yang ditolak tidak menggagalkan baris lain; nama yang sudah tersimpan tidak ditimpa; impor ulang berkas yang sama tidak mengubah apa pun.
- Akun Biro IT pertama dibuat sekali lewat SQL (lihat `deploy/RUNBOOK.md`). Siapkan minimal **dua** orang Biro IT, karena peran sendiri tidak bisa diubah.
- Belum ada: menonaktifkan akun kampus dari layar, dan sinkron otomatis dari sistem kepegawaian.

## Mesin status (workflow)

- Status Berkas HANYA berubah lewat `workflow::jalankan_aksi` (satu transaksi: kunci baris, cek peran dan cakupan, alasan, pengaju ≠ penyetuju, prasyarat Aturan Skema, ubah status, `riwayat_status`, `jejak_audit`, `antrean_notifikasi`). Tidak ada endpoint yang menerima field status; klien hanya mengirim aksi.
- Aturan "dari status apa, aksi apa, oleh siapa, menuju status apa" ada di tabel `transisi_berkas` (satu sumber). Menambah atau mengubah transisi = migrasi baru.
- Endpoint publik: `GET /api/berkas/{id}` (memuat `aksi_tersedia`) dan `POST /api/berkas/{id}/aksi` (`{"aksi": "...", "alasan": "..."}`). Tidak semua aksi lewat endpoint ini: keputusan gate (`Pemicu::Gate`), job sistem (`Pemicu::Sistem`), penutupan kasus dan pindah tempat (`Pemicu::Kasus`), serta aksi matching/LA (`Pemicu::Modul`) dijalankan modul pemiliknya dengan memanggil `jalankan_aksi` dan dijawab 409 `aksi_tidak_tersedia` bila dicoba lewat endpoint publik (403 bila pelakunya memang tidak boleh melihat berkas, mis. Biro Kerja Sama). Untuk `Modul` dan `Kasus`, mesin status hanya memeriksa PERAN; cakupan (mis. penanggung jawab kasus yang ditetapkan saat triase) wajib sudah diperiksa modul pemanggil.
- Kode galat: 404 berkas tidak ada, 403 peran/cakupan salah atau pengaju menyetujui sendiri, 409 `urutan_tidak_sah`, 422 alasan kosong atau `prasyarat_belum_terpenuhi`.
- Prasyarat dibaca dari Aturan Skema: `syarat_eligibilitas` (`ipk_minimum`, `sks_lulus_minimum`, `semester_minimum`) dan `dokumen_wajib`. Kunci yang belum dikenal membuat aksi ditolak (gagal tertutup).

## Inbox dan frontend

- `GET /api/inbox?halaman=&ukuran=&cari=`: tugas menunggu tindakan pengguna. Tugas **diturunkan dari status berkas**
  (`transisi_berkas` + peran + cakupan, memakai `workflow::aksi_dari_data` dan `peran_boleh_lihat_berkas`), bukan dari
  `antrean_notifikasi`, sehingga tugas hilang sendiri begitu status berpindah. Tenggat belum ada (menunggu M2);
  yang tampil baru lama menunggu.
- Frontend: token desain ada di `frontend/src/styles/index.css` (satu sumber, dibaca juga oleh tes kontras). Komponen di
  `src/components/ui/`, kerangka di `src/app/`, fitur di `src/features/<modul>/`. Menu dan rute hanya dari `/api/saya`;
  modul yang belum dibangun menampilkan halaman "belum dibuka", bukan jalur sementara.
- `GET /api/berkas?halaman=&ukuran=&cari=&kelompok=`: daftar berkas menurut cakupan (`peran_boleh_lihat_berkas`), hanya
  membaca, untuk menu Berkas, Pelaksanaan (Biro, Kaprodi, PIC Mitra), dan Presensi (Biro, Mentor). `kelompok` adalah
  tahap: `pendaftaran`, `penempatan`, `pelaksanaan`, `asesmen`, `berhenti`. Berkas yang sedang berjalan memuat jumlah
  logbook menunggu dan persentase kehadiran; `boleh_buka_pelaksanaan` salah bagi PIC Mitra, yang hanya melihat jumlahnya.
- Menu Laporan (`/modul/laporan`) menampilkan indikator satu periode dan unduhan untuk peran yang boleh membaca
  `GET /api/laporan/indikator`; BAA, Biro Keuangan, dan Biro IT tidak punya menu ini.
- Aksi dari Inbox memakai satu-satunya pintu `POST /api/berkas/{id}/aksi`; frontend tidak pernah mengirim status.
- Masuk mode pengembangan (`npm run dev`) menampilkan panel "Masuk (pengembangan)"; tidak ikut build produksi.

## Lowongan dan titik absen (M3)

- PIC Mitra menyusun lowongan **hanya untuk mitranya sendiri**: `POST /api/mitra/{id}/lowongan`, `PUT /api/lowongan/{id}`
  dan titik absen (`/api/lowongan/{id}/titik`, `/api/titik-absen/{id}`), semuanya hanya saat Draf. Alur status lewat
  `POST /api/lowongan/{id}/aksi` (`ajukan` PIC, `publikasikan` atau `kembalikan` Staf Biro Immersion, `tutup` PIC);
  status tidak pernah dikirim klien. Staf Biro memverifikasi tiap titik (`POST /api/titik-absen/{id}/verifikasi`) sebelum publikasi.
- Lowongan tidak bisa dibuat, diajukan, atau dipublikasikan bila mitra tidak punya PKS yang berlaku hari ini (422 dengan
  penjelasan; trigger basis data `wajibkan_pks_aktif` menjadi jaring pengaman). Pengaju tidak boleh memverifikasi atau
  mempublikasikan lowongannya sendiri. Mengubah titik, atau mengembalikan lowongan, membatalkan verifikasi titik.
- Peta di frontend memakai Leaflet dengan ubin OpenStreetMap (`tile.openstreetmap.org`, permintaan ke pihak ketiga):
  CSP/Caddy produksi perlu mengizinkannya, atau ganti penyedia ubin. Koordinat selalu bisa diketik tanpa peta.

### Tim Mentor (PIC Mitra)

- Layar `/modul/mitra/tim-mentor` dan kartu "Mentor lowongan" di detail lowongan; semuanya hanya untuk PIC mitra itu (403 bagi peran lain dan PIC mitra lain). PIC tidak melihat NIM atau data akademik.
- **Undangan** (`POST /api/mitra/{id}/mentor`) sama dengan undangan PIC: kata sandi sementara tampil sekali, Argon2id, masuk dengan OTP email. Memakai email akun sendiri menambahkan peran Mentor ke akun PIC (tanpa kata sandi baru). PIC mengetahui kata sandi sementara itu, karena itu Mentor wajib menggantinya saat pertama masuk (lihat "Kata sandi akun mitra").
- **Aksi** (`workflow/mentor.rs`, tercatat di `riwayat_status` dan `jejak_audit`): `tautkan_mentor` (`POST /api/lowongan/{id}/mentor`, status apa pun, alasan wajib bila mengganti); `tunjuk_mentor` dan `ganti_mentor` (alasan wajib) pada 1 sampai 50 penempatan aktif dalam satu transaksi (`POST /api/penempatan/mentor`); `nonaktifkan_mentor` (alasan wajib) dan `aktifkan_mentor` (`POST /api/mitra/{id}/mentor/{mentor_id}/aksi`).
- **Nonaktif** berlaku seketika: peran Mentor berakhir dan tautan lowongan dilepas; bila akunnya tidak punya peran lain, akun dimatikan dan sesi serta OTP-nya dibatalkan. Penempatannya tidak diubah, ditandai "perlu Mentor baru" di Tim Mentor dan di Inbox PIC. Aktif kembali memberi kata sandi sementara baru bila akunnya sempat dimatikan.
- "Mentor aktif" didefinisikan sekali di fungsi basis data `mentor_aktif(orang, mitra)`. **Penetapan penempatan ditolak 409** bila lowongannya belum punya Mentor aktif.
- Antrean logbook, laporan, absen, izin, dan progress report diturunkan dari `penempatan.mentor_id`, jadi ikut pindah saat diganti; umur tugas tidak direset, dan Mentor baru juga menerima progress report bulan lalu yang belum diisi. Learning Agreement yang sudah dibuat tidak diamandemen otomatis.

## Impor SIAKAD (M4)

- Data akademik (IPK, SKS lulus, semester, status aktif) hanya masuk lewat impor ke `mahasiswa_siakad`; tidak ada formulir yang memintanya dari pengguna.
- **Sinkron SIAKAD** (`/modul/siakad`, BAA atau Biro IT): `GET /api/siakad/sinkron` (waktu dan sumber terakhir) dan `POST /api/siakad/sinkron?mode=pratinjau|terapkan` (isi CSV mentah, maks. 5 MB, 20 per menit per IP), memakai `SiakadSource` dan fungsi impor yang sama dengan job. Pratinjau menjalankan impor lalu membatalkannya, dan hanya menyebut nama kolom yang berubah, tanpa nilainya. Pengunggah tercatat di `jejak_audit`. Unggahan **dimatikan (409) bila `SIAKAD_CSV_DIR` terisi**, supaya job harian tidak menimpa hasil unggahan; tanpa `DATABASE_URL_SINKRON` dijawab 503. Siapa pun yang boleh mengunggah dapat mengubah IPK dan SKS lewat berkas buatannya, jadi batasi peran BAA dan Biro IT.
- Job harian (`jobs/siakad.rs`, antarmuka `SiakadSource`, sumber saat ini `SumberCsv`) membaca berkas `.csv` dengan nama terurut terbesar di `SIAKAD_CSV_DIR` (konvensi `siakad-2026-11-18.csv`). Kosong = job tidak berjalan.
- Kolom (baris judul wajib, urutan bebas, pemisah koma atau titik koma, UTF-8): `nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif`. IPK `3,75` atau `3.75` (maks. 2 desimal, 0–4); `status_aktif`: `true/false`, `1/0`, `aktif/nonaktif`; `kode_prodi` harus sudah terdaftar di tabel `prodi`. Kolom `email` opsional (untuk login SSO pertama); bila kolomnya tidak ada, email yang tersimpan dipertahankan.
- Idempoten: data sama tidak mengubah apa pun selain `disinkronkan_pada`. Baris tak sah (atau prodi tak dikenal) dilewati dan dicatat sebagai peringatan di log; baris sah tetap masuk. Judul kolom yang salah menolak seluruh berkas. Mahasiswa yang tak ada di berkas tidak dihapus. Kolom `pengguna_id` (tautan akun) tidak pernah diubah oleh impor. Ringkasan tiap impor yang mengubah sesuatu, dan tiap unggahan lewat layar, masuk `jejak_audit` (`sinkron_siakad`).
- Impor memakai role terpisah `immersion_sinkron` (`DATABASE_URL_SINKRON`), satu-satunya yang boleh menulis data akademik di `mahasiswa_siakad` (tanpa DELETE); `immersion_app` hanya membaca, kecuali kolom penaut `pengguna_id`. Volume baru membuatnya otomatis (`SINKRON_DB_PASSWORD` di `deploy/.env`). Volume lama: buat sekali sebagai superuser, lalu `sqlx migrate run`:
  `CREATE ROLE immersion_sinkron LOGIN NOCREATEDB NOSUPERUSER PASSWORD ...; GRANT immersion_sinkron TO immersion_migrator; GRANT CONNECT ON DATABASE immersion TO immersion_sinkron;`

## Pendaftaran dan eligibilitas (M4)

- Mahasiswa mendaftar untuk berkasnya sendiri: `GET /api/pendaftaran/saya` (data SIAKAD hanya baca, program yang membuka pendaftaran, nomor berkas), `POST /api/pendaftaran {program_id}` (membuat Berkas Draf; satu per periode, 409 bila sudah ada) dan `PUT /api/berkas/{id}/isian` (draf formulir: `minat`, `motivasi`, dan ganti `program_id` selama Draf). Body menolak field lain, jadi IPK/SKS/semester/status tidak bisa dikirim. Hanya pemilik berkas, hanya saat Draf; peninjau tidak mengisi atas nama mahasiswa.
- Detail dan tampilan memakai satu endpoint `GET /api/berkas/{id}`: blok `pendaftaran` memuat data akademik SIAKAD, isian, dokumen wajib (dari Aturan Skema, dengan status unggahan), hasil per syarat eligibilitas, `boleh_ubah`, `alasan_pengembalian`, dan `alasan_penolakan` (hanya untuk aksi `tolak`, bukan pencoretan Gate). Blok ini kosong bagi peran mitra dan kerja sama.
- Eligibilitas dihitung server dari `mahasiswa_siakad` + Aturan Skema program (`workflow::prasyarat::hitung_syarat`, satu-satunya tempat aturannya). Saat Draf hasilnya dihitung langsung (selalu segar terhadap sinkron SIAKAD). `ajukan` ditolak 422 bila ada syarat akademik atau dokumen wajib yang belum terpenuhi (semua kekurangan disebut sekaligus). Pada `ajukan` dan `setujui_eligibilitas` yang lolos, hasil per syarat disimpan di `hasil_eligibilitas` (catatan terakhir per berkas). Hasil yang tidak lolos tidak disimpan karena aksinya ditolak dan dibatalkan.
- **Jendela pengajuan** (`workflow::prasyarat::jendela_pengajuan`): `ajukan` ditolak **422** bila status Program berkas bukan `dibuka`, atau bila berkas hasil pengembalian sudah melewati tenggat revisi, juga ketika job belum sempat berjalan. Job kedaluwarsa membaca fungsi yang sama.
- **Tolak** hanya untuk alasan yang tidak bisa diperbaiki: milik Staf Biro saat `diajukan` dan milik Kaprodi saat `terverifikasi`, alasan wajib. Berkas menjadi `tidak_lolos`; alasannya ikut di notifikasi mahasiswa dan tampil di halaman berkas.
- Antrean Staf Biro (`verifikasi`/`kembalikan`/`tolak`) dan Kaprodi (`setujui_eligibilitas`/`kembalikan`/`tolak`) memakai Inbox dan `POST /api/berkas/{id}/aksi`; tidak ada endpoint tambahan. Isi formulir tidak ditulis ke `jejak_audit` (data pribadi); yang dicatat hanya jumlah bidang terisi.
- Belum didukung: mata kuliah prasyarat (Aturan Skema tidak punya kuncinya dan SIAKAD cermin tidak memuat riwayat mata kuliah). Syarat khusus skema dinyatakan lewat `dokumen_wajib` (mis. `proposal_usaha`).
- **Syarat dasar SKS lulus** (`periode.min_sks_lulus`, bawaan 80) selalu diperiksa, juga bila Aturan Skema tidak menyebut SKS; yang berlaku angka tertinggi di antara keduanya, dan Aturan Skema tidak bisa disimpan di bawah batas periode (422). Di bawah batas periode, `ajukan` dan `setujui_eligibilitas` ditolak **409 `SKS_BELUM_CUKUP`** (satu-satunya kode galat huruf besar, sesuai spesifikasi); di atasnya tetapi di bawah batas skema tetap 422. Sengaja tidak ada endpoint atau layar untuk mengubah angkanya: perubahan dilakukan Biro IT atas penetapan WR Akademik. SKS dan IPK saat `ajukan` yang lolos disimpan di `berkas_immersion` (`sks_lulus_saat_ajukan`, `ipk_saat_ajukan`).
- **Tenggat** dalam hari kerja (Senin sampai Jumat, tanpa kalender libur nasional): verifikasi Staf Biro 3 dan validasi Kaprodi 2 hanya ditampilkan di Inbox (`tenggat`, `lewat_tenggat`), belum ada eskalasi. Revisi 5: job pekerja (saat mulai lalu tiap jam) mengubah berkas **draf hasil pengembalian** menjadi `kedaluwarsa` lewat mesin status sebagai sistem bila tenggatnya lewat atau status Program bukan `dibuka` (aplikasi belum punya tombol penutup pendaftaran). **Tidak bisa dibatalkan**, dan mahasiswa tidak bisa mendaftar lagi di periode itu. Untuk menjalankan backend tanpa job apa pun, pakai `PROSES=api`.

## Unggah dokumen dan penyimpanan berkas (M4)

- Isi berkas ada di penyimpanan S3-kompatibel (`integrations/penyimpanan.rs`, crate `object_store`); basis data hanya menyimpan metadata, hash SHA-256, dan kunci objek acak (`berkas/<id berkas>/<uuid>`). Variabel `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` (opsional `S3_ENDPOINT_PUBLIK`, `S3_REGION`) harus terisi bersama; wajib di production. Tanpa S3 di development, unggah dan unduh dijawab 503.
- `POST /api/berkas/{id}/dokumen?jenis=cv&nama=...`: isi berkas dikirim MENTAH sebagai body (bukan multipart). Jenis ditentukan dari isi (magic bytes): hanya PDF, PNG, JPEG; header Content-Type dan ekstensi dari klien tidak dipercaya. Maksimal 5 MB (413), batas laju 20 unggahan per menit per IP. `jenis` harus tercantum di `dokumen_wajib` Aturan Skema program berkas. Hanya mahasiswa pemilik, hanya saat Draf; unggah ulang jenis yang sama membuat versi baru (versi lama tetap tersimpan). Penulisan ke S3 terjadi sebelum commit sehingga kegagalan S3 tidak meninggalkan baris metadata.
- `GET /api/dokumen/{id}/unduh`: setelah cakupan berkas dan peran diperiksa, mengembalikan tautan bertanda tangan yang berlaku 5 menit; tiap akses yang berhasil dicatat di `jejak_audit` (`unduh_dokumen`). `S3_ENDPOINT_PUBLIK` dipakai bila alamat S3 untuk browser berbeda dari alamat untuk backend (tanda tangan mencakup host).
- Verifikasi kelengkapan dokumen dilakukan Staf Biro lewat aksi berkas (`verifikasi`/`kembalikan`); belum ada verifikasi per dokumen, jadi `status_verifikasi` tetap `menunggu`.
- **MinIO lokal:** image resmi `minio/minio` sudah tidak ada di Docker Hub. Compose dev memakai `bitnamilegacy/minio:2025.5.24` (server MinIO asli, tidak diperbarui lagi) dan membuat bucket `S3_BUCKET` otomatis; JANGAN dipakai di production. Tes logika memakai penyimpanan dalam memori; satu tes memakai MinIO sungguhan bila `S3_*` termuat (`set -a; . backend/.env; set +a`), bila tidak tes itu mencetak "DILEWATI".

## Halaman pendaftaran (frontend M4)

- `/modul/berkas`: untuk mahasiswa, halaman **Daftar Immersion**. Tanpa berkas: data akademik SIAKAD (teks terkunci, bukan kolom isian), pilih satu program (syarat dan dokumen wajib dibaca dari Aturan Skema), lalu "Mulai pendaftaran". Dengan berkas: header berkas (gradien + stepper 8 tahap), cek eligibilitas per syarat (ikon + teks), formulir yang tersimpan otomatis (jeda 800 ms; yang dikirim hanya `program_id`, `minat`, `motivasi`), dokumen wajib dengan unggah/unduh, dan tombol Ajukan yang baru aktif bila syarat dan dokumen terpenuhi (server tetap memeriksa ulang). Peran lain di alamat ini diarahkan ke Inbox.
- `/modul/berkas/:id`: detail satu berkas untuk pemilik maupun peninjau (Staf Biro, Kaprodi, dst.); dibuka dari nama mahasiswa di Inbox. Peninjau melihat data tanpa kolom isian atau tombol unggah, dan hanya tindakan miliknya. Semua tindakan lewat `POST /api/berkas/{id}/aksi` (dialog yang sama dengan Inbox; alasan wajib untuk mengembalikan).

## Tes ujung ke ujung (Playwright)

```bash
# prasyarat: docker compose dev (postgres + minio + idp + mailpit) menyala, sqlx-cli terpasang, backend/.env terisi
cd frontend && npm run e2e          # menyiapkan DB/bucket sekali pakai, menyalakan backend + Vite khusus e2e, menjalankan tes
npm run e2e:siapkan                 # hanya menyiapkan lingkungannya
```

- Memakai database **`immersion_e2e`** (dibuat ulang tiap putaran dari migrasi + `seeds/dev.sql`, `e2e.sql`, `e2e_m5.sql`, `e2e_m6.sql`, dan `e2e_sso.sql`) dan bucket **`immersion-e2e`**; database dan bucket pengembangan tidak disentuh. Backend jalan di `127.0.0.1:8081` dan Vite di `localhost:5174`, jadi tidak bentrok dengan sesi pengembangan. Tes berjalan berurutan karena berbagi satu database.
- Browser: Microsoft Edge yang sudah terpasang (`E2E_BROWSER=chromium` setelah `npx playwright install chromium` untuk lingkungan lain). Variabel `E2E_DB`, `E2E_BUCKET`, `E2E_POSTGRES_CONTAINER`, `E2E_MINIO_CONTAINER`, `E2E_OIDC_ISSUER` dapat mengganti nilai bawaan. `E2E_POSTGRES_CONTAINER` atau `E2E_MINIO_CONTAINER` yang diisi **kosong** berarti koneksi langsung tanpa `docker exec`: `psql` atau `mc` di mesin ini memakai `MIGRATOR_DATABASE_URL` atau `S3_ENDPOINT` (satu tempat: `e2e/layanan.mjs`).
- **SSO** (spek `13-sso`) diuji lewat alur OIDC sungguhan terhadap IdP tiruan `mock-oauth2-server` (layanan `idp` di `docker-compose.dev.yml`, port 127.0.0.1:8099; versi dipin): login SSO pertama mahasiswa membuat akun dari cermin SIAKAD dan login berikutnya memakai akun yang sama, `email_verified=false` ditolak, `state` yang dipakai ulang ditolak, dan callback yang dibuka browser lain ditolak. SSO kampus sungguhan belum diuji.
- Spek lain masuk lewat jalur pengembangan (`POST /api/auth/dev/masuk`). Yang diuji lewat UI sungguhan: mahasiswa mendaftar → Staf Biro memverifikasi → Kaprodi menyetujui → Eligible (termasuk unggah ke MinIO dan unduh lewat tautan bertanda tangan), syarat IPK, tidak adanya isian IPK/SKS/semester, revisi ke pengaju, cakupan Kaprodi prodi lain, tampilan HP (tanpa scroll horizontal, target sentuh 44 px), dan Matching penuh (spek 04: preferensi → shortlist → keputusan PIC → catatan CPL → penetapan → tiga tanda tangan LA → amandemen, termasuk 409/403/422 dan PIC tanpa IPK/SKS/NIM). Gate (spek 04 dan 06): mahasiswa 6 mendaftar sampai Eligible lewat UI, lalu Biro menyusun paket Eligibility (berkas yang belum Eligible dilaporkan beserta alasannya), Dekan memberi catatan, WR Akademik merekomendasikan, Rektor menetapkan dengan satu nama dicoret (berkas lolos menjadi Matching, yang dicoret Tidak Lolos), dan SK PDF diunduh lewat tombol dan isinya diperiksa; Gate Placement menguji delegasi penetap ke WR Akademik lewat UI (tanpa rekomendasi, Rektor ditolak 403) sampai berkas menjadi Berjalan. Seluruh perpindahan status berkas di e2e kini lewat antarmuka (`backend/seeds/e2e_m5.sql` hanya menyiapkan akun, templat LA, CPL, pemetaan SKS, dan lowongan). **Spek 04 sampai 06 berbagi satu database dan saling bergantung (04 → 05 → 06)**; jalankan lewat `npm run e2e`, yang menyiapkan ulang database dan menjalankan semuanya berurutan. Menjalankan 05 atau 06 sendirian gagal bila yang sebelumnya belum jalan. Unduh CV oleh PIC belum diuji sampai file terunduh.
- **CI**: job `e2e` (`.github/workflows/ci.yml`) berjalan sesudah job backend dan frontend lulus, dengan Chromium, PostgreSQL 17, IdP tiruan, Mailpit, dan MinIO yang dibangun dari `deploy/minio.Dockerfile` (lapisannya di-cache). Laporan dan trace Playwright disimpan sebagai artifact hanya bila gagal.

## Matching: preferensi dan rekomendasi (M5, irisan A)

- `PUT /api/berkas/{id}/preferensi {lowongan_ids: [...]}` mengganti seluruh preferensi sekaligus (maksimal 3, urut dari yang pertama, tanpa pengulangan). Hanya mahasiswa pemilik, hanya saat berkas Eligible atau Matching; lowongan harus Dipublikasikan dan satu program (skema + periode) dengan berkas. Batas 3 dan kesamaan program dijaga juga oleh constraint basis data (`preferensi`: CHECK urutan 1..3, FK gabungan ke `lowongan` dan `berkas_immersion` lewat `program_id`). `GET` pada alamat yang sama menampilkan pilihan, dan untuk pemilik juga lowongan yang tersedia; PIC Mitra tidak boleh membukanya.
- `GET /api/lowongan/bursa` (hanya Mahasiswa, hanya membaca): bursa lowongan di `/modul/lowongan` ("Cari Magang"), juga sebelum mendaftar. Pencarian semua kata (`cari`), saringan `program_id`, `lokasi`, `ada_uang_saku`, `bisa_dipilih`, urutan `cocok` (bawaan, perhitungan yang sama dengan rekomendasi tetapi tanpa bonus pilihan), `terbaru`, atau `uang_saku`. Tiap lowongan membawa `alasan_belum_bisa` dari server. Memilih tetap hanya lewat `PUT /api/berkas/{id}/preferensi`; tidak ada jalur lamaran.
- "Lowongan tayang" ditentukan satu fungsi basis data, `lowongan_tayang(id)`: dipublikasikan, mitra aktif, dan PKS berlaku hari ini (WIB). Dipakai bursa, preferensi, rekomendasi, dan shortlist, sehingga lowongan dengan PKS yang lewat tanggal langsung hilang tanpa menunggu pekerjaan harian. Bursa juga menyembunyikan lowongan dari periode yang sudah berakhir.
- `uang_saku` lowongan (rupiah per bulan, opsional) diisi PIC Mitra bersama isi lowongan lain saat Draf.
- `GET /api/matching/berkas` (antrean berkas Matching) dan `GET /api/matching/berkas/{id}/rekomendasi` hanya untuk Staf Biro dan Kepala Biro Immersion. Rekomendasi = tumpang tindih kata kunci yang bisa dijelaskan (`modules/matching/kecocokan.rs`), bukan ML: minat dan motivasi mahasiswa lawan judul, kompetensi, dan deskripsi lowongan (maks. 70 poin); CPL prodi lawan lowongan (maks. 30); bonus 10/6/3 bila mahasiswa memilihnya sebagai preferensi urutan 1/2/3. Respons memuat skor, istilah yang cocok, dan urutan pilihan. Dihitung saat diminta, tidak disimpan, dan tidak mengubah apa pun.
- Berkas menjadi `matching` lewat Gate Eligibility (Prompt 10). Tes backend yang menggerakkan status langsung di basis data hanya untuk menyiapkan fixture; e2e memakai alur Gate sungguhan.

## Matching: shortlist dan keputusan PIC (M5, irisan B)

- `POST /api/matching/berkas/{id}/kandidat {lowongan_ids}` (Staf/Kepala Biro, berkas harus `matching`) mengirim shortlist; lowongan harus Dipublikasikan, satu program dengan berkas, mitra aktif. Yang sudah punya kandidat berlaku dilewati. PIC mitra terkait diberi notifikasi (`antrean_notifikasi`). `GET` pada alamat yang sama menampilkan kandidat dan keputusannya.
- `GET /api/matching/kandidat` (PIC Mitra) menampilkan kandidat lowongan mitranya **tanpa IPK, SKS, nilai, atau NIM**; hanya nama, prodi, minat, motivasi, serta CV dan portofolio. `GET /api/dokumen/{id}/unduh` diperluas: PIC hanya boleh membuka CV dan portofolio kandidat berstatus diajukan atau diterima di lowongan mitranya (tautan tetap 5 menit dan tercatat di audit).
- `POST /api/kandidat/{id}/aksi {aksi: terima|tolak, alasan}` (PIC pemilik lowongan). `tolak` wajib beralasan dan berkas tetap `matching`. `terima` dalam satu transaksi: kandidat diterima, kandidat lain berkas itu ditarik, berkas `matching` → `diterima_mitra` lewat `workflow::jalankan_aksi_dalam` (varian `jalankan_aksi` di dalam transaksi pemanggil).
- Tabel `kandidat` dijaga constraint dan trigger basis data (satu kandidat berlaku per berkas+lowongan, satu diterima per berkas, program sama, status akhir tidak bisa diubah). Transisinya di `modules/mitra/transisi.rs` (`KANDIDAT`).

## Matching: catatan CPL dan penetapan penempatan (M5, irisan C)

- `PUT /api/matching/berkas/{id}/catatan-cpl {sesuai, catatan}` (hanya Kaprodi prodi mahasiswa, berkas `diterima_mitra`): `sesuai=false` wajib dijelaskan dan memblokir penetapan; boleh diperbarui sampai ditetapkan (audit menyimpan nilai lama dan baru). `GET` untuk Kaprodi prodinya, Staf, dan Kepala Biro. Trigger basis data menjaga catatan hanya menempel pada kandidat yang diterima.
- `POST /api/matching/berkas/{id}/penempatan` (hanya Kepala Biro) menetapkan penempatan bila: berkas `diterima_mitra`, ada kandidat diterima, catatan CPL "sesuai", lowongan masih berkuota, dan `aturan_skema.templat_la` terisi. Dalam satu transaksi: baris `penempatan` (mentor dari lowongan; mulai = yang lebih akhir antara awal periode dan hari ini WIB, selesai = akhir periode), berkas → `ditempatkan` lewat `jalankan_aksi_dalam`, dan lowongan → `penuh` (aksi sistem `penuhi`) bila kuota terisi. Kuota dihitung dari penempatan aktif, tanpa kolom hitungan kedua.
- Lowongan `penuh` kembali `dipublikasikan` di irisan E (pindah tempat).

## Matching: Learning Agreement (M5, irisan D)

- **LA Draf** dibuat sistem dalam transaksi penetapan penempatan, dari `aturan_skema.templat_la`. Isian yang dikenal: `{{nama_mahasiswa}} {{nim}} {{prodi}} {{skema}} {{periode}} {{mitra}} {{lowongan}} {{lokasi}} {{mentor}} {{tanggal_mulai}} {{tanggal_selesai}} {{cpl}} {{mata_kuliah}}` (`modules/matching/la.rs`). Isian lain membuat penetapan ditolak 422 dengan menyebut isiannya. CPL dan mata kuliah konversi dari pemetaan SKS prodi versi tertinggi yang sudah disahkan; tanpa pemetaan itu penetapan 422. IPK dan SKS lulus tidak pernah masuk LA.
- **Tanda tangan berurutan**: `POST /api/la/{id}/tandatangani` (mahasiswa pemilik → PIC mitra tempat penempatan → Kaprodi prodinya). Giliran ditentukan server dari status LA (`transisi.rs`, `LA`); bukan gilirannya 409, bukan penandatangan LA itu 403, mahasiswa wajib `setuju_data_pribadi` (422). Tanda tangan Kaprodi: LA `berlaku`, versi lama `diarsipkan`, dan untuk LA pertama berkas `ditempatkan` → `la_lengkap` lewat `jalankan_aksi_dalam`, semuanya satu transaksi.
- **Amandemen**: `POST /api/berkas/{id}/la/amandemen {alasan}` (hanya Staf Biro, berkas `la_lengkap`) membangkitkan versi baru dari templat dan data terkini; versi lama tetap `berlaku` sampai versi baru `berlaku`. `GET /api/berkas/{id}/la` menampilkan versi terbaru, tanda tangan, dan giliran (mahasiswa, PIC mitra penempatan, Kaprodi prodinya, Staf, Kepala Biro).
- Basis data menjaga pagar terakhir: urutan tanda tangan, kecocokan hash, persetujuan data pribadi, isi LA yang beku, status yang hanya maju bersama tanda tangannya, tanda tangan yang tidak bisa diubah atau dihapus, dan satu LA berlaku serta satu berjalan per penempatan.
- **Pindah tempat (irisan E)** adalah fungsi domain `matching::pindah::pindah_tempat` **tanpa endpoint HTTP**: hanya penanggung jawab kasus yang boleh menutup penempatan, dan modul Kasus (Prompt 13) memanggilnya setelah memeriksa penanggung jawab kasus itu (di sini hanya peran menurut jenis kasus: akademik → Kaprodi, nonakademik → Biro Kemahasiswaan, mitra → Biro Kerja Sama). Dalam satu transaksi: aksi `pindah_tempat` lewat mesin status (alasan wajib), penempatan `ditutup`, LA berlaku diarsipkan, kandidat yang diterima `dibatalkan` (nilai enum baru; hanya `diterima` → `dibatalkan` yang ditambahkan ke trigger), dan lowongan `penuh` kembali `dipublikasikan` bila kuota tersisa dan PKS mitra masih berlaku. Berkas lalu menempuh lagi shortlist, penetapan, dan LA baru (versi 1 untuk penempatan baru); Kaprodi harus mencatat CPL lagi untuk kandidat yang baru. LA yang belum selesai ditandatangani pada penempatan lama dibiarkan, tetapi tidak bisa ditandatangani lagi.
- **Batasan**: tanda tangan adalah persetujuan elektronik internal (siapa, kapan, hash isi). Integrasi tanda tangan elektronik resmi (layanan M0) belum ada.

## Matching di frontend (M5, irisan F)

- `GET /api/matching/berkas?tahap=shortlist|penetapan|la` (bawaan `shortlist`, perilaku lama utuh): aksi M5 bersifat `hanya_modul` dan tidak muncul di Inbox, jadi tiap pihak menemukan pekerjaannya di antrean ini, disaring cakupan (Staf dan Kepala semua; Kaprodi hanya prodinya; PIC Mitra hanya penempatan di mitranya). Peran di luar tabel tiap tahap mendapat 403.
- Halaman `/modul/matching` (F1: daftar Learning Agreement menunggu tanda tangan, dengan penanda giliran Anda). Kartu **Preferensi lowongan** (mahasiswa Eligible atau Matching) dan kartu **Learning Agreement** (tanda tangan sesuai giliran, persetujuan data pribadi bagi mahasiswa) berada di halaman berkas yang sudah ada. Frontend hanya mengirim data dan aksi, tidak pernah status; tombol hanya petunjuk, server tetap memeriksa.
- **F2 (alur penuh di antarmuka)**: `/modul/matching` memakai tab menurut peran (Staf dan Kepala: shortlist, penetapan, LA; Kaprodi: penetapan, LA; PIC Mitra: Kandidat, LA). Di halaman berkas: **Panel Matching** (Staf dan Kepala, berkas `matching`: preferensi, rekomendasi berskor, kirim shortlist, keputusan mitra), **Kartu Penempatan** (berkas `diterima_mitra`: Kaprodi mencatat kesesuaian CPL, Staf dan Kepala membaca, Kepala menetapkan), dan tombol **Buat amandemen** (Staf, LA berlaku). Tab **Kandidat** PIC Mitra tidak memuat IPK, SKS, nilai, atau NIM; unduh CV dan portofolio memakai hook bersama `useUnduhDokumen` (tautan 5 menit).
- `GET /api/matching/berkas/{id}/catatan-cpl` kini memuat blok `lowongan` kandidat yang diterima, supaya Kaprodi dapat menilai kesesuaian CPL.
- Pemeriksaan visual dengan database sekali pakai `immersion_e2e` (setelah `npm run e2e:siapkan`) dan data uji yang digerakkan lewat API sungguhan.

## Gate dan keputusan pimpinan (M10, irisan A sampai D)

- **Gate yang aktif**: Eligibility dan Placement. Program Readiness (butuh siklus status Program) dan Completion (butuh logbook, laporan, kasus) ditambahkan bersama modul pemiliknya lewat kerangka yang sama. KRS dan status biaya pada paket Placement ditampilkan sebagai "belum tersedia", tidak dinilai.
- **Paket** disusun otomatis (`POST /api/gate/paket {jenis, periode_id, susulan}`) dari kriteria server (`gate/kriteria.rs`): Eligibility menghitung ulang syarat dari SIAKAD; Placement mensyaratkan penempatan aktif dan LA berlaku bertiga tanda tangan. Berkas tidak layak tidak ikut dan dilaporkan beserta alasannya. Satu paket utama per gate dan periode; susulan hanya setelah paket utama ditetapkan.
- **Rantai keputusan** lewat satu pintu `POST /api/gate/paket/{id}/aksi` (`ajukan`, `rekomendasikan`, `kembalikan`, `tetapkan`); status tidak pernah dikirim klien. Dekan memberi catatan lewat `POST .../catatan` (bukan persetujuan). Penetap (Rektor atau WR Akademik) dikonfigurasi Rektor (`PUT /api/gate/konfigurasi/{jenis}`, tercatat di audit) dan dibekukan saat paket diajukan; bila WR yang menetapkan, langkah rekomendasi dilewati. Penyusun, pengaju, dan perekomendasi tidak boleh menetapkan paket yang sama.
- **Penetapan** satu transaksi: hitung ulang kriteria, nomor SK dari server (`SK/GATE-ELIG/2026/0001`), lalu status semua berkas dipindahkan lewat `jalankan_aksi_dalam` (`Pemicu::Gate` membawa peran penetap). Eligibility yang dicoret menjadi `tidak_lolos` dengan alasan; Placement yang dicoret tetap di Tahap 4 dan masuk paket susulan.
- **SK PDF**: `GET /api/gate/paket/{id}/sk.pdf` (paket `ditetapkan`; Biro, WR Akademik, Rektor), dibangkitkan dari data keputusan dengan `pdf-writer` (tata letak di `gate/pdf.rs`), deterministik, setiap unduhan masuk audit. Helvetica bawaan PDF: aksara di luar WinAnsi diganti `?`. Tanpa tanda tangan gambar atau stempel.
- **Frontend** `/modul/gate`: tab Paket (daftar dengan penanda "Menunggu Anda", dialog Susun paket yang menampilkan berkas belum masuk) dan Penetap gate (hanya Rektor mengubah); `/modul/gate/paket/:id` memuat isi paket, tindakan menurut peran, dan tautan Unduh SK. Menu `gate` kini juga untuk Staf Biro.
- e2e (irisan E): spek 04 (Gate Eligibility) dan 06 (Gate Placement, delegasi ke WR) menjalankan alur penuh lewat antarmuka dan menggantikan seed pengganti Gate.

## Pelaksanaan: logbook dan laporan (M6, irisan A sampai E)

- **Logbook mingguan** (Senin sampai Minggu) hanya dibuat dan diisi mahasiswa pemilik berkas (`PUT /api/pelaksanaan/berkas/{id}/logbook/{minggu}`); tidak ada endpoint pembuatan untuk peran lain. Minggu diturunkan dari penempatan aktif (`belum_diisi` bukan baris). Draf membawa `versi` (penguncian optimistis, 409 bila berubah dari perangkat lain). Jam kegiatan menunggu presensi (Prompt 12) dan tidak bisa diisi manual. Bukti: PDF/PNG/JPEG, maksimal 5 MB, maksimal 5 per logbook.
- **Rantai** lewat `POST /api/pelaksanaan/logbook/{id}/aksi`: `ajukan` (mahasiswa) → `konfirmasi` (Mentor penempatan aktif) → `validasi` (Dosen berkas, bukan orang yang sama; lalu terkunci). `kembalikan` (alasan wajib) oleh Mentor saat diajukan atau Dosen saat dikonfirmasi; ajukan ulang selalu mulai dari Mentor. Tidak ada aksi tolak dan tidak ada tindakan atas nama.
- **Laporan berkala**: slot (jenis, nomor) diturunkan dari `aturan_skema.jenis_laporan` (entri "Logbook" dilewati); blok 7, 14, atau 28 hari dari Senin pertama penempatan, atau satu slot untuk "sekali". Unggah (`POST /api/pelaksanaan/berkas/{id}/laporan?jenis=&nomor=`) adalah pengajuan; `periksa` (Mentor), `terima` (Dosen), `kembalikan` (alasan wajib) lewat `POST /api/pelaksanaan/laporan/{id}/aksi`. Dokumen tersimpan per versi dan tidak pernah ditimpa. Unduh lewat tautan bertanda tangan 5 menit dan tercatat di audit.
- **Tenggat** dari waktu server: Senin 23.59 WIB sesudah periode berakhir; lewat tenggat hanya penanda `terlambat`. Antrean pemeriksa (`GET /api/pelaksanaan/antrean`) diturunkan saat dibaca, jadi ikut pindah saat PIC mengganti Mentor; umur 7, 10, dan 14 hari hanya ditampilkan (pekerja eskalasi ada di Prompt 13).
- **Antrean pemeriksa** (irisan E): Mentor dan Dosen membuka `/modul/pelaksanaan` (daftar tugas gabungan, terlama dulu, badge tahap 7/10/14 hari) lalu halaman tinjauan hanya-baca (`/modul/pelaksanaan/tinjau/logbook/:berkasId/:minggu` dan `.../laporan/:berkasId/:laporanId`); tombol aksi mengikuti flag `boleh_*` dari server. e2e spek 07 menjalankan rantai penuh, diawali penunjukan pembimbing lewat layar Staf Biro. `seeds/e2e_m6.sql` hanya menggeser tanggal mulai penempatan 14 hari agar ada minggu logbook.
- **Penunjukan Pembimbing** (hanya Staf Biro, untuk semua prodi; Kaprodi tidak; `/modul/berkas/pembimbing`): `GET /api/pembimbing` (berkas semua prodi tanpa atau sudah punya pembimbing, plus dosen pilihan dan jumlah bimbingan aktif) dan `POST /api/pembimbing` dengan aksi `tunjuk_pembimbing` atau `ganti_pembimbing` (alasan wajib), 1 sampai 50 berkas dalam satu transaksi, dari Eligible sampai Berjalan termasuk Intervensi. Dosen harus berperan `dosen_pembimbing` aktif di prodi mahasiswa. Status berkas tidak berubah, jadi aturannya ada di `workflow/pembimbing.rs`, bukan `transisi_berkas`; tiap berkas tercatat di `riwayat_status` dan `jejak_audit`. Antrean Dosen ikut pindah karena diturunkan saat dibaca; umur tugas tidak direset. Inbox Staf Biro memperingatkan berkas Berjalan atau Intervensi tanpa pembimbing aktif; pembimbing yang perannya dicabut ikut dihitung dan diganti lewat `ganti_pembimbing`. Kunjungan terjadwal dan kasus milik dosen lama tidak ikut dipindahkan.
- **Frontend** `/modul/pelaksanaan` (mahasiswa): tab Logbook (kartu per minggu dengan badge dan penanda terlambat) dan Laporan; `/modul/pelaksanaan/logbook/:minggu` adalah form satu minggu (halaman penuh, mobile-first). Draf yang belum tersimpan ke server disimpan di `localStorage` perangkat (hanya teks isian dan versi dasar) dan bisa dikirim saat daring; bila versi server berubah, pengguna memilih "Pakai isian server" atau "Timpa dengan draf saya". Biro Immersion, Kaprodi, dan PIC Mitra melihat daftar mahasiswa yang sedang berjalan; Biro dan Kaprodi membuka logbook dan laporannya di `/modul/pelaksanaan/berkas/:berkasId` (hanya membaca). e2e `08b-menu-biro.spec.ts`.

## Presensi foto berlokasi (M6, irisan A sampai E)

Baru fondasi; endpoint absen menyusul. Yang sudah ada: migrasi `20261118000012_presensi.sql` dan modul `modules/presensi/`.

- **Perhitungan murni** (`geo.rs`, `jadwal.rs`, tanpa basis data dan tanpa jam sistem): jarak haversine, penilaian "Sesuai titik" / "Di luar titik" (titik terdekat, radius inklusif, akurasi GPS maksimal 50 m), dan jadwal kerja WIB.
- **Jadwal kerja**: PIC Mitra mengisi `jadwal_kerja` di lowongan (hari 1 sampai 7 dan jam `HH:MM`; kosong = belum ditetapkan). Nilainya disalin beku ke Learning Agreement saat LA dibuat; mengubah jadwal sesudahnya hanya lewat amandemen LA.
- **Persetujuan lokasi** dicatat pada tanda tangan mahasiswa (`persetujuan_lokasi`), terpisah dari persetujuan data pribadi; keduanya wajib (422). Tanda tangan yang sudah ada tidak diubah: mahasiswa yang menandatangani sebelum migrasi ini harus menyetujui ulang lewat amandemen LA sebelum bisa absen.
- **Tabel `presensi` dan `izin_presensi`** dijaga trigger: presensi tidak bisa diubah atau dihapus setelah terkirim (hanya keputusan Mentor sekali dari `menunggu`, dan penanda foto sudah dihapus sekali); izin hanya diputuskan sekali dari `diajukan`; satu presensi per jenis per hari, satu izin berlaku per hari.

- **Persentase per program**: `GET /api/presensi/ringkasan` (hanya Biro Immersion) dan menu Presensi. Perhitungannya satu dengan peringatan dini kehadiran (`monitoring::peringatan`): hari hadir tervalidasi dibagi hari kerja menurut LA, sampai kemarin.

### Irisan B: absen, kalender, dan foto

- `POST /api/presensi/berkas/{id}/absen?jenis=masuk|pulang&latitude=&longitude=&akurasi_m=`: isi permintaan berupa foto mentah (JPEG atau PNG saja, maksimal 5 MB). Hanya mahasiswa pemilik berkas; tidak ada absen atas nama dan tidak ada jalur lain. Tanggal dan jam hanya dari `now()` basis data; waktu apa pun dari klien (query, header) diabaikan.
- Syarat (semuanya 409 dengan cara memperbaiki): berkas berjalan, penempatan aktif, LA berlaku dengan persetujuan lokasi dan jadwal kerja, dalam jam kerja (WIB), tidak ada izin sakit/izin hari itu, pulang hanya sesudah masuk, satu kali per jenis per hari.
- Pembanding: lokasi Izin Lokasi Lain yang disetujui hari itu, selain itu titik absen yang sudah diverifikasi Staf Biro. "Di luar titik" tetap tercatat dan berstatus `menunggu` konfirmasi Mentor (irisan C).
- **Kode di layar tempat magang** (`modules/presensi/kode.rs`): `GET /api/presensi/kode` hanya untuk Mentor dan PIC mitra itu, ditampilkan di `/modul/presensi/kode` sebagai QR dan enam karakter. Kode dihitung dari `mitra.rahasia_absen` dan jam server (berganti tiap 30 detik, diterima 90 sampai 120 detik), tidak disimpan. Absen mengirimnya sebagai `kode`: cocok = lolos, kosong = tercatat dan menunggu Mentor (`sebab: tanpa_kode`), salah atau lewat = 422 tanpa tercatat. Tidak diminta pada hari Izin Lokasi Lain.
- `PUT /api/lowongan/{id}/kode-absen {wajib, alasan}` (hanya Staf Biro, tercatat di audit): membebaskan atau mewajibkan kode untuk satu lowongan. Bawaannya wajib.
- **Pemeriksaan foto acak**: `PRESENSI_CEK_ACAK_PERSEN` (bawaan 10, 0 sampai 100) dari absen yang lolos dipilih acak dan menunggu Mentor (`sebab: cek_acak`). Kehadiran sah = `konfirmasi` bernilai `tidak_perlu` atau `dikonfirmasi`, bukan `hasil`.
- `GET /api/presensi/berkas/{id}?bulan=YYYY-MM`: kalender bulan itu, jadwal kerja, dan keadaan tombol hari ini (hanya untuk pemilik). Pembaca: pemilik, Mentor, Dosen, Kaprodi, Staf Biro, Kepala Biro, dibatasi cakupan berkas.
- `GET /api/presensi/{id}/foto`: tautan 5 menit hanya untuk Mentor, Dosen Pembimbing, dan Biro Immersion dalam cakupannya (Kaprodi dan pemilik tidak). Dicatat di audit; sesudah masa simpan dijawab 410.
- Audit tidak memuat koordinat mentah; koordinat hanya ada pada baris presensi.

### Irisan C: keputusan Mentor dan izin

- `POST /api/presensi/{id}/aksi` (`konfirmasi` atau `tolak` + alasan): hanya Mentor pada penempatan aktif berkas itu, hanya dari `menunggu`. Absen sesuai titik tidak punya aksi. Yang ditolak tidak dihitung hadir dan tidak ada absen susulan.
- Izin Lokasi Lain: `POST /api/presensi/berkas/{id}/izin-lokasi` (JSON; harus sesudah hari ini, paling jauh 30 hari, pada hari kerja menurut LA). Sakit atau Izin: `POST /api/presensi/berkas/{id}/izin-bukti?jenis=&tanggal=&keterangan=` dengan bukti PDF/PNG/JPEG sebagai isi mentah (hari ini sampai 3 hari ke belakang, hari itu belum punya presensi). Dua endpoint terpisah karena bentuk isinya berbeda dan baris izin tidak bisa diubah, jadi bukti harus ada sejak dibuat.
- `POST /api/presensi/izin/{id}/aksi` (`setujui` atau `tolak` + alasan): hanya Mentor, hanya dari `diajukan`; yang ditolak boleh diajukan lagi untuk hari yang sama. `GET /api/presensi/izin/{id}/bukti`: tautan 5 menit untuk Mentor, Dosen, dan Biro saja (bukti sakit adalah data kesehatan), dicatat di audit.
- Izin Lokasi Lain yang disetujui menjadi pembanding absen hari itu menggantikan titik absen.
- Antrean Mentor memakai `GET /api/pelaksanaan/antrean` yang sama (jenis `presensi` dan `izin`, hanya untuk Mentor), diturunkan saat dibaca sehingga ikut pindah saat Mentor diganti. Tenggat 3 hari kerja (Senin sampai Jumat); hari libur nasional tidak dikenali karena tidak ada datanya. Hanya penanda: tidak ada keputusan otomatis.

### Irisan D: layar presensi

- **Mahasiswa**: tab Presensi di `/modul/pelaksanaan`. Kartu "Absen hari ini" (tombol aktif hanya sesuai `hari_ini` dari server), dialog absen dengan kamera depan (`getUserMedia`), lokasi sekali saat foto diambil (`enableHighAccuracy`), foto dikompres di klien (sisi terpanjang 1280 px, JPEG 0,7), peta titik dan posisi sebelum kirim, lalu kalender kehadiran bulanan dan dialog Ajukan izin. Tidak ada `<input type="file">` pada dialog absen; waktu tidak pernah dikirim.
- **Mentor dan Dosen**: `/modul/pelaksanaan/kehadiran/:berkasId` (dari kartu antrean atau tautan "Lihat kehadiran mahasiswa" di tinjauan logbook): peta titik, kalender, foto per absen (tautan 5 menit, tidak disimpan), dan khusus Mentor tombol Konfirmasi/Tolak absen serta Setujui/Tolak izin. Dosen hanya membaca. Server tetap memeriksa peran, status, dan cakupan.
- **PIC Mitra**: editor jadwal kerja di form lowongan (buat dan ubah). Form edit kini selalu mengirim `jadwal_kerja` karena `PUT` mengosongkannya bila tidak dikirim.
- `GET /api/presensi/berkas/{id}` kini memuat `titik` (titik absen terverifikasi) untuk peta.
- Kamera dan geolokasi hanya jalan di konteks aman (HTTPS atau `localhost`). Ubin peta dari tile.openstreetmap.org, jadi CSP produksi perlu mengizinkannya. Kontrol zoom peta dibesarkan ke 44 px; tautan atribusi Leaflet/OpenStreetMap tetap kecil (kewajiban atribusi).
- Belum ada layar Biro dan Kaprodi untuk persentase kehadiran per program (menunggu Gate Completion); peringatan kehadiran rendah ada di modul Monitoring.

### Irisan E: masa simpan, jam logbook, dan e2e

- **Penghapusan otomatis** (`jobs/presensi.rs`): foto presensi dan bukti izin (data kesehatan) dihapus dari penyimpanan setelah `PRESENSI_MASA_SIMPAN_HARI` (bawaan 365, rentang 30 sampai 3650) sejak berkas masuk `direkognisi` atau `ditutup`. Berjalan sekali saat server mulai lalu tiap 6 jam, idempoten, `FOR UPDATE SKIP LOCKED`, pelaku sistem di audit. Baris presensi dan izin tetap; hanya penanda `foto_dihapus_pada` / `bukti_dihapus_pada` (sekali) yang diisi, dan foto atau bukti yang dihapus dijawab 410. Tahap rekognisi belum ada, jadi di produksi belum ada yang terhapus sampai berkas mencapai tahap itu.
- **Jam logbook** (`jam`, `jam_tersedia`): jumlah selisih absen pulang dan masuk per hari dalam minggu itu, hanya dari presensi sesuai titik atau dikonfirmasi Mentor; hari yang hanya punya masuk atau pulang tidak dihitung, istirahat tidak dipotong. Dihitung saat dibaca (bukan disalin), jadi konfirmasi Mentor yang menyusul setelah logbook divalidasi ikut mengubah angkanya.
- **e2e** `08-presensi-foto-berlokasi.spec.ts`: kamera dan lokasi palsu Playwright (argumen peluncur di `playwright.config.ts`, `masukDenganPerangkat` di `bantu.ts`); seed `e2e_m6.sql` memberi lowongan jadwal kerja sepanjang pekan dan satu titik absen terverifikasi. Bukan perangkat nyata.

## Monitoring, kasus, dan notifikasi (M7, irisan A sampai F)

Modul `modules/monitoring/` (kasus, kunjungan, progress report, peringatan dini), pekerja di `jobs/notifikasi.rs`, pembangkit di `jobs/pengingat.rs`, dan layar di `frontend/src/features/monitoring/`.

### Irisan A: kasus

- Tiket dengan satu penanggung jawab menurut RACI: akademik = Kaprodi prodi mahasiswa, nonakademik = Biro Kemahasiswaan, mitra = Biro Kerja Sama. Alur: Dibuka, Ditriase (Staf Biro menetapkan jenis dan penanggung jawab), Ditangani (penanggung jawab), Selesai (Staf Biro mencatat tindakan), Ditutup (penanggung jawab). Staf Biro berperan R dan penanggung jawab berperan A; spesifikasi menyebut Kepala Biro menutup kasus, tetapi RACI memberi A per jenis dan itu yang diikuti (sama dengan seed `transisi_berkas`).
- Eskalasi hanya menaikkan `tingkat` ke 2: kasus tetap satu dan penanggung jawab tidak berpindah (dijaga trigger). Satu kasus berjalan per berkas per jenis.
- Triase dapat memindahkan berkas ke Intervensi; menutup kasus mengembalikannya ke Berjalan. `pindah_tempat` hanya lewat penanggung jawab kasus, dari Intervensi, Ditempatkan, atau LA Lengkap, dan menutup kasus di transaksi yang sama (`pindah_tempat_dalam`).
- Terlihat oleh Staf dan Kepala Biro, pembuka, penanggung jawab, mahasiswa pemilik berkas, dan Dosen Pembimbing berkas. Mentor hanya bila ia pembukanya; Kaprodi hanya bila penanggung jawab.

### Irisan B: kunjungan, berita acara, dan progress report

- Kunjungan ke satu berkas atau satu mitra, dijadwalkan Staf Biro dengan petugas Staf atau Dosen Pembimbing berkas. Hanya petugas yang menyelesaikan (mulai hari kunjungan) dengan berita acara; lampiran opsional (PDF, PNG, JPEG, maksimal 5 MB, nama acak, tautan 5 menit, unduhan tercatat). Ubah jadwal berarti batalkan lalu buat baru. Isi berita acara hanya untuk Staf, Kepala Biro, petugas, Dosen berkas, dan Kaprodi prodi; Mentor, PIC Mitra, dan mahasiswa hanya melihat jadwal.
- Progress report bulanan Mentor (nilai formatif 0 sampai 100, ringkasan, catatan): koreksi menjadi versi baru, versi lama tidak berubah (trigger). Mahasiswa tidak melihat nilai formatif. Bulan yang sudah lewat tanpa laporan muncul sebagai tugas `progress_report` di antrean Mentor.

### Irisan C: peringatan dini

- Diturunkan saat dibaca dari logbook yang lewat tenggat dan belum diajukan, nilai formatif terbaru, dan kehadiran tervalidasi (hari wajib menurut jadwal LA sampai kemarin; izin sakit atau izin yang disetujui dikeluarkan; dinilai setelah 5 hari kerja). Ambang per periode (`ambang_peringatan`, bawaan 2, 60, 75) diatur Kepala Biro dan tercatat di audit.

### Irisan D: pekerja notifikasi

- `antrean_notifikasi` tetap satu-satunya tempat kejadian dicatat; `pengiriman_notifikasi` unik per (notifikasi, penerima, kanal). Pekerja dua tahap, keduanya `FOR UPDATE SKIP LOCKED`: memecah penerima beralamat peran menjadi orang dengan menyaring cakupan berkas, lalu mengirim satu baris per transaksi. Gagal dicoba lagi dengan jeda 2, 4, 8, 16 menit, lalu gagal permanen pada percobaan kelima. Dua pekerja serentak tidak pernah mengirim pesan yang sama dua kali; bila proses mati sesudah pesan keluar tetapi sebelum commit, pesan bisa terkirim ulang (tanpa kunci idempotensi di penyedia, celah ini tidak bisa ditutup).
- Kanal menurut jenis (`kanal_untuk`): pengingat logbook lewat WhatsApp, kasus dan kunjungan lewat email, peringatan dini hanya di aplikasi. Setiap pesan memuat tautan ke aplikasi (`FRONTEND_ORIGIN` + `tautan`, jalur dalam aplikasi saja) dan tidak pernah memuat token atau aksi.
- Email lewat `PengirimEmail` yang sama dengan OTP mitra; SMTP (`lettre`) aktif bila `SMTP_HOST`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_DARI` terisi semua (`SMTP_PORT` bawaan 587; 465 = TLS langsung). WhatsApp lewat antarmuka `PengirimWhatsapp`; implementasi awal hanya mencatat nomor tersamar ke log. `PUT /api/saya/whatsapp` mengisi nomor milik sendiri dengan persetujuan (UU 27/2022). SMTP sungguhan belum diuji karena belum ada server SMTP; yang teruji otomatis adalah server tiruan di tes backend dan Mailpit di e2e.
- **Email lewat SMTP:** TLS dengan verifikasi sertifikat publik selalu wajib (`SMTP_TLS=wajib`, bawaan; 465 = TLS langsung, port lain STARTTLS). `SMTP_TLS=tanpa` hanya untuk development dan membuat backend menolak start di production. Tiap pesan punya `Date` dan `Message-ID` berdomain `SMTP_DARI` (Message-ID baru setiap kirim, jadi kirim ulang belum bisa dikenali penerima). `/api/health` memuat `email: siap|tidak_dikonfigurasi`; production tanpa SMTP juga menulis peringatan di log. Uji kirim: `immersion-backend --uji-email <alamat>`. Untuk mencoba lokal, Mailpit (kotak masuk http://127.0.0.1:8025; pengaturannya ada di `backend/.env.example`).

### Irisan E: pengingat dan eskalasi

- `jobs/pengingat.rs`, tiap 5 menit, idempoten lewat `kunci_dedup` dan constraint unik: pengingat logbook Senin 12.00 sampai 23.59 WIB (tanpa mengejar hari lain); eskalasi tugas pemeriksa hari ke-10 (PIC Mitra untuk giliran Mentor, Kaprodi untuk giliran Dosen) dan hari ke-14 (kasus otomatis jenis `mitra` atau `akademik`, pelaku sistem); peringatan dini dicatat sejak pertama terdeteksi (`peringatan_tercatat`), diberitahukan sekali, ditutup saat membaik, dan dieskalasi sekali ke Kepala Biro setelah 2 hari kerja; kasus `dibuka` atau `ditriase` tanpa respons 2 hari kerja naik ke tingkat 2. Hari libur nasional tidak dikenali.

### Irisan F: layar

- Satu tab bar tautan di modul Monitoring: `/modul/monitoring` (kasus; mahasiswa melaporkan masalah dari sini), `/kasus/:id`, `/kunjungan`, `/kunjungan/:id`, `/peringatan`, `/pengaturan` (ambang), `/progress-report/:berkasId`; serta `/pengaturan` (nomor WhatsApp, tautan di header). Tombol hanya dari `aksi_tersedia` server dan frontend tidak pernah mengirim status. Kasus dibuka dari konteksnya (peringatan dini, kartu antrean pemeriksa) karena selalu menyangkut satu berkas; kunjungan ke berkas dijadwalkan dari peringatan atau detail kasus, ke mitra dari halaman Kunjungan.
- Antrean Mentor dan Dosen: label eskalasi dibedakan per peran, tugas progress report mengarah ke formulirnya, dan setiap kartu punya "Laporkan masalah". Notifikasi kasus dan kunjungan membawa tautan ke halamannya.
- Menu `monitoring` kini juga untuk Mahasiswa (melaporkan masalah). PIC Mitra belum punya layar jadwal kunjungan (server mengizinkannya).
- e2e `09-monitoring-kasus-kunjungan-peringatan.spec.ts` (bergantung pada spek 04 sampai 08).
- Belum ada: layar pemantauan pengiriman notifikasi yang gagal, dan layar Biro atau Kaprodi untuk persentase kehadiran per program (menunggu Gate Completion).

## Asesmen, rekognisi, dan keuangan (M8 dan M11, irisan A sampai E)

Modul `modules/keuangan/` dan `modules/asesmen/` (penilaian, rekognisi, koreksi), ekspor SIAKAD di `integrations/siakad_sink.rs`, impor keuangan di `jobs/keuangan.rs`, dan layar di `frontend/src/features/asesmen/` dan `features/keuangan/`.

### Irisan A: keuangan (M11)

- Biro Keuangan menetapkan komponen biaya per program (rupiah penuh), menerbitkan tagihan untuk berkas yang sudah ditempatkan, dan mengonfirmasi lunas. Tagihan, jumlahnya, dan pelunasan tidak dapat dihapus atau dibalik (trigger).
- **Satu pintu status lunas:** `tagihan::tandai_lunas` dipakai konfirmasi Biro Keuangan dan impor sistem keuangan (`SumberKeuangan`, sumber saat ini CSV `nim,komponen,status` di `KEUANGAN_CSV_DIR`, kosong = job tidak berjalan). Modul lain hanya membaca `status_keuangan`. Berkas lunas bila semua komponen biaya programnya sudah ditagihkan dan lunas; program tanpa komponen dianggap tanpa biaya, dan menerbitkan tagihan tidak dapat dilewati.

### Irisan B: penilaian per semester (M8)

- Rubrik dan bobot dibaca dari Aturan Skema program berkas (tidak ada percabangan per skema). Tiap komponen punya `penilai`: `dosen` (bawaan) atau `mentor`; nama komponen unik. Skala huruf ada di tabel `skala_nilai` (A mulai 85, A- 80, B+ 75, B 70, B- 65, C+ 60, C 55, D 40) dan hanya berubah lewat migrasi.
- Penilaian dibuat otomatis pada skor pertama: Dibuka, Komponen Terisi (otomatis saat semua komponen punya skor), Ditetapkan (Kaprodi prodi mahasiswa; nilai berbobot dihitung server), Terposting. Skor append-only: koreksi sebelum ditetapkan menjadi versi baru. Mahasiswa tidak melihat rincian skor; Mentor hanya komponennya.

### Irisan C: rekognisi 40 SKS

- Mata kuliah konversi dibaca dari Learning Agreement yang berlaku (hasil `pemetaan_sks` yang disahkan). Kesiapan, ditulis satu kali di `rekognisi::kesiapan`: kedua semester ditetapkan, status lunas, dan total tepat 40 SKS. Nilai akhir adalah rata-rata dua nilai semester; setiap mata kuliah menerima nilai akhir yang sama.
- BAA memposting dalam satu transaksi: aksi workflow `rekognisi` (hanya lewat modul, tidak lewat endpoint aksi umum), baris `rekognisi` (append-only), pengiriman lewat trait `SiakadSink`, dan penguncian kedua penilaian. Implementasi awal `EksporBerkas` menulis `rekognisi-<periode>-<nim>.csv` ke `SIAKAD_EKSPOR_DIR` (kosong = posting dijawab 503 dengan petunjuk). Bila pengiriman gagal, tidak ada yang berubah.
- Celah yang tidak dapat ditutup: bila proses mati sesudah berkas tertulis tetapi sebelum commit, berkas ekspor ada tanpa status terposting; nama berkas deterministik, jadi posting ulang menimpanya. Sel CSV yang diawali `=`, `+`, `-`, atau `@` dinetralkan.

### Irisan D: Koreksi Nilai

- Satu-satunya jalan mengubah nilai yang sudah terposting. Kaprodi mengajukan perubahan skor beserta alasan; BAA memutus, dan orangnya tidak boleh sama dengan pengaju. Satu koreksi terbuka per berkas.
- Bila disetujui: skor menjadi versi baru, nilai semester dan nilai akhir dihitung ulang, rekognisi versi berikutnya dibuat untuk seluruh mata kuliah (mengikuti rekognisi yang sudah terposting, bukan LA sekarang) dan dikirim ulang; berkas ekspor koreksi bernama `...-koreksi2.csv` agar berkas lama tidak tertimpa. Pagar basis data hanya terbuka untuk penulisan yang menunjuk koreksi berstatus disetujui untuk berkas yang sama.
- Keterbatasan: nilai yang sudah ditetapkan tetapi belum diposting tidak dapat dikoreksi lewat aplikasi (spesifikasi hanya mengatur Koreksi Nilai setelah posting).

### Irisan E: layar

- Modul Asesmen (`/modul/asesmen`): beranda berkas per peran (Dosen, Mentor, Kaprodi, mahasiswa, pengelola), halaman berkas (`/berkas/:id`) dengan penilaian dua semester, rekognisi, tagihan, dan pengajuan koreksi, daftar rekognisi (`/rekognisi`), serta daftar dan detail koreksi (`/koreksi`). Modul Keuangan (`/modul/keuangan`): komponen biaya, terbitkan tagihan, dan konfirmasi lunas; Staf, Kepala Biro, dan BAA hanya membaca. Editor Aturan Skema memilih penilai per komponen rubrik.
- Tombol hanya dari `aksi_tersedia` atau `boleh_*` server; frontend hanya mengirim aksi dan skor, tidak pernah status atau nilai berbobot. `GET /api/asesmen/berkas` dan `GET /api/keuangan/program` adalah jalur baca ringkas agar peran tanpa akses ke Aturan Skema tetap dapat menemukan datanya.
- e2e `10-asesmen-rekognisi-keuangan.spec.ts` (bergantung pada spek 04 sampai 09; `SIAKAD_EKSPOR_DIR` diarahkan ke folder sementara). Gate Completion belum punya antarmuka, sehingga spek menaikkan berkas ke Dinilai lewat SQL (helper `sql` di `e2e/bantu.ts`); semua yang diuji tetap lewat antarmuka.
- Belum ada: Gate Completion dan aksi `tutup`, tugas penilaian di antrean Dosen dan Mentor dengan tenggat 10 hari kerja (belum ada pemicu waktunya), dan layar pemantauan kegagalan ekspor SIAKAD.

## Pemeriksaan sebelum komit

```bash
cd backend && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && npm run lint && npm run test && npm run build
```

CI juga menjalankan `cargo audit` (di `backend/`) dan `npm audit --omit=dev --audit-level=high` (di `frontend/`). Nomor peringatan yang dikecualikan beserta alasan dan syarat tinjaunya ada di `backend/.cargo/audit.toml`; peringatan baru tetap menggagalkan CI.

Setelah mengubah endpoint backend, jalankan backend lalu `npm run gen:api` di `frontend/` dan komit `src/api/schema.d.ts`.
