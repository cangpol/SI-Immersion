# RUNBOOK Portal Immersion UPITRA (untuk Biro IT)

Panduan singkat menjalankan dan merawat produksi. Semua perintah dijalankan dari **root repositori** di server.
Untuk menyingkat, simpan alias ini (jangan lupa `--env-file`, tanpa itu variabel wajib dianggap kosong):

```bash
alias immersion='docker compose --env-file deploy/.env.prod -f deploy/docker-compose.prod.yml'
```

## 1. Gambaran

| Layanan | Fungsi | Dibuka ke internet? |
| --- | --- | --- |
| `caddy` | satu-satunya pintu: HTTPS otomatis, menyajikan frontend, meneruskan `/api` dan subdomain berkas | ya, port 80 dan 443 |
| `backend` | API (`PROSES=api`) | tidak |
| `worker` | pekerjaan terjadwal: notifikasi, pengingat, impor SIAKAD/keuangan, penghapusan foto lewat masa simpan (`PROSES=pekerja`) | tidak |
| `migrasi` | menerapkan migrasi basis data lalu selesai | tidak |
| `postgres` | basis data (PostgreSQL 17) | tidak |
| `minio` | penyimpanan berkas (S3-kompatibel), konsol web dimatikan | hanya lewat Caddy, GET saja |
| `minio-init` | membuat bucket privat dan akun layanan aplikasi, lalu selesai | tidak |
| `cadangan` | `pg_dump` harian dan salinan berkas MinIO | tidak |

Jaringan `dalam` tidak punya jalur keluar; hanya `caddy`, `backend`, dan `worker` juga berada di jaringan `luar` (sertifikat,
SSO, SMTP). Semua kontainer berjalan tanpa root dan tanpa hak tambahan.

## 2. Prasyarat server (satu kali)

1. Linux dengan **Docker Engine** dan **Docker Compose v2**; minimal 2 vCPU, 4 GB RAM, 40 GB disk (sisakan ruang untuk cadangan).
2. **DNS**: dua nama menunjuk ke server ini, mis. `immersion.upitra.ac.id` dan `berkas.immersion.upitra.ac.id`.
3. **Firewall**: buka hanya 80/tcp, 443/tcp, dan 443/udp (HTTP/3). Port 5432 dan 9000 TIDAK dibuka.
4. **Jam server** disinkronkan (NTP). Waktu aplikasi diambil dari server.
5. **Daftarkan aplikasi di SSO kampus** (OpenID Connect) dengan redirect URL
   `https://<DOMAIN_APLIKASI>/api/auth/oidc/callback`, lalu catat issuer, client id, dan client secret.

## 3. Pasang pertama

```bash
git clone https://github.com/cangpol/SI-Immersion.git && cd SI-Immersion
cp deploy/.env.prod.example deploy/.env.prod
chmod 600 deploy/.env.prod
# isi SEMUA nilai GANTI_*; buat kata sandi dengan: openssl rand -hex 24
immersion build            # beberapa menit: Rust dan MinIO dibangun dari sumber
immersion up -d
immersion ps               # semua "healthy"; migrasi dan minio-init berstatus "exited (0)"
```

Pemeriksaan:

```bash
curl -fsS https://<DOMAIN_APLIKASI>/api/health          # {"status":"ok"...}
immersion logs migrasi                                    # "Migrasi selesai"
immersion logs minio-init                                 # "MinIO siap: bucket ... privat"
immersion exec cadangan ls -l /cadangan/harian            # cadangan pertama muncul dalam beberapa menit
```

Role basis data (`immersion_migrator`, `immersion_app`, `immersion_sinkron`) dibuat otomatis HANYA saat volume
`postgres_data` pertama dibuat. Mengubah kata sandi di `.env.prod` sesudahnya tidak mengubah role yang sudah ada
(lihat bagian Rotasi rahasia).

### Akun Biro IT pertama (sekali saja)

Pengguna dan peran dikelola di layar **Pengguna dan Peran**, tetapi akun Biro IT pertama harus dibuat lewat SQL karena
belum ada yang bisa memberinya peran. Ganti nama dan email dengan email SSO petugasnya:

