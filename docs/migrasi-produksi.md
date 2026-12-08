# Rencana pindah produksi: Janjiyan Next (janjiyan.web.id) → Bebasuhan Rust (bebasuhan.com)

## Keputusan rebrand (pemilik, 7 Desember 2026)

Nama produk sekarang **Bebasuhan**, pengganti Janjiyan. Nama Janjiyan tidak dipakai lagi di apa pun yang dilihat pengguna. `bebasuhan.com` bukan sekadar domain baru (rencana awal salah paham: hanya ganti domain).

- Rebrand di kode: branch `feat/rebrand-bebasuhan`. Semua teks pengguna (judul, UI, landing, `/harga`, `/privasi`, email, notifikasi WA, nota, PDF standee, nama file ekspor Excel, seeder demo, `APP_NAME`) jadi Bebasuhan.
- Tetap `janjiyan` (internal, tidak terlihat pengguna): repo/folder, crate + binary `janjiyan`, database `janjiyan_rust`, user Linux + `/srv/janjiyan`, service `janjiyan-*`, variabel env `JANJIYAN_*`, nama tabel/kolom, client Google "Janjiyan prod", domain lama `janjiyan.web.id` (redirect).
- `deploy/migrate-from-next.sql` mengganti teks "Janjiyan" → "Bebasuhan" di template WA saat menyalin (`REPLACE` di `SELECT`; DB `janjiyan` tidak ditulis). Dump Fase 0: tidak ada teks "janjiyan" di kolom teks mana pun.
- Prefix platform `JJY` → `BSH`: nomor tagihan Pro baru (`BSH-2612-XXXXXX`) dan kode order bawaan toko tanpa prefix. Nomor/kode lama yang sudah ada tetap `JJY`. Default kolom `shops.order_prefix` di migrasi lama tetap `JJY` (forward-only; kode selalu mengisi prefix sendiri).
- Cookie session ikut `APP_NAME`: sekarang `bebasuhan_session` (semua user memang login ulang saat pindah). Jangan ganti `APP_NAME`/`SESSION_COOKIE` lagi tanpa alasan: semua user logout.
- **Rebrand wajib sudah di `main` dan ikut build sebelum Fase C/D.** `shared/.env` produksi: `APP_NAME=Bebasuhan`.

Dokumen kerja untuk sesi berikutnya. Kerjakan fase **berurutan**. Tiap fase selesai = laporan ke pemilik, tunggu "lanjut" sebelum fase berikutnya.

## Aturan keras

