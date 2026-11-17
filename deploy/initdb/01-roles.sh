#!/bin/sh
# Dijalankan otomatis oleh image postgres saat volume masih kosong.
# Membuat dua role aplikasi (kata sandi dari variabel lingkungan, bukan dari repo):
#   immersion_migrator : pemilik skema, dipakai `sqlx migrate run`
#   immersion_app      : dipakai backend; tanpa UPDATE/DELETE pada riwayat_status dan jejak_audit
set -eu
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
  -v migrator_pw="$MIGRATOR_DB_PASSWORD" -v app_pw="$APP_DB_PASSWORD" -v db="$POSTGRES_DB" <<'SQL'
CREATE ROLE immersion_migrator LOGIN CREATEDB PASSWORD :'migrator_pw';
CREATE ROLE immersion_app LOGIN NOCREATEDB NOSUPERUSER PASSWORD :'app_pw';
-- migrator boleh SET ROLE immersion_app (dipakai tes hak akses)
GRANT immersion_app TO immersion_migrator;
ALTER DATABASE :"db" OWNER TO immersion_migrator;
ALTER SCHEMA public OWNER TO immersion_migrator;
REVOKE ALL ON DATABASE :"db" FROM PUBLIC;
GRANT CONNECT ON DATABASE :"db" TO immersion_app, immersion_migrator;
SQL