```bash
immersion exec -T postgres psql -U immersion_admin -d immersion -v ON_ERROR_STOP=1 \
  -v nama="Nama Petugas" -v email="petugas@kampus.ac.id" <<'SQL'
INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', :'nama', lower(:'email'));
INSERT INTO peran_pengguna (pengguna_id, peran)
SELECT id, 'biro_it' FROM pengguna WHERE lower(email) = lower(:'email');
SQL
```

Saat petugas itu pertama kali masuk lewat SSO dengan email yang sama dan terverifikasi, akunnya tertaut otomatis.
Langkah SQL ini tidak tercatat di `jejak_audit`, jadi catat siapa dan kapan menjalankannya. Segera beri peran Biro IT
kepada **orang kedua** lewat layar (atau impor CSV): tidak seorang pun bisa mengubah perannya sendiri.

Agar mahasiswa bisa masuk pertama kali, data SIAKAD harus memuat kolom `email`, atau `OIDC_KLAIM_NIM` diisi nama klaim
NIM dari SSO.

## 4. Memperbarui versi

```bash
git pull
sed -i "s/^VERSI=.*/VERSI=$(git rev-parse --short HEAD)/" deploy/.env.prod
immersion build
immersion up -d            # migrasi berjalan otomatis sebelum backend dan worker diganti
immersion ps
```

- Migrasi dijalankan oleh layanan `migrasi` dengan role `immersion_migrator`; kata sandi role itu tidak ada di kontainer
  API maupun worker. Bila migrasi gagal, `backend` dan `worker` **tidak naik**, versi lama tetap berjalan. Baca
  `immersion logs migrasi`, perbaiki, lalu `immersion up -d` lagi. Migrasi yang sudah berhasil tidak diulang.
- Cadangan otomatis dibuat harian, tetapi **jalankan cadangan manual sebelum memperbarui**:
  `immersion exec cadangan cadangan.sh sekali`.

### Rollback

Image tiap versi tersimpan dengan tag `VERSI`. Untuk kembali ke versi sebelumnya:

```bash
sed -i "s/^VERSI=.*/VERSI=<tag-lama>/" deploy/.env.prod
immersion up -d --no-build
```

**Rilis kata sandi mitra** (migrasi `20261129000001`): semua akun mitra yang sudah punya kata sandi akan **dipaksa
menggantinya** pada pemakaian berikutnya, juga yang sesinya sedang terbuka. Beri tahu PIC Mitra sebelum memperbarui,
dan pastikan SMTP berfungsi (login dan lupa kata sandi bergantung padanya). Bila kode di-rollback ke versi sebelum
migrasi ini, login mitra tetap jalan, tetapi akun yang diundang selama rollback tidak ditandai wajib ganti.

Rollback kode **tidak membalik migrasi basis data**. Migrasi proyek ini bersifat menambah (tabel dan kolom baru), jadi
versi lama umumnya tetap berjalan di atas skema baru. Bila sebuah migrasi merusak data, pulihkan dari cadangan
(bagian 7) sebelum migrasi itu.

## 5. Sehari-hari

| Perlu | Perintah |
| --- | --- |
| Status | `immersion ps` |
| Log (tanpa query dan cookie di log Caddy) | `immersion logs -f --tail 100 backend` (juga `worker`, `caddy`) |
| Mulai ulang satu layanan | `immersion restart backend` |
| Cek kesehatan manual | `immersion exec backend /immersion-backend --cek-sehat; echo $?` |
| Masuk basis data (superuser) | `immersion exec postgres psql -U immersion_admin immersion` |
| Hentikan semua (data tetap) | `immersion down` |

**Jangan** memakai `down -v`: opsi itu menghapus volume, yaitu seluruh data.

Pekerja notifikasi aman dijalankan lebih dari satu (`FOR UPDATE SKIP LOCKED`), tetapi satu `worker` sudah cukup.
Backend dapat diskalakan: `immersion up -d --scale backend=2` (Caddy membagi beban).

## 6. Impor SIAKAD dan keuangan (opsional)

Bila SIAKAD atau sistem keuangan menyerahkan CSV harian, taruh berkasnya di folder server, lalu di `.env.prod`:

