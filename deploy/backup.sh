#!/usr/bin/env bash
# Daily backup: mysqldump + uploads, kept 14 days, optional off-site copy.
# Cron: /etc/cron.d/janjiyan-backup (host clock; this VPS is UTC+8, so 03:30 = 02:30 WIB)
#   30 3 * * * janjiyan /srv/janjiyan/current/deploy/backup.sh >> /srv/janjiyan/shared/storage/logs/backup.log 2>&1
# DB credentials live in /etc/janjiyan/backup.cnf (mode 600, owner janjiyan), never on the command line:
#   [client]
#   host=127.0.0.1
#   user=janjiyan_rust
#   password=...
# Needs a MySQL client on the host (mysqldump 8.4+), also while MySQL itself still runs in Docker.
set -euo pipefail
# find/tar must not depend on the caller's working directory (cron, sudo -u from another home).
cd /

BACKUP_DIR=${BACKUP_DIR:-/srv/janjiyan/backups}
DB_NAME=${DB_NAME:-janjiyan_rust}
DB_CNF=${DB_CNF:-/etc/janjiyan/backup.cnf}
STORAGE_DIR=${STORAGE_DIR:-/srv/janjiyan/shared/storage/app}
KEEP_DAYS=${KEEP_DAYS:-14}
# Optional rsync target outside this VPS, e.g. backup@host:/backups/janjiyan
OFFSITE=${OFFSITE:-}

STAMP=$(date -u +%Y%m%d-%H%M%S)
umask 077
mkdir -p "$BACKUP_DIR"

DB_FILE="$BACKUP_DIR/db-$STAMP.sql.gz"
# MySQL 26.x mysqldump needs this flag; the 8.4 client from Ubuntu apt doesn't know it.
MASKING=()
if mysqldump --help | grep -c -- --skip-masking-policies >/dev/null; then MASKING=(--skip-masking-policies); fi
mysqldump --defaults-extra-file="$DB_CNF" --single-transaction --quick --no-tablespaces "${MASKING[@]}" --triggers \
    --set-gtid-purged=OFF "$DB_NAME" | gzip -9 > "$DB_FILE.tmp"
mv "$DB_FILE.tmp" "$DB_FILE"

FILES_FILE="$BACKUP_DIR/uploads-$STAMP.tar.gz"
tar -C "$STORAGE_DIR" -czf "$FILES_FILE.tmp" .
mv "$FILES_FILE.tmp" "$FILES_FILE"

gzip -t "$DB_FILE"
tar -tzf "$FILES_FILE" >/dev/null

find "$BACKUP_DIR" -maxdepth 1 -type f \( -name 'db-*.sql.gz' -o -name 'uploads-*.tar.gz' \) -mtime +"$((KEEP_DAYS - 1))" -delete

if [[ -n "$OFFSITE" ]]; then
    rsync -a --delete "$BACKUP_DIR/" "$OFFSITE/"
fi

echo "$(date -u +%FT%TZ) backup ok: $(basename "$DB_FILE") $(basename "$FILES_FILE")"