- **Database live `janjiyan` (Next) tidak boleh ditulis.** Hanya `SELECT` / `mysqldump --single-transaction`. Tidak ada `migrate`, `ALTER`, `UPDATE`, `DELETE`, `TRUNCATE`, `DROP` ke database itu.
- **Repo Next (`~/Developer/janjiyan`) read-only.** Tidak diubah, tidak di-deploy ulang.
- **Jangan hapus volume Docker** (`mysql-data`, `caddy-data`). Jangan `docker compose down -v`.
- **Jangan tampilkan isi `.env` produksi** atau rahasia apa pun. Cek hanya nama variabel + panjang nilai. Token diisi pemilik sendiri lewat `nano`.
- **Jangan ubah firewall, konfigurasi SSH, atau security group Tencent.**
- SSH: `ssh ubuntu@43.173.21.218`. Perintah yang mengubah VPS (restart, install, buat DB/user, ubah compose, Caddy) **hanya** di fase yang sudah disetujui pemilik di sesi itu.
- Lokal: semua check wajib lulus sebelum ke VPS: `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, `npm run build`, `npm run check`.
- Jangan commit/push tanpa perintah "commit push main".

## Kondisi awal (dicek read-only, 7 Desember 2026)

| | |
|---|---|
| VPS | Tencent, Ubuntu 26.04, x86_64, glibc 2.43, 2 CPU, RAM 1,9 GB (sisa ±650 MB) + swap 2 GB, disk sisa 14 GB |
| Stack live | Docker Compose di `~/janjiyan/src`: `mysql` (mysql:26.10, port **tidak** dibuka ke host), `app` (Next), `caddy` (pegang 80/443, wildcard `*.janjiyan.web.id`), `cron` |
| Data live (`janjiyan`) | ±1 toko, 3 user, 19 order, 39 item, 16 pelanggan, 63 audit log, 5 pengeluaran, 3 bukti bayar, 1 voucher (angka `table_rows` InnoDB = perkiraan) |
| Upload | `~/janjiyan/data/uploads` 812 KB |
| Backup | **Belum ada** (`~/janjiyan/backups` kosong, T7.13 Next belum dikerjakan) |
| Domain lama | `janjiyan.web.id` di Cloudflare (DNS only) |
| Domain baru | `bebasuhan.com`, NS sudah pindah ke Cloudflare (Fase B selesai) |
| WA | Fonnte belum dibeli, WA belum jalan di versi mana pun |
| Binary Rust | `deploy/build.sh` → ELF x86-64, butuh glibc ≥ 2.35 (cocok) |

## Beda skema Next vs Rust (hasil diff `information_schema`)

- Hanya di Next: `user`, `account`, `session`, `verification`, `platform_admins`, `platform_wa_templates`, `__drizzle_migrations`.
- Hanya di Rust: `users`, `sessions`, `cache`, `cache_locks`, `jobs`, `job_batches`, `job_batch_jobs`, `failed_jobs`, `migrations`.
- Tabel domain lain: **nama kolom sama**. Bedanya tipe: `int` → `bigint unsigned`, `timestamp` → `datetime(6)`. Aman (melebar).
- **Id user**: Next `varchar(36)` (UUID), Rust `bigint`. Kolom yang menyimpan id user:
  `audit_logs.actor_user_id`, `campaign_queue.sent_by`, `expenses.created_by`, `order_status_logs.user_id`, `orders.created_by`, `payment_proofs.verified_by`, `shop_members.user_id`, `staff_invitations.invited_by`, `standee_requests.created_by`, `subscription_payments.created_by`, `subscription_payments.verified_by`.
- Kolom kecil: `shop_wa_templates.created_at` hanya di Next (buang); `reviews.updated_at` dan `vouchers.updated_at` hanya di Rust (isi = `created_at`).
- **Password**: Next (Better Auth) hash scrypt di `account.password`; Rust bcrypt di `users.password`. **Tidak kompatibel.** `users.password` boleh NULL.
- Login Google Rust menautkan akun lewat **email terverifikasi** (`src/http/handlers/social.rs`), jadi akun Google lama otomatis nyambung asal email sama dan `email_verified_at` terisi.

Kesimpulan: database baru `janjiyan_rust`, diisi dengan salin data read-only dari `janjiyan`.

---

## Fase 0 — Backup live dulu (VPS, read-only)

Tujuan: punya cadangan sebelum apa pun. Tidak mengubah data.

1. Dump read-only dari container ke file di VPS, lalu tarik ke Mac:
   ```bash
   ssh ubuntu@43.173.21.218 'mkdir -p ~/janjiyan/backups && cd ~/janjiyan/src && docker compose --env-file ../.env exec -T mysql sh -c "MYSQL_PWD=\$MYSQL_ROOT_PASSWORD mysqldump -uroot --single-transaction --quick --no-tablespaces --skip-masking-policies janjiyan" | gzip > ~/janjiyan/backups/janjiyan-pre-migrasi-$(date -u +%Y%m%d-%H%M).sql.gz'
   ssh ubuntu@43.173.21.218 'tar -C ~/janjiyan/data -czf ~/janjiyan/backups/uploads-pre-migrasi-$(date -u +%Y%m%d-%H%M).tar.gz uploads'
   rsync -av ubuntu@43.173.21.218:janjiyan/backups/ ~/janjiyan-backups/
   ```
2. Cek file: `gzip -t`, `tar -tzf`, dan dump berisi `CREATE TABLE` sejumlah tabel live.
3. Hitung baris pasti per tabel (bukan perkiraan) dan simpan sebagai acuan (`SELECT COUNT(*)` per tabel) di `~/janjiyan-backups/counts-<waktu>.txt`.

**Selesai bila:** dump + arsip upload ada di VPS dan di Mac, lolos cek, hitungan baris tersimpan.

## Fase A — Persiapan di lokal (tidak menyentuh VPS)

Branch: `feat/migrasi-produksi`.

### A1. Samakan fitur dengan Next terbaru
- **Wajib:** "Template resmi WA Otomatis" di panel admin WA (Next: `app/admin/(panel)/wa/page.tsx`, `components/wa/wa-template-editor.tsx`, `lib/data/wa-templates.ts`, `lib/wa/templates.ts`, tabel `platform_wa_templates`, commit `ddbca71`). Rust belum punya tabel maupun editornya. Buat migrasi `platform_wa_templates` (kolom sama dengan Next: `id`, `event` unik, `template`, `created_at`, `updated_at`), editor di `admin/wa`, pemakaian di pengirim WA, audit, dan tes.
- **Cek satu per satu** commit Next setelah titik port Rust, minimal:
  `0e404c4` toast global, `9cd677e` toolbar format WA + emoji + preset + bubble, `3e92be9` tab order ditutup + sidebar `/pengaturan`, `93a4c44` kartu stempel multi-milestone + preview, `15a3714` copy landing/harga.
  Cara: `git -C ../janjiyan log --oneline` lalu `git show --stat <commit>`, bandingkan dengan Rust. Catat tiap commit: sudah ada / dibuat / sengaja beda (alasan).
- Beda yang sudah diketahui dan disengaja: staf ke halaman terlarang dapat 403 (Next redirect ke `/`), keputusan T5.01.

### A2. Script salin data `deploy/migrate-from-next.sql`
Dijalankan dengan user MySQL yang hanya punya `SELECT` di `janjiyan` dan hak penuh di `janjiyan_rust`. Isi:

1. `SET time_zone = '+00:00';` **wajib**: kolom `timestamp` Next dikonversi dari zona sesi saat dibaca; tanpa ini jam bergeser saat masuk `datetime(6)`.
2. `SET FOREIGN_KEY_CHECKS = 0;` selama load, nyalakan lagi di akhir.
3. `users` dari `janjiyan.user`:
   - `name`, `email` (lowercase), `created_at`, `updated_at`;
   - `email_verified_at` = `created_at` bila `email_verified = 1`, selain itu NULL;
   - `is_admin` = 1 bila ada di `platform_admins`;
   - `password` = NULL (lihat A3);
   - `provider='google'`, `provider_id=account.account_id` bila ada baris `account` dengan `provider_id='google'`.
4. Tabel peta `janjiyan_rust.tmp_user_map(old_id varchar(36) primary key, new_id bigint)` dari join email. Dihapus di akhir.
5. Tiap tabel domain: `INSERT INTO janjiyan_rust.<t> (<kolom>) SELECT <kolom> FROM janjiyan.<t>`, **id dipertahankan**, kolom user diganti `LEFT JOIN tmp_user_map`. Urutan: induk dulu (shops, branches, services, customers, vouchers, orders, order_items, ...) supaya mudah dicek.
6. `platform_wa_templates` disalin (setelah A1). `platform_settings` disalin.
7. Tidak disalin: `session`, `verification`, `account` (selain dipakai untuk peta Google), `__drizzle_migrations`. Tabel Laravel (`sessions`, `cache`, `jobs`, ...) mulai kosong; semua user login ulang.
8. Di akhir: query cek jumlah baris tiap tabel sumber vs tujuan, `SUM(orders.total)` sama, tidak ada kolom user yang NULL padahal sumbernya terisi.

Cek tambahan saat latihan: nilai enum (status order, plan, dsb.) sama persis; format key upload di DB (`logo`, `banner`, foto order, bukti bayar) cocok dengan letak file di `storage/app/uploads`.

### A3. Password lama
Pilihan (putuskan bersama pemilik di fase ini):
- **(disarankan)** Password NULL. 3 user masuk lewat Google atau "Lupa password" (butuh Resend jalan di `bebasuhan.com`, Fase B).
- Tambah fallback cek hash scrypt Better Auth saat login, lalu simpan ulang sebagai bcrypt. Lebih banyak kode, hanya untuk 3 user.

### A4. Latihan penuh di lokal
1. Buat DB lokal `janjiyan_next_copy`, import dump Fase 0 ke sana.
2. Buat DB lokal kosong `janjiyan_rust_rehearsal`, jalankan `migrate --force` Rust ke sana (`DATABASE_URL` sementara lewat env, jangan ubah `.env`).
3. Jalankan `migrate-from-next.sql`, cek hasil query A2.8.
4. Salin upload dari arsip Fase 0 ke `storage/app/uploads` salinan.
5. Jalankan app terhadap DB latihan, cek di browser: halaman toko, `/t/<token>` order lama, `/r/<token>`, nota, dashboard owner (order, pelanggan, laporan, pengeluaran), admin, login Google/lupa password.
6. Ulangi dari langkah 1 sampai bersih tanpa edit manual.

### A5. Sesuaikan file deploy dengan VPS asli
`deploy/` dan `docs/deploy.md` saat ini menganggap VPS kosong. Ubah ke kondisi nyata:
- **MySQL:** pakai MySQL Docker yang sudah ada (RAM tidak cukup untuk mysqld kedua). Buka port hanya ke host: file `~/janjiyan/rust-mysql-port.yml` (di luar `src/`, supaya tidak terhapus `rsync --delete`):
  ```yaml
  services:
    mysql:
      ports: ["127.0.0.1:3306:3306"]
  ```
  dipakai dengan `docker compose --env-file ../.env -f docker-compose.yml -f ../rust-mysql-port.yml up -d mysql`. Ini membuat ulang container mysql (Next putus ±30 detik); data aman di volume.
- `deploy/systemd/*.service`: `After=` / `Wants=` ganti `mysql.service` → `docker.service`.
- `deploy/Caddyfile`: tambah redirect domain lama (lihat Fase D) dan token per zona:
  ```
  (tls_bebasuhan) { tls { dns cloudflare {env.CF_TOKEN_BEBASUHAN} } }
  (tls_janjiyan)  { tls { dns cloudflare {env.CF_TOKEN_JANJIYAN} } }
  janjiyan.web.id, www.janjiyan.web.id { import tls_janjiyan
      redir https://bebasuhan.com{uri} permanent }
  *.janjiyan.web.id { import tls_janjiyan
      redir https://{labels.3}.bebasuhan.com{uri} permanent }
  ```
  (`{labels.3}` = label paling kiri pada `x.janjiyan.web.id`; uji dengan `caddy adapt` + `curl -I`.)
- `docs/deploy.md`: bagian MySQL & Caddy ditulis ulang sesuai di atas; bagian "VPS kosong" tetap sebagai jalur restore.
- Backup (`deploy/backup.sh`) tetap memakai `mysqldump` host ke `127.0.0.1:3306` (butuh `mysql-client` di host) atau `docker compose exec`; pilih satu, uji.

**Selesai bila:** A1–A5 beres, semua check lokal lulus, latihan A4 bersih, laporan + "commit push main".

## Fase B — Domain bebasuhan.com & layanan luar (dikerjakan pemilik, dipandu)

1. Cloudflare → *Add a site* `bebasuhan.com` (Free).
2. Record DNS (semua **DNS only**, awan abu-abu): `A @`, `A *`, `A www` → `43.173.21.218`.
3. Hostinger hPanel → Domains → `bebasuhan.com` → Nameservers → *Change* → isi 2 nameserver dari Cloudflare. Tunggu status Cloudflare "Active" (menit sampai 24 jam). Cek: `dig NS bebasuhan.com +short`, `dig A app.bebasuhan.com +short`.
4. Token Cloudflare baru: *Zone → DNS → Edit*, hanya zona `bebasuhan.com`. Disimpan pemilik, nanti jadi `CF_TOKEN_BEBASUHAN`.
5. Email (opsional): Cloudflare Email Routing untuk `@bebasuhan.com`.
6. Resend: tambah domain `bebasuhan.com`, pasang record DNS yang diminta, tunggu *Verified*.
7. Google OAuth (client "Janjiyan prod"): tambah redirect `https://app.bebasuhan.com/auth/google/callback` dan origin `https://app.bebasuhan.com`. Redirect lama biarkan sampai Fase D selesai.
8. Fonnte (saat nomor dibeli): webhook `https://app.bebasuhan.com/api/webhooks/fonnte?secret=<FONNTE_WEBHOOK_SECRET>`.

**Selesai bila:** NS aktif di Cloudflare, `dig` menunjuk ke VPS, token siap, Resend verified, redirect Google ditambah.

**Hasil (selesai 7 Desember 2026, dikerjakan pemilik, dicek dengan `dig`):**
- Cloudflare zona `bebasuhan.com` aktif (NS `james` / `mckinley.ns.cloudflare.com`). `A @`, `A *`, `A www` → `43.173.21.218`, DNS only. Tidak ada AAAA/CAA.
- Token `CF_TOKEN_BEBASUHAN` (hanya zona `bebasuhan.com`, DNS Edit) disimpan pemilik.
- Resend: `bebasuhan.com` Verified, region Tokyo, record `send.*` + `resend._domainkey`. API key baru (Sending access, hanya `bebasuhan.com`) disimpan pemilik.
- Cloudflare Email Routing: `hello@bebasuhan.com` diteruskan ke Gmail pemilik. MX `route1-3` + SPF root.
- Google OAuth client "Janjiyan prod": origin `https://app.bebasuhan.com`, redirect `https://app.bebasuhan.com/auth/google/callback`, authorized domain `bebasuhan.com`. Redirect lama tetap. Branding: App name "Bebasuhan", home `https://bebasuhan.com`, privasi `https://bebasuhan.com/privasi`, tanpa logo (logo memicu verifikasi). Status "In production", scope default (profile + email).
- Fonnte: dilewati, nomor belum dibeli (langkah 8 menyusul).

## Fase C — Uji coba di VPS (Next tetap melayani pengguna)

Butuh persetujuan pemilik di sesi itu.

1. Backup ulang seperti Fase 0.
2. Buka port MySQL ke `127.0.0.1` (A5). Pilih jam sepi. Cek Next tetap normal: `curl -sI https://janjiyan.web.id`.
3. Buat DB + user baru (root lewat container):
   ```sql
   CREATE DATABASE janjiyan_rust CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
   CREATE USER 'janjiyan_rust'@'%' IDENTIFIED BY '<acak>';
   GRANT ALL PRIVILEGES ON janjiyan_rust.* TO 'janjiyan_rust'@'%';
   GRANT SELECT ON janjiyan.* TO 'janjiyan_rust'@'%';
   ```
   (`%` karena koneksi dari host masuk lewat jaringan Docker. Port hanya terbuka di 127.0.0.1.)
4. Siapkan host: user `janjiyan`, folder `/srv/janjiyan/{releases,shared,backups}`, `mysql-client` (untuk backup), sesuai `docs/deploy.md`.
5. Build arsip terbaru di Mac (`deploy/build.sh`), kirim, ekstrak, symlink, isi `shared/.env` (pemilik isi rahasia; `DATABASE_URL` ke `127.0.0.1/janjiyan_rust`, `ROOT_DOMAIN=bebasuhan.com`, `APP_NAME=Bebasuhan`, `APP_URL=https://app.bebasuhan.com`, `APP_ENV=production`, `APP_DEBUG=false`, `APP_KEY` baru).
6. `./janjiyan migrate --force` (ke `janjiyan_rust` saja), lalu `mysql ... < deploy/migrate-from-next.sql`, cek query A2.8.
7. Salin upload: `cp -a ~/janjiyan/data/uploads/. /srv/janjiyan/shared/storage/app/uploads/` lalu `chown -R janjiyan:janjiyan`.
8. Nyalakan `janjiyan-web` dan `janjiyan-queue` saja (scheduler **belum**, supaya tidak ada notifikasi/expiry ganda dengan cron Next).
9. Tes dari Mac lewat tunnel tanpa menyentuh Caddy:
   ```bash
   ssh -L 8000:127.0.0.1:8000 ubuntu@43.173.21.218
   curl -H 'Host: app.bebasuhan.com' http://127.0.0.1:8000/up
   ```
   Cek halaman toko, lacak order lama, dashboard, admin (pakai header Host per subdomain).
10. Matikan lagi `janjiyan-web`/`janjiyan-queue` atau biarkan, sesuai keputusan pemilik.

**Selesai bila:** app Rust jalan di VPS dengan salinan data, semua halaman uji lolos, Next tetap normal.

**Hasil (7 Desember 2026, ±15.00–15.20 WIB, rilis `janjiyan-1d5ddec`; jam VPS UTC+8, jadi 16.xx di journal = 15.xx WIB):**
- Cek lokal lulus: `cargo test` 171/0 gagal, `clippy` 0 peringatan, `fmt --check`, `npm run check`, `npm run build`.
- **1. Backup:** `janjiyan-fase-c-20261207-0802.sql.gz`, `uploads-fase-c-20261207-0802.tar.gz`, `SHA256SUMS-fase-c-…`, `counts-before/after-…` di `~/janjiyan/backups` (VPS) dan `~/janjiyan-backups` (Mac). sha256, `gzip -t`, `tar -tzf` lolos, 43 `CREATE TABLE`. Jumlah baris sebelum = sesudah dump = Fase 0 (belum ada data baru).
- **2. Port MySQL:** `~/janjiyan/rust-mysql-port.yml` dipasang. Sebelumnya dicek: project `src`, volume `src_mysql-data` sama, `--dry-run` hanya membuat ulang `mysql`. Jalan di jam kerja (±15.10 WIB) atas izin pemilik. MySQL sehat lagi dalam 13 detik. `ss`: hanya `127.0.0.1:3306`. Next 200 sebelum/sesudah (landing, toko, `/t/<token>`), log `app` bersih.
- **3. DB + user:** `janjiyan_rust` dibuat. Grant: penuh di `janjiyan_rust`, hanya `SELECT` di `janjiyan`. Password hex 48 karakter, dibuat di VPS, hanya ada di `/etc/janjiyan/backup.cnf` (600, `janjiyan`) dan `DATABASE_URL`.
- **4. Host:** user `janjiyan` (system, nologin), `/srv/janjiyan/{releases,shared,backups}`, `shared/storage/{app/uploads,logs}`, `/etc/janjiyan`. `mysql-client` **8.4.13** dari apt Ubuntu (apt tidak punya 26.x). `timedatectl set-timezone UTC` **dilewati**: host UTC+8, dipakai Next juga; kode Rust tidak memakai `chrono::Local`.
- **5. Rilis + `.env`:** `current → releases/janjiyan-1d5ddec`. `.env` diisi skrip tanpa mencetak nilai: `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL`, `GOOGLE_REDIRECT_URI` (`app.bebasuhan.com`), `APP_KEY` baru, `DATABASE_URL`. Disalin dari `.env` Next: `GOOGLE_CLIENT_ID`, `SUPER_ADMIN_EMAIL`, `SUPER_ADMIN_WA_PHONE`, `JANJIYAN_QRIS_STATIC`. **`MAIL_MAILER=log` sengaja** selama Fase C (tidak ada email ke pengguna asli). `RESEND_API_KEY` (key baru `bebasuhan.com`, 36 karakter, `re_…`) diisi pemilik lewat `nano`. `GOOGLE_CLIENT_SECRET` disalin dari `.env` Next atas izin pemilik (client "Janjiyan prod", `GOOGLE_CLIENT_ID` sama persis). File tetap `600 janjiyan:janjiyan`, 50 variabel.
- **6. Migrasi + salin data:** `migrate --force` 44 migrasi. `migrate-from-next.sql` dijalankan dari host sebagai `janjiyan_rust` (bukan root): semua baris A2.8 `ok`, `SUM(total)` 1.464.000 = 1.464.000, `MIGRASI OK`, `tmp_user_map` terhapus.
- **7. Upload:** 12 file = 12 file, semua milik `janjiyan`.
- **8. Service:** `janjiyan-web` + `janjiyan-queue` di-`start` (**tidak** `enable`, jadi tidak ikut nyala saat reboot). Scheduler tidak dipasang. Caddy Docker Next tidak disentuh.
- **9. Tes lewat tunnel** (`ssh -L 18000:127.0.0.1:8000`, header `Host` + `X-Forwarded-Proto: https`):
  - `/up`, `bebasuhan.com` `/`, `/harga`, `/privasi`, `soklenn.` `/`, `/t/<token>` (kode `SKL-VYX6UK`), `/t/<token>/nota` → 200. `/r/<token>` → 302 ke `/t/<token>#ulasan`. Token salah dan subdomain tak dikenal → 404. `app.`/`admin.` tanpa login → 302 ke `/masuk`.
  - Tidak ada "janjiyan" (huruf besar/kecil) di HTML mana pun, `og:site_name` = `Bebasuhan`, judul toko "Soklenn · cuci sepatu · Bebasuhan".
  - 6 gambar upload (`/files/{banner,logo,gallery,service}/…`) → 200 `image/webp`.
  - Jam riwayat status sama dengan Next (1 Des 14.18/14.19): tidak ada geseran zona waktu.
  - Login lewat alur **Lupa password** asli, bukan hash yang ditulis langsung ke DB seperti rencana opsi A (email reset dibaca dari journal karena `MAIL_MAILER=log`): owner masuk, 17 halaman dashboard 200 (beranda, order aktif/selesai/baru, pelanggan, laporan, pengeluaran, ulasan, voucher, loyalti, riwayat, langganan, pengaturan, staf, layanan, galeri, template WA).
  - Admin: 403 dulu (lihat temuan), lalu verifikasi email lewat alur biasa → 6 halaman super-admin 200.
  - Setelah tes, di DB salinan: password user 1 & 2 kembali NULL, `email_verified_at` admin kembali NULL, `sessions` + `cache` dikosongkan. `audit_logs` tetap 63, `jobs`/`failed_jobs` 0. Journal tanpa error.
- Email reset + verifikasi (di journal): tidak ada "janjiyan"; kata itu hanya muncul di nama unit/proses internal.
- **10. RAM:** baseline setelah MySQL dibuat ulang: available 533 MB, swap 869 MB. Rust jalan: web ±45 MB + queue ±30 MB RSS. Setelah tes: available 631 MB, swap 1002 MB (kembali ke level sebelum MySQL dibuat ulang), `si/so` 0 selama pantau. `dockerd` sendiri ±500 MB RSS. Karena swap naik (aturan pemilik), web + queue **dihentikan** setelah tes (`inactive`, `disabled`); swap 1008 MB, available 634 MB setelah berhenti. Keputusan pemilik: **dibiarkan mati** sampai Fase D. Cek ulang Next setelah semua tes: landing, toko, `/t/<token>` 200, `docker compose ps` normal, log `app` sejak langkah 2 tanpa error.

**Temuan untuk Fase D:**
- ~~Admin wajib email terverifikasi~~ **Beres** (setelah Fase C): `share_chrome` mewajibkan email terverifikasi, dan akun super-admin di Next `email_verified = 0`. Sekarang reset password lewat link email ikut mengisi `email_verified_at` (`passwords::reset`, tes `password_reset_verifies_an_unverified_email`). Semua password lama NULL, jadi admin pasti lewat "Lupa password" dan langsung terverifikasi. **Butuh rilis baru**: VPS masih `janjiyan-1d5ddec` (tanpa fix), jadi build + pasang rilis terbaru di Fase D sebelum menyalakan service (docs/deploy.md bagian 7).
- `MAIL_MAILER` ganti `log` → `resend` di Fase D (setelah `RESEND_API_KEY` diisi), lalu restart web + queue.
- ~~`backup.sh` gagal dengan `mysqldump` 8.4~~ **Beres**: flag `--skip-masking-policies` hanya dipakai bila `mysqldump --help` mengenalnya, dan skrip `cd /` dulu (tanpa itu `find` gagal bila dijalankan `sudo -u janjiyan` dari `/home/ubuntu`). Diuji di VPS sebagai `janjiyan` ke folder sementara: exit 0, dump 46 tabel lengkap, 12 file upload; file uji dihapus. Deteksi flag diuji dengan `mysqldump` palsu yang meniru 26.x.
- UID host `janjiyan` (999) = UID `mysql` di container. `/proc/<mysqld>/environ` tetap tertolak (dicek), tapi proses Rust bisa mengirim sinyal ke `mysqld`. Opsional: `usermod -u <uid lain> janjiyan` + `chown -R` saat service mati.
- Setiap `docker compose up` untuk mysql (termasuk deploy Next) wajib ikut `-f ../rust-mysql-port.yml`, kalau tidak port tertutup dan Rust putus.
- `docker compose config` mencetak `DATABASE_URL` Next (password user MySQL `janjiyan`) ke transkrip sesi. Port tidak publik; ganti password itu di Fase E saat Next mati.
- `backup.sh`/`docs/deploy.md` memakai `/etc/janjiyan/backup.cnf`: sudah ada dan benar.

## Fase D — Pindah (jendela ±30 menit, jam sepi)

Butuh persetujuan pemilik di sesi itu. Umumkan ke toko pilot sebelumnya (nama baru Bebasuhan + domain baru).

**Syarat:** rebrand Bebasuhan sudah di `main` dan ada di build yang di-deploy (cek `curl -s https://app.bebasuhan.com/login | grep -c Janjiyan` = 0 setelah pindah).

1. Backup seperti Fase 0 (titik rollback).
2. Hentikan Next yang menulis data: `docker compose --env-file ../.env stop app cron` (mysql & caddy tetap jalan).
3. Salin data final: kosongkan `janjiyan_rust` (drop + create DB, `migrate --force`), jalankan `migrate-from-next.sql`, cek A2.8. Sinkron upload lagi (`rsync -a`).
4. Ganti Caddy: `docker compose --env-file ../.env stop caddy`, lalu nyalakan Caddy native (xcaddy + plugin Cloudflare, `deploy/Caddyfile` versi A5, token `CF_TOKEN_BEBASUHAN` + `CF_TOKEN_JANJIYAN` lewat drop-in systemd). Sertifikat diterbitkan ulang lewat DNS-01.
5. Nyalakan `janjiyan-web`, `janjiyan-queue`, `janjiyan-scheduler.timer`.
6. Smoke test:
   - `https://bebasuhan.com`, `/harga`, `/privasi` → 200; `https://www.bebasuhan.com` → 301.
   - `https://app.bebasuhan.com/up` → 200; login owner (Google / lupa password).
   - `https://admin.bebasuhan.com` → login super-admin.
   - `https://<slug>.bebasuhan.com` dan link lacak order lama `/t/<token>`.
   - `https://<slug>.janjiyan.web.id/t/<token>` → 301 ke alamat yang sama di `bebasuhan.com`.
   - `https://app.janjiyan.web.id` → 301 ke `app.bebasuhan.com`.
   - `journalctl -u janjiyan-web -u janjiyan-queue -n 50` bersih.
7. Pasang cron backup (`deploy/backup.sh`, docs/deploy.md bagian 6), jalankan sekali.

**Rollback** (bila smoke test gagal): `systemctl stop caddy janjiyan-web janjiyan-queue janjiyan-scheduler.timer`, lalu `docker compose --env-file ../.env start caddy app cron`. Database `janjiyan` tidak pernah diubah, jadi Next langsung kembali. Order yang masuk di Rust setelah pindah **tidak** ikut kembali; catat manual bila ada.

**Selesai bila:** semua smoke test lolos, backup harian terpasang.

**Hasil (8 Desember 2026, rilis `janjiyan-c4bcb23`; jam VPS UTC+8, jadi 08.xx di journal = 07.xx WIB):**

Persiapan (7–8 Des, sebelum jendela):
- `deploy/build.sh` pakai `COPYFILE_DISABLE=1` (tar macOS menyelipkan 160 file `._*`). Rilis dikirim, sha256 OK, `._*` dihapus.
- **Caddy native:** repo apt resmi Caddy (Cloudsmith) ditambah, paket `caddy` 2.11.9 dipasang dengan `policy-rc.d` sementara (tidak langsung jalan, 80/443 tetap milik Caddy Docker). `dpkg-divert --local /usr/bin/caddy → /usr/bin/caddy.default`, binari build xcaddy di Mac (`CGO_ENABLED=0`, linux/amd64) dengan `dns.providers.cloudflare`, sha256 `d46ee78e…c8e4`.
- **Token Caddy:** di `/etc/caddy/cf.env` (600 root), dimuat lewat `EnvironmentFile=` di drop-in. Drop-in menimpa `ExecStart` **tanpa `--environ`** (unit resmi memakai `--environ`, yang mencetak token ke journal). Tidak memakai `Environment=` di drop-in: file 644 dan `systemctl show` membocorkannya. Detail: docs/deploy.md bagian 5.
- **Blok B, sertifikat sebelum jendela** (07.35–07.40 WIB): Caddy sementara `systemd-run --unit caddy-preissue -p User=caddy -p Environment=HOME=/var/lib/caddy -p EnvironmentFile=/etc/caddy/cf.env caddy run --adapter caddyfile --config Caddyfile.preissue` (Caddyfile + `http_port 8080`, `https_port 8443`, `auto_https disable_redirects`). Terbit 4 sertifikat Let's Encrypt DNS-01 dalam 17 detik: `bebasuhan.com`, `*.bebasuhan.com`, `janjiyan.web.id`, `*.janjiyan.web.id`. `www.`/`admin.` ditanggung wildcard (Caddy 2.11 tidak menerbitkan per nama), jadi bukan 7. Unit dihentikan, file preissue dihapus, Caddy tetap mati. Email ACME tetap `admin@bebasuhan.com` (belum ada routing `admin@`; tidak menghalangi terbit).
- Pengumuman ke toko pilot dilewati: satu-satunya toko aktif milik pemilik sendiri, website belum dipublikasikan.

Jendela pindah: **mulai 07.54 WIB, live 07.55, cron + RAM 07.56, login owner + admin selesai ±08.15 WIB.** Skrip dikirim sebagai file (`scp`), dijalankan `bash file < /dev/null`, berhenti di error pertama.
1. Next `app` + `cron` dihentikan **dulu**, baru hitung + dump (supaya hitungan = A2.8). `mysql` + `caddy` tetap jalan.
2. Backup `*-fase-d-20261208-0054` (dump root `--single-transaction`, arsip upload, `SHA256SUMS`, `counts-before/after`) di `~/janjiyan/backups` (VPS) dan `~/janjiyan-backups` (Mac). Dump berakhir `Dump completed`, 43 `CREATE TABLE` = 43 tabel dihitung, 12 file upload, sha256 + `gzip -t` + `tar -tzf` lolos di Mac. Hitungan sebelum = sesudah dump = Fase C (tidak ada data baru sejak 7 Des).
3. `DROP` + `CREATE DATABASE janjiyan_rust` (`utf8mb4_unicode_ci`) **sebagai user `janjiyan_rust`**, bukan root container: user ini hanya `SELECT` di `janjiyan`, jadi DB Next tidak bisa tersentuh. `current → janjiyan-c4bcb23`, sisa `._janjiyan-*` di `releases/` dihapus. `migrate --force` 44 migrasi (46 tabel). `migrate-from-next.sql`: semua A2.8 `ok`, `SUM(total)` 1.464.000 = 1.464.000, `MIGRASI OK`. Jumlah baris tiap tabel Rust = hitungan backup (dicek skrip). Upload 12 = 12 file, semua milik `janjiyan`.
4. `MAIL_MAILER=resend` (sed, tanpa mencetak isi). `.env` tetap `600 janjiyan:janjiyan`.
5. `docker compose stop caddy`, `systemctl enable --now caddy`: 80/443 dipegang Caddy native, 0 "obtaining certificate", tidak ada error (hanya warn biasa: Caddyfile belum `caddy fmt`, HTTP/2-3 dilewati di port 80).
6. Unit dari rilis dipasang, `enable --now janjiyan-web janjiyan-queue janjiyan-scheduler.timer`, `/up` 200.
7. Smoke test (dari Mac): `bebasuhan.com`, `/harga`, `/privasi`, `app./up`, `app./masuk`, `soklenn.` → 200; `www.` → 301; `http://` → 308 https; `admin.` → 302 `/masuk`; `/t/<token>` (`SKL-VYX6UK`) + `/nota` → 200, `/r/<token>` → 302; `janjiyan.web.id`, `www.`, `app.`, `soklenn.janjiyan.web.id/t/<token>` → 301 ke alamat yang sama di `bebasuhan.com`, diikuti → 200. "janjiyan" di `/masuk` dan halaman toko: 0. `og:site_name` = Bebasuhan. Sertifikat `admin.` = `*.bebasuhan.com`. Login owner lewat Google: dashboard Soklenn 7 aktif + 12 selesai = 19 order. Admin (`is_admin`, akun Google, sudah terverifikasi) lewat "Lupa password": email Resend nyata sampai, reset berhasil → `admin.bebasuhan.com` panel super-admin 200. Subjek email masih default framework Inggris "Reset your password" (Next: "Atur ulang password …"): masuk pekerjaan penyamaan UI/UX. Journal web/queue/scheduler: 0 error. Scheduler tiap menit (`pickup-reminders`, `wa-queue`), `jobs`/`failed_jobs` 0.
8. Cron `/etc/cron.d/janjiyan-backup` = `30 3 * * *` **jam host** (VPS UTC+8 → 02.30 WIB). `30 19` dari dokumen lama salah untuk host ini (= 18.30 WIB, jam ramai); docs/deploy.md + `backup.sh` sudah dibetulkan. Dijalankan sekali sebagai `janjiyan`: `backup ok`, 46 tabel, 12 file.
9. RAM: available 814–879 MB, swap turun 1,2 GB → 980 MB (Next app + cron + caddy mati), `si/so` ±0.

Catatan setelah pindah:
- Session per host (cookie tanpa `Domain`): login/logout di `admin.` terpisah dari `app.`. **Sama dengan Next** (Better Auth host-only, `lib/auth.ts`), bukan regresi. Akun super-admin tanpa toko yang masuk di `app.` diarahkan ke `/mulai` (Next juga: `app/dash/page.tsx`). Jangan buat toko dengan akun admin.
- Pemilik minta UI/UX sama 100% dengan Next: dikerjakan di sesi/branch terpisah (bukan bagian Fase D).
- `sessions` cepat bertambah (52 baris dalam ±20 menit: setiap kunjungan tanpa cookie membuat baris, driver `database`, termasuk crawler). Baris kedaluwarsa dihapus otomatis lewat lottery 2/100 request (docs framework `session.md`), tanpa job terjadwal. Pantau ukurannya di Fase E.
- Rollback tidak dipakai. `/tmp/rb.sh` di VPS tetap ada sampai Fase E.

## Fase E — Setelah pindah

- 1–2 minggu: pantau log, disk (`df -h`), RAM (`free -h`), backup harian + tarik ke luar VPS.
- **Ganti password user MySQL `janjiyan` (Next)**: pernah tercetak ke transkrip lewat `docker compose config` (Fase C). Lakukan setelah Next pasti tidak dipakai lagi (ubah juga `~/janjiyan/.env` supaya rollback tetap bisa, atau terima rollback butuh langkah ekstra).
- Opsional: `usermod -u <uid lain> janjiyan` + `chown -R` (`/srv/janjiyan`, `/etc/janjiyan`) saat semua service `janjiyan-*` mati, karena UID 999 = UID `mysql` di container.
- Hapus sisa `/tmp` VPS: `janjiyan-c4bcb23.tar.gz(.sha256)`, `caddy`, `p3a.sh`, `p3b.sh`, `pb.sh`, `w1.sh`–`w4.sh`, `rb.sh`, `w2-migrate.log`.
- Repo apt Caddy (Cloudsmith) + `dpkg-divert /usr/bin/caddy`: `apt upgrade` aman (binari paket ke `caddy.default`). Upgrade Caddy = build xcaddy ulang di Mac + `install` (docs/deploy.md bagian 5). Hapus `/etc/caddy/Caddyfile.orig` bila tidak perlu.
- Opsional: rule Email Routing `admin@bebasuhan.com` → Gmail (email ACME Let's Encrypt), atau ganti email di `deploy/Caddyfile` ke `hello@`.
- Rapikan `deploy/Caddyfile` dengan `caddy fmt` (warn di journal).
- Uji restore sekali (docs/deploy.md bagian 6) ke database scratch.
- Container `app`, `cron`, `caddy` Next tetap **stopped** (jangan dihapus) selama masa pantau. Setelah aman: hapus container + image Next untuk membebaskan RAM/disk, **tanpa** menghapus volume `mysql-data`.
- Database `janjiyan` disimpan sebagai arsip read-only. Hapus hanya atas keputusan pemilik, setelah dump arsip disimpan di luar VPS.
- **`janjiyan.web.id` wajib tetap diperpanjang**: QR standee cetak dan link WA lama memakai domain itu.
- Opsional: ganti nama client Google OAuth "Janjiyan prod" (internal, tidak terlihat pengguna; layar izin sudah "Bebasuhan"). Hapus redirect/origin `janjiyan.web.id` lama setelah masa pantau.
- Opsional nanti: pindah MySQL ke native (jalur `docs/deploy.md`), Cloudflare Proxied + SSL Full (strict).

## Risiko

| Risiko | Penanganan |
|---|---|
| Jam bergeser saat salin `timestamp` → `datetime` | `SET time_zone='+00:00'` di script; cek beberapa order di latihan |
| Fitur Next yang belum ada di Rust terlewat | A1 cek per commit, ditulis di laporan |
| RAM 1,9 GB penuh saat Next + Rust jalan bersamaan (Fase C) | Pantau `free -h`; binary Rust kecil, tapi hentikan Rust bila swap naik |
| Notifikasi / expiry ganda saat dua versi aktif | Scheduler Rust baru dinyalakan di Fase D setelah cron Next berhenti |
| Sertifikat gagal terbit (NS belum aktif, token salah) | Fase B selesai dulu; `caddy validate`; rollback Fase D |
| Password lama tidak bisa dipakai | Google login / lupa password (A3), beri tahu 3 user |
| `trust_proxies` hanya `127.0.0.1`/`::1` | Caddy native di host, jadi cocok. Bila Caddy tetap di Docker, tambah subnet Docker |
| Rollback kehilangan order setelah pindah | Pindah di jam sepi, putuskan rollback cepat (≤ 30 menit) |