```
IMPOR_SIAKAD=/srv/immersion/impor/siakad        # folder di server (dipasang baca-saja)
SIAKAD_CSV_DIR=/impor/siakad                     # jalur DI DALAM kontainer
IMPOR_KEUANGAN=/srv/immersion/impor/keuangan
KEUANGAN_CSV_DIR=/impor/keuangan
EKSPOR_SIAKAD=/srv/immersion/ekspor/siakad       # tempat berkas rekognisi untuk BAA (tulis)
SIAKAD_EKSPOR_DIR=/ekspor/siakad
```

Folder harus dapat dibaca pengguna uid 65532 (`chown -R 65532:65532 /srv/immersion/ekspor` untuk folder ekspor).
Kosongkan variabel untuk mematikan fitur. `immersion up -d` menerapkan perubahan.

Bila `SIAKAD_CSV_DIR` kosong, BAA atau Biro IT mengunggah CSV di layar **Sinkron SIAKAD** (maks. 5 MB). Bila terisi,
unggahan lewat layar dimatikan agar hanya ada satu jalur masuk.

## 7. Cadangan dan pemulihan

### Yang dicadangkan

Layanan `cadangan` bekerja otomatis setiap hari pukul 02.00 WIB dan sekali saat pertama naik:

- **Basis data**: `pg_dump` format custom, terkompresi, diperiksa dapat dibaca (`pg_restore --list`), dengan checksum
  SHA-256. Disimpan di volume `cadangan_data`: `harian/` (14 terbaru) dan `mingguan/` (8 terbaru, salinan hari Minggu).
- **Berkas MinIO** (dokumen, bukti, foto): disalin ke `cadangan_data/berkas/`. Satu salinan terkini, tanpa riwayat:
  berkas yang dihapus karena melewati masa simpan (UU 27/2022) ikut hilang dari salinan, memang disengaja.

Status: `immersion ps` menandai `cadangan` **unhealthy** bila cadangan sukses terakhir lebih dari 36 jam lalu.
Log: `immersion logs cadangan`. Cadangan manual: `immersion exec cadangan cadangan.sh sekali`.

### WAJIB: salinan di luar server

Volume `cadangan_data` berada di server yang sama, jadi **tidak melindungi dari hilangnya server atau disk**. Jadwalkan
salinan ke penyimpanan lain (mis. rsync ke server kampus atau penyimpanan objek), **dienkripsi** karena berisi data
pribadi mahasiswa:

```bash
V=$(docker volume inspect immersion_cadangan_data --format '{{.Mountpoint}}')
sudo tar -C "$V" -cf - harian mingguan berkas | gpg --symmetric --cipher-algo AES256 -o /mnt/luar/immersion-$(date +%F).tar.gpg
```

(Bagian ini di luar yang dapat disediakan aplikasi; tetapkan pemilik tugasnya di Biro IT.)

### Uji pemulihan (lakukan tiap triwulan, bukan baru saat darurat)

```bash
immersion exec cadangan ls /cadangan/harian
# Pulihkan ke basis data BARU bernama immersion_uji (tidak menyentuh data aktif):
immersion exec -e PGHOST=postgres -e PGUSER=immersion_admin -e PGPASSWORD="$(grep ^POSTGRES_PASSWORD= deploy/.env.prod | cut -d= -f2)" \
  cadangan pulihkan.sh /cadangan/harian/immersion-<stempel>.dump immersion_uji
immersion exec postgres psql -U immersion_admin -d immersion_uji -c "SELECT count(*) FROM berkas_immersion"
immersion exec postgres dropdb -U immersion_admin immersion_uji     # bersihkan setelah selesai
```

### Pemulihan darurat (basis data aktif rusak atau hilang)

1. `immersion stop caddy backend worker` (hentikan penulis; `postgres` dan `minio` tetap hidup).
2. Pulihkan ke basis data baru: perintah `pulihkan.sh` di atas dengan nama `immersion_pulih`. Skrip menolak bila namanya sudah ada.
3. Periksa isi (`SELECT count(*) ...`, `SELECT max(waktu) FROM jejak_audit`).
4. Tukar nama (tidak ada koneksi lain):
   ```bash
   immersion exec postgres psql -U immersion_admin -d postgres \
     -c "ALTER DATABASE immersion RENAME TO immersion_lama" -c "ALTER DATABASE immersion_pulih RENAME TO immersion"
   ```
