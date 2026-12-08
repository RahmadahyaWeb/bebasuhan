# Deploy Bebasuhan ke VPS (tanpa Docker)

Nama produk: **Bebasuhan** (dulu Janjiyan). Nama internal tetap `janjiyan`: binary, user Linux, `/srv/janjiyan`, service `janjiyan-*`, database `janjiyan_rust`, variabel `JANJIYAN_*`.

VPS produksi: Tencent, Ubuntu 26.04, x86_64, RAM 1,9 GB + swap 2 GB, `ssh ubuntu@43.173.21.218`. Isi VPS:

- binary `janjiyan` (dijalankan systemd: web, queue worker, scheduler);
- MySQL 26.10 di container Docker lama (`~/janjiyan/src`, stack Next), port hanya dibuka ke `127.0.0.1:3306`. RAM tidak cukup untuk mysqld kedua. Database Rust: `janjiyan_rust`; database Next `janjiyan` disimpan read-only;
- Caddy native (build dengan plugin `caddy-dns/cloudflare`) untuk HTTPS + wildcard `*.bebasuhan.com`, plus redirect domain lama `*.janjiyan.web.id`.

Pindah dari Next (sekali): ikuti [migrasi-produksi.md](migrasi-produksi.md). Jalur VPS kosong dengan MySQL native tetap ditulis di bawah untuk restore ke VPS baru (bagian 8).

```
Cloudflare DNS (bebasuhan.com, *.bebasuhan.com → IP VPS, DNS only / awan abu-abu)
        │
Caddy :443 ── reverse_proxy ──► janjiyan-web 127.0.0.1:8000
                                janjiyan-queue (queue:work --queue=wa,default)
                                janjiyan-scheduler.timer (schedule:run tiap menit)
                                MySQL 127.0.0.1:3306 (container Docker `mysql`)
```

## Struktur folder di VPS

```
/srv/janjiyan/
├── releases/janjiyan-<versi>/   # isi arsip build (binary, public/, resources/views/, deploy/)
├── current -> releases/janjiyan-<versi>
├── shared/
│   ├── .env                     # rahasia produksi (mode 600)
│   └── storage/                 # app/uploads (foto, bukti bayar, logo) + logs
└── backups/                     # hasil backup.sh, 14 hari
```

Tiap rilis punya symlink `current/.env → shared/.env` dan `current/storage → shared/storage`. Binary jalan dari `current/`, jadi upload tetap aman saat ganti versi.

## 1. Build arsip (di Mac)

Sekali saja:

```bash
brew install zig
```

```bash
cargo install cargo-zigbuild
```

```bash
rustup target add x86_64-unknown-linux-gnu
```

Tiap rilis:

```bash
deploy/build.sh
```

Hasil: `dist/janjiyan-<commit>.tar.gz` + `.sha256`. Script cross-compile ke glibc 2.35, jadi jalan di Ubuntu 22.04+/Debian 12.
Kalau cross-compile gagal di Mac, jalankan `deploy/build.sh` langsung di VPS (butuh `build-essential`, `rustup`, Node 22): di Linux x86_64 script build native.

Kirim ke VPS:

```bash
scp dist/janjiyan-<commit>.tar.gz* janjiyan-vps:/tmp/
```

## 2. Siapkan host (sekali)

VPS sekarang: firewall, SSH, dan security group Tencent **jangan diubah**. Baris `ufw` hanya untuk VPS baru.

Sebagai root:

```bash
apt update && apt install -y rsync ca-certificates curl
# VPS baru saja: apt install -y ufw && ufw allow OpenSSH && ufw allow 80,443/tcp && ufw enable
timedatectl set-timezone UTC
useradd --system --create-home --home-dir /srv/janjiyan --shell /usr/sbin/nologin janjiyan
install -d -o janjiyan -g janjiyan -m 750 /srv/janjiyan/releases /srv/janjiyan/shared /srv/janjiyan/backups
install -d -o janjiyan -g janjiyan -m 750 /srv/janjiyan/shared/storage/app/uploads /srv/janjiyan/shared/storage/logs
```

Server jalan di UTC. Aplikasi menyimpan waktu dalam UTC dan menampilkan per zona waktu toko.

### MySQL di VPS sekarang (container Docker)

Buka port container hanya ke host. File di luar `src/` supaya tidak terhapus `rsync --delete` Next:

```bash
cat > ~/janjiyan/rust-mysql-port.yml <<'YML'
services:
  mysql:
    ports: ["127.0.0.1:3306:3306"]
YML
cd ~/janjiyan/src && docker compose --env-file ../.env -f docker-compose.yml -f ../rust-mysql-port.yml up -d mysql
ss -ltnp | grep 3306   # harus 127.0.0.1:3306
```

Perintah ini membuat ulang container `mysql` (Next putus ±30 detik, data aman di volume `mysql-data`). Pilih jam sepi. Jangan pernah `docker compose down -v`.
Setelahnya, setiap `docker compose ... up` untuk mysql wajib ikut `-f ../rust-mysql-port.yml`, kalau tidak port tertutup lagi dan Rust putus.

Buat database dan user lewat root container (ganti `<PASSWORD>` dengan password acak panjang):

```bash
cd ~/janjiyan/src && docker compose --env-file ../.env exec mysql sh -c 'MYSQL_PWD=$MYSQL_ROOT_PASSWORD mysql -uroot'
```

```sql
CREATE DATABASE janjiyan_rust CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
CREATE USER 'janjiyan_rust'@'%' IDENTIFIED BY '<PASSWORD>';
GRANT ALL PRIVILEGES ON janjiyan_rust.* TO 'janjiyan_rust'@'%';
GRANT SELECT ON janjiyan.* TO 'janjiyan_rust'@'%';
```

`%` karena koneksi dari host masuk lewat jaringan Docker; port tetap hanya di `127.0.0.1`. `SELECT` di `janjiyan` hanya untuk `deploy/migrate-from-next.sql`.

Klien MySQL di host (untuk `migrate-from-next.sql` dan `backup.sh`): VPS sekarang memakai `mysql-client` 8.4 dari apt Ubuntu 26.04 (apt tidak punya 26.x). Cukup untuk `migrate-from-next.sql` dan `backup.sh` (skrip memakai `--skip-masking-policies` hanya bila `mysqldump` mengenalnya, yaitu klien 26.x).

### MySQL native (VPS baru / restore)

