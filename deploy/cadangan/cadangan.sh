#!/bin/sh
# Cadangan harian: pg_dump (format custom, terkompresi, diverifikasi) dan salinan berkas MinIO.
#   cadangan.sh jalan    berjalan terus; satu cadangan saat mulai bila belum ada, lalu tiap hari pada JAM_CADANGAN (WIB)
#   cadangan.sh sekali   satu cadangan sekarang lalu keluar (untuk uji manual)
# Retensi: RETENSI_HARIAN salinan terbaru (bawaan 14) dan RETENSI_MINGGUAN salinan hari Minggu (bawaan 8).
# Berkas cadangan berisi data pribadi: hanya pemilik volume yang dapat membacanya. Salin ke luar server dengan enkripsi.
set -eu

DIR=/cadangan
HARIAN="${RETENSI_HARIAN:-14}"
MINGGUAN="${RETENSI_MINGGUAN:-8}"
JAM="${JAM_CADANGAN:-02:00}"
umask 077

log() { echo "$(date '+%Y-%m-%dT%H:%M:%S%z') $*"; }

hapus_lama() { # $1 folder, $2 jumlah yang dipertahankan
  ls -1t "$1"/immersion-*.dump 2>/dev/null | tail -n +"$(($2 + 1))" | while read -r f; do
    rm -f "$f" "$f.sha256"
    log "retensi: menghapus $f"
  done
}

cadangkan() {
  mkdir -p "$DIR/harian" "$DIR/mingguan" "$DIR/berkas"
  stempel="$(date '+%Y%m%d-%H%M%S')"
  berkas="$DIR/harian/immersion-$stempel.dump"

  log "pg_dump dimulai"
  PGPASSWORD="$DB_PASSWORD" pg_dump -h "$DB_HOST" -U "$DB_USER" -d "$DB_NAME" -Fc -Z 6 -f "$berkas.tmp"
  # Dump yang tidak bisa dibaca kembali dianggap gagal, bukan cadangan.
  pg_restore --list "$berkas.tmp" > /dev/null
  mv "$berkas.tmp" "$berkas"
  (cd "$DIR/harian" && sha256sum "immersion-$stempel.dump" > "immersion-$stempel.dump.sha256")
  log "pg_dump selesai: $berkas ($(du -h "$berkas" | cut -f1))"

  if [ "$(date +%u)" = 7 ]; then
    cp "$berkas" "$berkas.sha256" "$DIR/mingguan/"
    log "salinan mingguan dibuat"
  fi
  hapus_lama "$DIR/harian" "$HARIAN"
  hapus_lama "$DIR/mingguan" "$MINGGUAN"

  # Berkas yang sudah dihapus karena melewati masa simpan (foto presensi) ikut hilang dari salinan: --remove disengaja.
  mc alias set sumber "$S3_ENDPOINT" "$S3_ACCESS_KEY" "$S3_SECRET_KEY" > /dev/null
  mc mirror --quiet --overwrite --remove "sumber/$S3_BUCKET" "$DIR/berkas/$S3_BUCKET"
  log "salinan berkas MinIO selesai"

  date +%s > "$DIR/terakhir_sukses"
}

detik_sampai_jam() {
  sekarang="$(date +%s)"
  target="$(date -d "$(date +%Y-%m-%d) $JAM" +%s)"
  [ "$target" -le "$sekarang" ] && target="$((target + 86400))"
  echo "$((target - sekarang))"
}

case "${1:-jalan}" in
  sekali)
    cadangkan
    ;;
  jalan)
    [ -f "$DIR/terakhir_sukses" ] || cadangkan || log "GAGAL: cadangan pertama; diulang pada jadwal berikutnya"
    while true; do
      tunggu="$(detik_sampai_jam)"
      log "cadangan berikutnya $tunggu detik lagi (pukul $JAM WIB)"
      sleep "$tunggu"
      until cadangkan; do
        log "GAGAL: cadangan tidak berhasil; mencoba lagi dalam 30 menit"
        sleep 1800
      done
    done
    ;;
  *)
    echo "Pemakaian: cadangan.sh [jalan|sekali]" >&2
    exit 2
    ;;
esac
