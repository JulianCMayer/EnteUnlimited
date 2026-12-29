# Image nur für unsere Locker-Web-App, gebaut aus dem Zweig locker-web.
# Folgt web/Dockerfile von Ente: dort nachsehen, wenn der Bau nach einem Sync bricht.
# Bauen: unlimited/scripts/build-locker-web.sh
FROM node:24 AS builder

RUN apt-get update && apt-get install -y curl build-essential && rm -rf /var/lib/apt/lists/* && \
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown
ENV PATH="/root/.cargo/bin:${PATH}"

WORKDIR /build
COPY web/ ./web
COPY rust/ ./rust

WORKDIR /build/web

ENV NEXT_PUBLIC_ENTE_ENDPOINT=ENTE_API_ORIGIN_PLACEHOLDER

RUN npm ci
RUN npm run build:locker

FROM nginx

COPY --from=builder /build/web/apps/locker/out /out/locker

COPY <<'EOF' /etc/nginx/conf.d/default.conf
server {
    listen 3009;
    #listen [::]:3009;
    root /out/locker;
    location / { try_files $uri $uri.html /index.html; }
    # Sonst liefert nginx das Manifest nicht als Manifest aus.
    location = /manifest.webmanifest { types { } default_type application/manifest+json; }
}
EOF

EXPOSE 3009

ENV ENTE_API_ORIGIN=http://localhost:8080

COPY <<EOF /docker-entrypoint.d/90-replace-ente-env.sh
find /out -name '*.js' |
    xargs sed -i'' "s#ENTE_API_ORIGIN_PLACEHOLDER#\$ENTE_API_ORIGIN#g"
EOF

RUN chmod +x /docker-entrypoint.d/90-replace-ente-env.sh

COPY <<'EOF' /docker-entrypoint.d/40-enable-ipv6.sh
#!/bin/sh
if [ -f /proc/net/if_inet6 ]; then
    sed -i 's/#listen \[::\]:/listen [::]:/g' /etc/nginx/conf.d/default.conf
fi
EOF
RUN chmod +x /docker-entrypoint.d/40-enable-ipv6.sh
