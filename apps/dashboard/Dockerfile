FROM nginx:1.27-alpine@sha256:65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10 AS alpine-legal
COPY scripts/install_apk_doc_packages.sh /usr/local/bin/install_apk_doc_packages
COPY scripts/collect_apk_doc_notices.sh /usr/local/bin/collect_apk_doc_notices
RUN apk add docs \
    && chmod +x /usr/local/bin/install_apk_doc_packages /usr/local/bin/collect_apk_doc_notices \
    && /usr/local/bin/install_apk_doc_packages \
    && mkdir -p /tmp/orvex-alpine-notices \
    && /usr/local/bin/collect_apk_doc_notices \
        /tmp/orvex-alpine-notices/NOTICE-ALPINE-OS-PACKAGES.txt \
        /tmp/orvex-alpine-notices/apk-doc-notice-map.tsv \
        usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt \
        /tmp/orvex-alpine-notices/apk-doc-file-inventory.tsv

FROM node:22-bookworm-slim@sha256:bb1bfa8eeb0ecbb463fc52f1b689d147b73f53cc57ab6cf0d22eb27504e27070 AS builder
WORKDIR /app
COPY apps/dashboard/package.json apps/dashboard/package-lock.json ./
RUN npm ci --include=optional --no-audit --no-fund
COPY apps/dashboard/ ./
RUN npm run build

FROM nginx:1.27-alpine@sha256:65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10 AS runtime
COPY apps/dashboard/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=builder /app/dist /usr/share/nginx/html
COPY docs/legal/THIRD_PARTY_NOTICES.md /usr/share/nginx/html/THIRD_PARTY_NOTICES.md
COPY docs/legal/licenses/BROTLI-1.1.0-LICENSE /usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE
COPY docs/legal/licenses/LIBWEBP-1.4.0-COPYING /usr/share/licenses/ORVEX/libwebp-1.4.0/COPYING
COPY docs/legal/licenses/LIBWEBP-1.4.0-COPYING /usr/share/nginx/html/licenses/LIBWEBP-1.4.0-COPYING
COPY docs/legal/licenses/TZDATA-2025B-LICENSE /usr/share/licenses/ORVEX/tzdata-2025b/LICENSE
COPY docs/legal/licenses/TZDATA-2025B-STRFTIME-BSD-NOTICE /usr/share/licenses/ORVEX/tzdata-2025b/STRFTIME-BSD-3-CLAUSE-NOTICE.txt
COPY docs/legal/licenses/TZDATA-2025B-LICENSE /usr/share/nginx/html/licenses/TZDATA-2025B-LICENSE
COPY docs/legal/licenses/TZDATA-2025B-STRFTIME-BSD-NOTICE /usr/share/nginx/html/licenses/TZDATA-2025B-STRFTIME-BSD-NOTICE
COPY docs/legal/curated-runtime-notice-map.tsv /usr/share/doc/ORVEX/curated-runtime-notice-map.tsv
COPY docs/legal/external-runtime-notice-map.tsv /usr/share/doc/ORVEX/external-runtime-notice-map.tsv
COPY docs/legal/licenses/NJS-0.8.10-LICENSE /usr/share/licenses/ORVEX/nginx-njs-0.8.10/LICENSE
COPY docs/legal/licenses/QUICKJS-2024.07.24-LICENSE /usr/share/licenses/ORVEX/quickjs-2024.07.24/LICENSE
COPY docs/legal/licenses/NGINX-1.27.5-LICENSE /usr/share/licenses/ORVEX/nginx-1.27.5/LICENSE
COPY docs/legal/licenses/XZ-5.6.3-COPYING /usr/share/nginx/html/licenses/XZ-5.6.3-COPYING
COPY docs/legal/licenses/XZ-5.6.3-COPYING-0BSD /usr/share/nginx/html/licenses/XZ-5.6.3-COPYING-0BSD
COPY docs/legal/licenses/XZ-5.6.3-COPYING /usr/share/licenses/ORVEX/xz-5.6.3/COPYING
COPY docs/legal/licenses/XZ-5.6.3-COPYING-0BSD /usr/share/licenses/ORVEX/xz-5.6.3/COPYING.0BSD
COPY docs/legal/licenses/NJS-0.8.10-LICENSE /usr/share/nginx/html/licenses/NJS-0.8.10-LICENSE
COPY docs/legal/licenses/QUICKJS-2024.07.24-LICENSE /usr/share/nginx/html/licenses/QUICKJS-2024.07.24-LICENSE
COPY --from=alpine-legal /tmp/orvex-alpine-notices/NOTICE-ALPINE-OS-PACKAGES.txt /usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt
COPY --from=alpine-legal /tmp/orvex-alpine-notices/NOTICE-ALPINE-OS-PACKAGES.txt /usr/share/nginx/html/ALPINE-THIRD-PARTY-NOTICES.txt
COPY --from=alpine-legal /tmp/orvex-alpine-notices/apk-doc-notice-map.tsv /usr/share/doc/ORVEX/apk-doc-notice-map.tsv
COPY --from=alpine-legal /tmp/orvex-alpine-notices/apk-doc-file-inventory.tsv /usr/share/doc/ORVEX/apk-doc-file-inventory.tsv
# Keep the stock main-context PID directive, but point it at writable /tmp.
# Replacing it avoids a duplicate directive from nginx -g.
RUN sed -i -E 's#^[[:space:]]*pid[[:space:]]+[^;]+;#pid /tmp/nginx.pid;#' /etc/nginx/nginx.conf
USER 101:101
EXPOSE 8080
CMD ["nginx", "-g", "daemon off;"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/ || exit 1