5. `immersion up -d`. Data sesudah waktu cadangan hilang; beri tahu pengguna. Hapus `immersion_lama` setelah yakin.
6. Berkas MinIO: bila volume `minio_data` hilang, salin kembali dari `cadangan_data/berkas/<bucket>` dengan
   `mc mirror` ke bucket yang dibuat ulang oleh `minio-init`.

Server baru dari nol: pasang (bagian 3) lalu `immersion stop backend worker caddy`, salin cadangan ke volume
`cadangan_data`, dan lakukan langkah 2 sampai 5. Role basis data sudah dibuat saat pasang pertama.

## 8. Rotasi rahasia

| Rahasia | Cara |
| --- | --- |
| Kata sandi role `immersion_app` / `immersion_sinkron` / `immersion_migrator` | `immersion exec postgres psql -U immersion_admin -d immersion -c "ALTER ROLE immersion_app PASSWORD '<baru>'"`, ubah `.env.prod`, `immersion up -d` |
| `S3_SECRET_KEY` (akun aplikasi) | ubah `.env.prod`, `immersion up -d minio-init backend worker cadangan` (minio-init memperbarui akun) |
| `MINIO_ROOT_PASSWORD` | ubah `.env.prod`, `immersion up -d --force-recreate minio minio-init` |
| `OIDC_CLIENT_SECRET` | ubah di IdP dan `.env.prod`, `immersion up -d backend worker` |
| Sesi pengguna (mencabut semua) | `immersion exec postgres psql -U immersion_admin -d immersion -c "DELETE FROM sesi"` |

## 9. Privasi dan keamanan operasional

- **Log**: log Caddy tidak memuat query string, cookie, maupun token (koordinat absen dan kode SSO ada di query). Log
  backend hanya mencatat path. Jangan menambah log akses di sisi lain yang mencatat URL lengkap.
- **Cadangan** berisi data pribadi mahasiswa dan mitra: batasi akses, enkripsi saat disalin keluar, dan hapus
  salinan lama sesuai kebijakan retensi kampus.
- **Jejak audit dan riwayat status** tidak dapat diubah oleh aplikasi (role `immersion_app` tanpa UPDATE/DELETE).
  Jangan memberi hak itu, dan jangan menjalankan aplikasi dengan role superuser.
- Perbarui image dasar (Rust, distroless, Caddy, PostgreSQL, Alpine) dan **MinIO** secara berkala: `immersion build --pull`.
  MinIO tidak lagi menerbitkan image komunitas; versinya dibangun dari sumber pada tag yang dipin di `deploy/minio.Dockerfile`
  (ARG `MINIO_RELEASE` dan `MC_RELEASE`). Pantau rilis keamanan di <https://github.com/minio/minio/releases>.

## 10. Masalah umum

### Mitra tertahan saat masuk

Setelah 5 kali salah, percobaan untuk akun itu dari IP yang sama ditahan 1, 5, lalu 15 menit. IP lain tidak
terpengaruh, dan jeda habis sendiri. Bila harus dilepas sekarang (setelah memastikan pemilik akunnya):

```bash
immersion exec -T postgres psql -U immersion_admin -d immersion -v ON_ERROR_STOP=1 -v email="pic@mitra.co.id" <<'SQL'
DELETE FROM percobaan_masuk WHERE email_hash = sha256(convert_to(lower(trim(:'email')), 'UTF8'));
SQL
```

Catat siapa yang melepasnya dan alasannya; langkah SQL tidak masuk `jejak_audit`.

Mitra yang **lupa kata sandi** tidak memerlukan SQL: pakai "Lupa kata sandi?" di tab Akun Mitra. Reset yang berhasil
juga melepas jedanya.

