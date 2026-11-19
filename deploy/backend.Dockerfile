# Image backend produksi. Build dari root repo:
#   docker build -f deploy/backend.Dockerfile -t immersion-backend backend
# Tahap 1 membangun biner (kueri SQLx dicek dari cache backend/.sqlx, tanpa basis data). Tahap 2 hanya membawa biner di
# image distroless tanpa shell, berjalan sebagai pengguna non-root (uid 65532).
FROM rust:1-bookworm AS bangun
WORKDIR /src
ENV SQLX_OFFLINE=true
COPY . .
# Cache registry dan target mempercepat build ulang; biner disalin keluar dari cache sebelum tahap selesai.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --bin immersion-backend \
    && cp target/release/immersion-backend /immersion-backend
# Folder impor dan ekspor dibuat dengan pemilik pengguna layanan, supaya volume bernama yang baru dibuat dapat ditulis.
RUN mkdir -p /rootfs/impor/siakad /rootfs/impor/keuangan /rootfs/ekspor/siakad

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=bangun /immersion-backend /immersion-backend
COPY --from=bangun --chown=65532:65532 /rootfs/ /
USER nonroot:nonroot
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
# Tanpa shell atau curl: pemeriksaan kesehatan memakai biner itu sendiri.
HEALTHCHECK --interval=15s --timeout=5s --start-period=20s --retries=3 CMD ["/immersion-backend", "--cek-sehat"]
ENTRYPOINT ["/immersion-backend"]
