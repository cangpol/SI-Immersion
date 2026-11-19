#!/bin/sh
# Menyiapkan MinIO sekali (dan aman diulang): bucket privat, kebijakan sempit, dan akun layanan khusus aplikasi.
# Aplikasi memakai S3_ACCESS_KEY/S3_SECRET_KEY ini, BUKAN kredensial root.
set -eu
export MC_CONFIG_DIR=/tmp/mc

until mc alias set lokal http://minio:9000 "$MINIO_ROOT_USER" "$MINIO_ROOT_PASSWORD" > /dev/null 2>&1; do
  echo "menunggu MinIO..."
  sleep 2
done

mc mb --ignore-existing "lokal/$S3_BUCKET"
mc anonymous set none "lokal/$S3_BUCKET"

cat > /tmp/kebijakan.json <<JSON
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Action": ["s3:GetBucketLocation", "s3:ListBucket"],
      "Resource": ["arn:aws:s3:::$S3_BUCKET"]
    },
    {
      "Effect": "Allow",
      "Action": ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"],
      "Resource": ["arn:aws:s3:::$S3_BUCKET/*"]
    }
  ]
}
JSON
mc admin policy remove lokal immersion-app > /dev/null 2>&1 || true
mc admin policy create lokal immersion-app /tmp/kebijakan.json
mc admin user add lokal "$S3_ACCESS_KEY" "$S3_SECRET_KEY"
mc admin policy attach lokal immersion-app --user "$S3_ACCESS_KEY" > /dev/null 2>&1 || true
echo "MinIO siap: bucket $S3_BUCKET privat, akun aplikasi $S3_ACCESS_KEY dibatasi pada bucket itu."