| Gejala | Sebab dan perbaikan |
| --- | --- |
| Banyak pengguna di Wi-Fi kampus mendapat "Terlalu banyak permintaan" | isi `JARINGAN_KAMPUS` dengan IP publik kampus yang tercatat di `jejak_audit.ip`, lalu `immersion up -d backend` |
| `immersion up` menolak dengan "isi XXX" | variabel wajib di `.env.prod` kosong; pastikan `--env-file` ikut (pakai alias di atas) |
| `backend` tidak naik, `migrasi` gagal | baca `immersion logs migrasi`; backend menunggu migrasi sukses |
| Caddy tidak mendapat sertifikat | DNS belum menunjuk ke server, atau port 80/443 tertutup; lihat `immersion logs caddy` |
| Login SSO gagal "redirect_uri" | URL callback di IdP harus persis `https://<DOMAIN_APLIKASI>/api/auth/oidc/callback` |
| Unduhan berkas 403 "SignatureDoesNotMatch" | `DOMAIN_BERKAS` tidak sama dengan nama yang dibuka browser, atau jam server melenceng |
| Backend menolak start dan mencetak daftar variabel | baca seluruh pesannya; semua masalah konfigurasi dilaporkan sekaligus |
| Kata sandi basis data berubah di `.env.prod` tetapi login gagal | role dibuat sekali saat volume pertama; ubah lewat `ALTER ROLE` (bagian 8) |
| `cadangan` unhealthy | `immersion logs cadangan`; biasanya disk penuh atau kata sandi migrator tidak cocok |

## 11. Email

Email dipakai untuk **OTP login mitra** (seluruh 2FA mitra), reset kata sandi, dan notifikasi. Tanpa SMTP, backend tetap
jalan, tetapi login mitra dan lupa kata sandi menjawab 503 dan notifikasi email tidak terkirim.

### Mengisi variabel

Di `deploy/.env.prod`, isi keempat variabel wajib sekaligus (atau kosongkan semuanya):

| Variabel | Isi |
| --- | --- |
| `SMTP_HOST` | nama server SMTP, persis seperti di sertifikatnya |
| `SMTP_PORT` | `587` (STARTTLS wajib, bawaan) atau `465` (TLS langsung). Port lain juga memakai STARTTLS wajib |
| `SMTP_USER`, `SMTP_PASSWORD` | akun pengirim khusus aplikasi, bukan akun perorangan |
| `SMTP_DARI` | alamat dari domain kampus, mis. `Portal Immersion UPITRA <immersion@upitra.ac.id>` |

Koneksi selalu memakai TLS dengan verifikasi sertifikat. `SMTP_TLS=tanpa` hanya untuk server uji di development;
di production backend menolak start. Sertifikat server harus diterbitkan **penerbit publik**: sertifikat buatan sendiri
atau dari penerbit internal kampus belum didukung.

Terapkan dengan `immersion up -d backend worker`.

### Uji kirim

Tidak ada endpoint untuk ini; jalankan dari server (memakai konfigurasi dan pengirim yang sama dengan aplikasi):

```bash
immersion run --rm --no-deps backend --uji-email alamat-anda@gmail.com
```

`BERHASIL` berarti server SMTP **menerima** pesan (kode keluar 0), belum tentu pesan sampai: periksa kotak masuk dan
folder spam. `GAGAL` menampilkan sebabnya tanpa kata sandi (kode keluar 1).

### Daftar periksa DNS (minta ke pengelola DNS kampus)

Untuk domain pada `SMTP_DARI`:

- [ ] **SPF**: server pengirim tercantum di satu-satunya record SPF domain itu, diakhiri `~all` atau `-all`.
- [ ] **DKIM**: penandatanganan diaktifkan di **server email** (aplikasi tidak menandatangani sendiri), dan kunci publiknya
      terbit di DNS. Domain tanda tangan harus selaras dengan domain `SMTP_DARI`.
- [ ] **DMARC**: record `_dmarc.<domain>` minimal `p=quarantine`, dengan alamat laporan (`rua=`). Bila domain dipakai
      banyak pengirim, pengelola DNS sebaiknya memantau laporan dengan `p=none` dulu sebelum menaikkannya, agar email
      sah kampus tidak ikut tertahan.

### Memeriksa hasil di Gmail

Kirim uji ke alamat Gmail, buka pesannya, pilih menu titik tiga, lalu **Tampilkan versi asli** (*Show original*). Pada
header `Authentication-Results` harus terbaca `spf=pass`, `dkim=pass`, dan `dmarc=pass`.

### Pemantauan

`https://<DOMAIN_APLIKASI>/api/health` memuat `"email": "siap"` atau `"email": "tidak_dikonfigurasi"` (status tetap
200). Pasang peringatan untuk nilai kedua. `siap` hanya berarti pengirim SMTP terpasang, **bukan** bahwa server SMTP
sedang menerima pesan: kegagalan kirim terlihat di log `backend` dan `worker`.