Pakai seri yang sama dengan lokal (MySQL 26.10, lihat PRD). `mysql-server` bawaan Ubuntu masih 8.x, jadi pasang dari repo APT resmi MySQL (https://dev.mysql.com/downloads/repo/apt/): unduh `mysql-apt-config_*.deb`, `dpkg -i`, pilih seri 26.x, lalu:

```bash
apt update && apt install -y mysql-server
```

```bash
cp deploy/mysql/janjiyan.cnf /etc/mysql/mysql.conf.d/zz-janjiyan.cnf
systemctl restart mysql
mysql_secure_installation
```

Buat database dan user (ganti `<PASSWORD>` dengan password acak panjang):

```sql
CREATE DATABASE janjiyan_rust CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
CREATE USER 'janjiyan_rust'@'localhost' IDENTIFIED BY '<PASSWORD>';
GRANT ALL PRIVILEGES ON janjiyan_rust.* TO 'janjiyan_rust'@'localhost';
```

Cek MySQL hanya di localhost: `ss -ltnp | grep 3306` harus menunjukkan `127.0.0.1:3306`.

## 3. Pasang rilis pertama

```bash
cd /srv/janjiyan/releases
tar -xzf /tmp/janjiyan-<commit>.tar.gz
sha256sum -c /tmp/janjiyan-<commit>.tar.gz.sha256   # jalankan di /tmp
R=/srv/janjiyan/releases/janjiyan-<commit>
ln -sfn /srv/janjiyan/shared/.env "$R/.env"
ln -sfn /srv/janjiyan/shared/storage "$R/storage"
ln -sfn "$R" /srv/janjiyan/current
chown -R janjiyan:janjiyan /srv/janjiyan
```

### .env produksi

```bash
cp /srv/janjiyan/current/.env.example /srv/janjiyan/shared/.env
chown janjiyan:janjiyan /srv/janjiyan/shared/.env && chmod 600 /srv/janjiyan/shared/.env
sudo -u janjiyan /srv/janjiyan/current/janjiyan key:generate --show
```

Isi `shared/.env` (jangan commit, jangan kirim lewat chat):

| Variabel | Nilai produksi |
|---|---|
| `APP_NAME` | `Bebasuhan` (dipakai juga sebagai nama pengirim email `MAIL_FROM_NAME`) |
| `APP_ENV` / `APP_DEBUG` | `production` / `false` |
| `APP_KEY` | hasil `key:generate --show` |
| `APP_URL` | `https://app.bebasuhan.com` |
| `ROOT_DOMAIN` | `bebasuhan.com` |
| `DATABASE_URL` | `mysql://janjiyan_rust:<PASSWORD>@127.0.0.1/janjiyan_rust` |
| `MAIL_MAILER` + `RESEND_API_KEY` | `resend` + key Resend |
| `GOOGLE_*` | client OAuth, redirect `https://app.bebasuhan.com/auth/google/callback` |
| `FONNTE_*`, `JANJIYAN_*`, `SUPER_ADMIN_*` | token Fonnte, secret webhook, nomor WA, QRIS + rekening Bebasuhan (nama penerima rekening/QRIS sesuai bank), email/WA super-admin |
| `SENTRY_DSN` | opsional |

### Migrasi

```bash
cd /srv/janjiyan/current && sudo -u janjiyan ./janjiyan migrate --force
```

Data dari Next (sekali, setelah migrasi pertama): `mysql --defaults-extra-file=/etc/janjiyan/backup.cnf janjiyan_rust < deploy/migrate-from-next.sql`, harus berakhir `MIGRASI OK`. Akun super-admin ikut tersalin (`is_admin`).

Super-admin baru (VPS kosong): daftar akun biasa di `app.bebasuhan.com`, verifikasi email, lalu:

```sql
UPDATE users SET is_admin = 1 WHERE email = '<email super-admin>';
```

## 4. systemd

```bash
cp /srv/janjiyan/current/deploy/systemd/janjiyan-* /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now janjiyan-web janjiyan-queue janjiyan-scheduler.timer
systemctl status janjiyan-web janjiyan-queue janjiyan-scheduler.timer
curl -fsS http://127.0.0.1:8000/up
```

- `janjiyan-web`: server HTTP di `127.0.0.1:8000`, restart otomatis.
- `janjiyan-queue`: `queue:work --queue=wa,default --concurrency=4`. Semua job WA ada di antrean `wa`; tanpa `--queue` worker hanya ambil `default`.
- `janjiyan-scheduler.timer`: `schedule:run` tiap menit (antrean WA, pengingat ambil, cek perangkat WA, kampanye, tagihan kedaluwarsa, Pro kedaluwarsa).
- Semua jalan sebagai user `janjiyan` (bukan root), hanya bisa menulis ke `/srv/janjiyan/shared`.
- Unit menunggu `docker.service` (MySQL di container). Di VPS baru dengan MySQL native, unit tetap jalan; web/queue restart otomatis sampai MySQL siap.

Log: `journalctl -u janjiyan-web -f` (juga `janjiyan-queue`, `janjiyan-scheduler`).

## 5. Caddy + Cloudflare

DNS di Cloudflare (proxy **mati**, awan abu-abu, supaya Caddy yang pegang SSL):

| Tipe | Nama | Isi |
|---|---|---|
| A | `bebasuhan.com` | IP VPS |
| A | `*` | IP VPS |
| A | `www` | IP VPS |

Dua API token Cloudflare (*Zone → DNS → Edit*), satu per zona:

- `CF_TOKEN_BEBASUHAN`: hanya zona `bebasuhan.com`.
- `CF_TOKEN_JANJIYAN`: hanya zona `janjiyan.web.id` (token lama Next, `CLOUDFLARE_API_TOKEN` di `~/janjiyan/.env`). Dipakai untuk sertifikat redirect domain lama.

Caddy harus punya plugin DNS Cloudflare (Caddy dari apt tidak punya). Build di Mac (VPS RAM kecil), lalu pasang:

```bash
# di Mac (Go + xcaddy terpasang)
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 xcaddy build --with github.com/caddy-dns/cloudflare
scp caddy janjiyan-vps:/tmp/
# di VPS (root): paket resmi dari repo apt Caddy (https://caddyserver.com/docs/install#debian-ubuntu-raspbian)
# untuk unit systemd + user caddy, lalu binari paket dialihkan (divert) dan diganti build ber-plugin
apt install -y caddy
dpkg-divert --local --divert /usr/bin/caddy.default --rename /usr/bin/caddy
install -m 755 /tmp/caddy /usr/bin/caddy
caddy list-modules | grep dns.providers.cloudflare
```

`dpkg-divert` membuat `apt upgrade caddy` menaruh binari baru di `/usr/bin/caddy.default`, bukan menimpa build ber-plugin. Upgrade Caddy = build ulang di Mac + `install` lagi.

Token di file sendiri, **bukan** `Environment=` di drop-in (drop-in hak 644 dan `systemctl show caddy` mencetak isinya):

```bash
install -m 600 -o root -g root /dev/null /etc/caddy/cf.env
nano /etc/caddy/cf.env   # CF_TOKEN_BEBASUHAN=...  dan  CF_TOKEN_JANJIYAN=...  (tanpa spasi/kutip)
mkdir -p /etc/systemd/system/caddy.service.d
cat > /etc/systemd/system/caddy.service.d/override.conf <<'INI'
[Service]
EnvironmentFile=/etc/caddy/cf.env
# no --environ: it would print the Cloudflare tokens to the journal
ExecStart=
ExecStart=/usr/bin/caddy run --config /etc/caddy/Caddyfile
INI
systemctl daemon-reload
```

Unit resmi memakai `caddy run --environ`, yang mencetak semua env (termasuk token) ke journal; karena itu `ExecStart` ditimpa. Cek tanpa mencetak token: `awk -F= '{print $1, length($2)}' /etc/caddy/cf.env`.

Sertifikat disimpan di `/var/lib/caddy/.local/share/caddy` (HOME user `caddy`). Caddy memakai sertifikat wildcard untuk `www.`/`admin.`/`app.`, jadi hanya 4 yang terbit: `bebasuhan.com`, `*.bebasuhan.com`, `janjiyan.web.id`, `*.janjiyan.web.id`. Sertifikat bisa diterbitkan dulu tanpa menyentuh 80/443 (lihat migrasi-produksi.md Fase D blok B).

Caddy Docker Next memegang port 80/443, jadi hentikan dulu (saat pindah, lihat migrasi-produksi.md fase D). Volume `caddy-data` jangan dihapus.

```bash
cp /srv/janjiyan/current/deploy/Caddyfile /etc/caddy/Caddyfile
sh -c 'set -a; . /etc/caddy/cf.env; caddy validate --config /etc/caddy/Caddyfile'
caddy adapt --config /etc/caddy/Caddyfile | grep -c labels.3   # redirect domain lama ada
cd ~ubuntu/janjiyan/src && sudo -u ubuntu docker compose --env-file ../.env stop caddy
systemctl restart caddy
```

Isi Caddyfile: `www` → 301 ke `bebasuhan.com`; `bebasuhan.com`, `admin.`, dan `*.bebasuhan.com` (termasuk `app.` dan subdomain toko) → `127.0.0.1:8000`. Domain lama: `janjiyan.web.id` dan `www.` → 301 ke `bebasuhan.com`, `<x>.janjiyan.web.id` → 301 ke `<x>.bebasuhan.com` dengan path yang sama (link lacak dan QR standee lama). `janjiyan.web.id` wajib tetap diperpanjang.

Cek redirect: `curl -sI https://soklenn.janjiyan.web.id/t/abc | grep -i location` → `https://soklenn.bebasuhan.com/t/abc`. Aplikasi mempercayai header `X-Forwarded-*` hanya dari `127.0.0.1`/`::1`, jadi link antar subdomain tetap `https://`.

Webhook Fonnte: `https://app.bebasuhan.com/api/webhooks/fonnte?secret=<FONNTE_WEBHOOK_SECRET>`. Secret juga boleh lewat header, lihat `verify_webhook_secret`.

Cek dari luar: `https://bebasuhan.com`, `https://app.bebasuhan.com/up`, `https://admin.bebasuhan.com`, `https://soklenn.bebasuhan.com` (setelah toko dibuat).

## 6. Backup

```bash
install -d -m 750 -o root -g janjiyan /etc/janjiyan
cat > /etc/janjiyan/backup.cnf <<'CNF'
[client]
host=127.0.0.1
user=janjiyan_rust
password=<PASSWORD>
CNF
chown janjiyan:janjiyan /etc/janjiyan/backup.cnf && chmod 600 /etc/janjiyan/backup.cnf
# jam host VPS = UTC+8 (Asia/Shanghai): 03:30 host = 02:30 WIB
echo '30 3 * * * janjiyan /srv/janjiyan/current/deploy/backup.sh >> /srv/janjiyan/shared/storage/logs/backup.log 2>&1' > /etc/cron.d/janjiyan-backup
sudo -u janjiyan /srv/janjiyan/current/deploy/backup.sh
```

- Butuh `mysqldump` 26.x di host (bagian 2). Database default `janjiyan_rust` (`DB_NAME` untuk mengganti).
- Cron memakai jam host. VPS sekarang UTC+8, jadi `30 3` = 02:30 WIB (host UTC: pakai `30 19`). Hasil: `db-<waktu>.sql.gz` + `uploads-<waktu>.tar.gz` di `/srv/janjiyan/backups`, dihapus setelah 14 hari.
- Salinan di luar VPS (wajib menurut PRD): set `OFFSITE=user@host:/backups/janjiyan` di baris cron (butuh SSH key user `janjiyan` ke host itu), atau tarik dari mesin lain dengan `rsync`.

### Uji restore (sebulan sekali)

```bash
B=/srv/janjiyan/backups; D=$(ls -t $B/db-*.sql.gz | head -1); U=$(ls -t $B/uploads-*.tar.gz | head -1)
# MySQL di Docker: jalankan mysql sebagai root container (bagian 2), bukan user janjiyan_rust
mysql -e "CREATE DATABASE janjiyan_restore_test CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
gunzip -c "$D" | mysql janjiyan_restore_test
mysql -e "SELECT COUNT(*) FROM janjiyan_restore_test.shops; SELECT COUNT(*) FROM janjiyan_restore_test.orders"
mkdir -p /tmp/restore-test && tar -C /tmp/restore-test -xzf "$U" && find /tmp/restore-test -type f | wc -l
mysql -e "DROP DATABASE janjiyan_restore_test" && rm -rf /tmp/restore-test
```

Jumlah toko/order harus sama dengan produksi (selisih order sejak jam backup wajar).

## 7. Update versi

```bash
# di Mac
deploy/build.sh && scp dist/janjiyan-<commit>.tar.gz* janjiyan-vps:/tmp/
# di VPS (root)
cd /srv/janjiyan/releases && tar -xzf /tmp/janjiyan-<commit>.tar.gz
R=/srv/janjiyan/releases/janjiyan-<commit>
ln -sfn /srv/janjiyan/shared/.env "$R/.env" && ln -sfn /srv/janjiyan/shared/storage "$R/storage"
chown -R janjiyan:janjiyan "$R"
sudo -u janjiyan /srv/janjiyan/current/deploy/backup.sh
cd "$R" && sudo -u janjiyan ./janjiyan migrate --force
ln -sfn "$R" /srv/janjiyan/current
cp "$R"/deploy/systemd/janjiyan-* /etc/systemd/system/ && systemctl daemon-reload
systemctl restart janjiyan-web janjiyan-queue
curl -fsS http://127.0.0.1:8000/up
```

Rollback: arahkan `current` ke rilis lama, `systemctl restart janjiyan-web janjiyan-queue`. Migrasi hanya maju (forward-only), jadi rilis lama harus tahan dengan skema baru; kalau tidak, restore DB dari backup sebelum update.
Simpan 3 rilis terakhir di `releases/`, hapus sisanya.

## 8. Restore ke VPS baru (< 2 jam)

| Langkah | Perkiraan |
|---|---|
| Buat VPS, langkah 2 (paket, user, folder, MySQL, database + user) | 20 menit |
| Salin arsip rilis terakhir + backup terbaru (`db-*.sql.gz`, `uploads-*.tar.gz`) dari off-site | 10 menit |
| Langkah 3 tanpa migrasi; salin `.env` dari catatan rahasia (password manager) | 10 menit |
| `gunzip -c db-*.sql.gz \| mysql janjiyan_rust`; `tar -C /srv/janjiyan/shared/storage/app -xzf uploads-*.tar.gz`; `chown -R janjiyan:janjiyan /srv/janjiyan/shared` | 15 menit |
| `./janjiyan migrate --force` (aman, hanya migrasi yang belum jalan) | 2 menit |
| Langkah 4 (systemd) + 5 (Caddy, token Cloudflare) | 20 menit |
| Ganti A record `bebasuhan.com`, `*`, `www` ke IP baru (TTL rendah, 1–5 menit) | 5 menit |
| Cek `/up`, landing, login app, halaman toko, link lacak, kirim WA uji, panel admin | 15 menit |
| Pasang cron backup (langkah 6) | 5 menit |

Total sekitar 1 jam 45 menit. Syarat: backup off-site jalan, `.env` produksi tersimpan di password manager, dan arsip rilis terakhir tersimpan di luar VPS.
