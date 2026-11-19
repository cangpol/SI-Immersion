# MinIO tidak lagi menerbitkan image komunitas resmi, jadi server dan klien (mc) dibangun dari sumber pada tag rilis
# yang dipin. Memperbarui versi: ganti dua ARG di bawah ke tag RELEASE.* terbaru (git ls-remote --tags
# https://github.com/minio/minio), bangun ulang, dan uji di lingkungan percobaan sebelum produksi.
#   docker build -f deploy/minio.Dockerfile --target minio -t immersion-minio deploy
#   docker build -f deploy/minio.Dockerfile --target mc    -t immersion-mc    deploy
#   docker build -f deploy/minio.Dockerfile --target cadangan -t immersion-cadangan deploy
ARG MINIO_RELEASE=RELEASE.2025-10-15T17-29-55Z
ARG MC_RELEASE=RELEASE.2025-08-13T08-35-41Z

FROM golang:1-bookworm AS bangun
ARG MINIO_RELEASE
ARG MC_RELEASE
ENV CGO_ENABLED=0 GOBIN=/out
RUN go install -trimpath github.com/minio/minio@${MINIO_RELEASE} \
 && go install -trimpath github.com/minio/mc@${MC_RELEASE}

FROM alpine:3.22 AS dasar
RUN addgroup -S -g 10001 layanan && adduser -S -u 10001 -G layanan layanan \
 && mkdir -p /data && chown layanan:layanan /data

FROM dasar AS minio
COPY --from=bangun /out/minio /usr/local/bin/minio
USER layanan
VOLUME /data
EXPOSE 9000
ENTRYPOINT ["/usr/local/bin/minio"]
CMD ["server", "/data"]

FROM dasar AS mc
COPY --from=bangun /out/mc /usr/local/bin/mc
USER layanan
ENTRYPOINT ["/usr/local/bin/mc"]

# Layanan cadangan: pg_dump (klien PostgreSQL 17) dan mc untuk menyalin berkas MinIO. Skrip ada di deploy/cadangan.
FROM postgres:17-alpine AS cadangan
RUN addgroup -S -g 10001 layanan && adduser -S -u 10001 -G layanan layanan \
 && mkdir -p /cadangan && chown layanan:layanan /cadangan
COPY --from=bangun /out/mc /usr/local/bin/mc
COPY cadangan/cadangan.sh cadangan/pulihkan.sh /usr/local/bin/
RUN chmod 0755 /usr/local/bin/cadangan.sh /usr/local/bin/pulihkan.sh
ENV TZ=Asia/Jakarta MC_CONFIG_DIR=/tmp/mc
USER layanan
VOLUME /cadangan
ENTRYPOINT ["/usr/local/bin/cadangan.sh"]
CMD ["jalan"]
