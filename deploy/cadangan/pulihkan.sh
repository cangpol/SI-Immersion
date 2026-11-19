#!/bin/sh
# Memulihkan satu berkas cadangan ke basis data BARU (tidak pernah menimpa basis data yang ada).
#   pulihkan.sh /cadangan/harian/immersion-20261120-020000.dump [nama_basis_data_baru]
# Bawaan nama: immersion_pulih. Butuh PGHOST, PGUSER (superuser PostgreSQL), dan PGPASSWORD di lingkungan.
# Setelah pemulihan, periksa isinya; mengganti basis data aktif dilakukan manual (lihat RUNBOOK.md, bagian Pemulihan).
set -eu

berkas="${1:?Isi jalur berkas .dump, contoh: pulihkan.sh /cadangan/harian/immersion-20261120-020000.dump}"
tujuan="${2:-immersion_pulih}"

[ -f "$berkas" ] || { echo "Berkas $berkas tidak ditemukan." >&2; exit 1; }
if [ -f "$berkas.sha256" ]; then
  (cd "$(dirname "$berkas")" && sha256sum -c "$(basename "$berkas").sha256") || { echo "Checksum tidak cocok: cadangan rusak atau berubah. Pakai cadangan lain." >&2; exit 1; }
else
  echo "Peringatan: tidak ada berkas .sha256; integritas hanya diperiksa lewat pg_restore." >&2
fi
pg_restore --list "$berkas" > /dev/null || { echo "Berkas bukan dump PostgreSQL yang valid." >&2; exit 1; }

if psql -d postgres -Atc "SELECT 1 FROM pg_database WHERE datname = '$tujuan'" | grep -q 1; then
  echo "Basis data $tujuan sudah ada. Pilih nama lain atau hapus dulu secara sadar." >&2
  exit 1
fi
createdb "$tujuan"
# Pemilik objek dan hak akses ikut dari dump; role (immersion_migrator, immersion_app, ...) sudah dibuat saat initdb.
pg_restore --exit-on-error -d "$tujuan" "$berkas"
echo "Selesai: $berkas dipulihkan ke basis data $tujuan."
psql -d "$tujuan" -Atc "SELECT 'berkas_immersion: ' || count(*) FROM berkas_immersion"
