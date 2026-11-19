# Image frontend: build Vite lalu disajikan Caddy, yang juga menjadi satu-satunya pintu masuk (HTTPS otomatis dan
# reverse proxy /api ke backend). Build dari root repo:
#   docker build -f deploy/frontend.Dockerfile -t immersion-web frontend
FROM node:22-alpine AS bangun
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY . .
# Klien API sudah dikomit di src/api; build memeriksa tipe (tsc -b) lalu menghasilkan dist/.
RUN npm run build

FROM caddy:2-alpine
COPY --from=bangun /src/dist /srv
# Caddy berjalan sebagai uid 10001 (bukan root). Data sertifikat dan konfigurasi dipindah ke /caddy/* yang sudah
# dimiliki uid itu, karena volume bernama di /data dan /config bawaan image dimiliki root.
RUN mkdir -p /caddy/data /caddy/config && chown -R 10001:10001 /caddy
ENV XDG_DATA_HOME=/caddy/data XDG_CONFIG_HOME=/caddy/config
# Caddyfile dipasang dari deploy/Caddyfile lewat volume (lihat docker-compose.prod.yml).
EXPOSE 80 443
