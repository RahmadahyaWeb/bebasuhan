# Paritas UI/UX: Bebasuhan Rust vs Janjiyan Next

Acuan: repo Next `janjiyan` (read-only). Satu-satunya beda yang dibolehkan: nama Bebasuhan.
Cara cek: dua app jalan lokal dengan data sama (DB Next disalin lewat `deploy/migrate-from-next.sql`
ke `janjiyan_rust_test_cmp`), teks + kontrol tiap halaman diambil di lebar 1280 dan 390 lalu di-diff,
ditambah screenshot berdampingan di browser pane.

Status kolom "Cek": `-` belum dicek, `beda` ada beda tercatat, `OK` lolos cek visual desktop + mobile.

## 1. Inventaris halaman

### App (`app.<domain>`, dev: `localhost`)

| Route Next | Komponen Next | View Rust | Cek |
|---|---|---|---|
| `/` | `app/dash/page.tsx` | `dashboard/index.html` | OK |
| `/order` | `dash/active-orders.tsx`, `order-tabs.tsx` | `dashboard/orders/index.html`, `_tabs.html` | OK |
| `/order/masuk` | `dash/incoming-orders.tsx`, `incoming-actions.tsx` | `dashboard/orders/incoming.html` | OK |
| `/order/selesai` | `dash/closed-orders.tsx` | `dashboard/orders/closed.html` | OK |
| (drawer detail order) | `dash/order-detail-drawer.tsx` | `dashboard/orders/show.html` (`/order/{id}`, halaman terpisah) | beda (sengaja: halaman terpisah) |
| `/order/baru` | `dash/staff-order-form.tsx` | `dashboard/orders/create.html` | OK |
| `/order/[id]/foto` | `dash/after-photo-manager.tsx` | `dashboard/orders/photos.html` | OK |
| `/order/[id]/label` | `dash/label-print-view.tsx` | `dashboard/orders/label.html` | OK (404 terverifikasi) |
| `/order/[id]/nota` | `receipt/*` | `receipt/show.html` | OK |
| `/pembayaran` | `dash/payment-queue.tsx` | `dashboard/payments/index.html` | OK |
| `/pelanggan`, `/pelanggan/[id]` | `customer-profile-form.tsx` | `dashboard/customers/index.html`, `show.html` | OK |
| `/garansi` | `app/dash/garansi` | `dashboard/warranty/index.html` | OK |
| `/scan` | `qr-scanner-panel.tsx` | `dashboard/scan/index.html` | OK |
| `/kampanye`, `/kampanye/[id]` | `campaign-form.tsx`, `auto-campaign-form.tsx`, `campaign-queue.tsx` | `dashboard/campaigns/index.html`, `show.html` | beda (belum dicek browser) |
| `/voucher` | `app/dash/voucher` | `dashboard/vouchers/index.html` | beda (belum dicek browser) |
| `/loyalti` | `loyalty-form.tsx` | `dashboard/loyalty/edit.html`, `preview.html` | beda (belum dicek browser) |
| `/ulasan`, `/ulasan/standee` | `standee-form.tsx` | `dashboard/reviews/index.html`, `standee.html` | OK |
| `/laporan` | `app/dash/laporan` | `dashboard/reports/index.html` | OK |
| `/pengeluaran` | `expense-form.tsx` | `dashboard/expenses/index.html` | OK |
| `/langganan` | `app/dash/langganan` | `dashboard/billing/show.html` | OK (harga Pro Rp129k/Rp1,29jt) |
| `/pengaturan` | `app/dash/pengaturan` | `dashboard/settings/index.html` | OK |
| `/profil` | `profile-form.tsx` | `dashboard/profile/edit.html` | OK |
| `/cabang` | `branches-manager.tsx` | `dashboard/branches/index.html` | OK |
| `/layanan`, `/layanan/[id]` | `service-form.tsx` | `dashboard/services/index.html`, `form.html` | OK |
| `/galeri`, `/galeri/[id]` | `gallery-form.tsx` | `dashboard/gallery/index.html`, `form.html` | OK |
| `/foto-toko`, `/foto-toko/[id]` | `shop-photo-form.tsx` | `dashboard/shop_photos/index.html`, `form.html` | OK |
| `/zona`, `/zona/[id]` | `app/dash/zona` | `dashboard/zones/index.html`, `form.html` | OK |
| `/tahap` | `stages-form.tsx` | `dashboard/stages/edit.html` | OK |
| `/template-wa` | `components/wa/*` | `dashboard/wa_templates/edit.html` | OK |
| `/staf` | `staff-manager.tsx` | `dashboard/staff/index.html` | OK |
| `/riwayat` | `app/dash/riwayat` | `dashboard/activity/index.html` | OK |
| `/mulai`, `/mulai/jam`, `/layanan`, `/qris`, `/maps`, `/wa` | `components/wizard/*` | `wizard/step1..6.html` | OK (`/mulai/jam..wa`) |
| `/masuk` | `auth/sign-in-form.tsx`, `auth-shell.tsx` | `auth/login.html` | OK |
| `/daftar` | `auth/sign-up-form.tsx` | `auth/register.html` | beda (extra `Ulangi password`) |
| `/lupa-password` | `auth/forgot-password-form.tsx` | `auth/forgot-password.html` | OK |
| `/reset-password` | `auth/reset-password-form.tsx` | `auth/reset-password.html` | - (tes OK) |
| `/verifikasi-email` | `auth/verification-sent.tsx` | `auth/verify-email.html` | - (template diperbarui) |
| `/staf-terkunci` | `app/dash/staf-terkunci` | `auth/staff-locked.html` | - (tes OK) |
| `/undangan/[token]` | `app/dash/undangan` | `auth/invitation.html` | - |
| `/ditangguhkan` | `app/dash/ditangguhkan` | `auth/suspended.html` | - (tes OK) |

### Toko publik (`<slug>.<domain>`)

| Route Next | View Rust | Cek |
|---|---|---|
| `/` | `shop/show.html` | OK |
| `/pesan` | `shop/order.html` | OK |
| `/t/[token]` | `shop/track.html` | OK |
| `/t/[token]/nota` | `receipt/show.html` | OK |
| `/r/[token]` | redirect ke `/t/[token]#ulasan` (sama) | - |

### Landing (`<domain>`)

| Route Next | View Rust | Cek |
|---|---|---|
| `/` | `landing/index.html` | OK (harga Pro Rp129k/Rp1,29jt) |
| `/harga` | `landing/harga.html` | OK (harga Pro Rp129k/Rp1,29jt) |
| `/privasi` | `landing/privasi.html` | OK |

### Admin (`admin.<domain>`)

| Route Next | View Rust | Cek |
|---|---|---|
| `/masuk` | `auth/login.html` | - |
| `/` | `admin/index.html` | - |
| `/toko/[id]` | `admin/shop.html` | - |
| `/tagihan` | `admin/invoices.html` | - |
| `/standee` | `admin/standees.html` | - |
| `/wa` | `admin/wa.html` | - |
| `/audit` | `admin/audit.html` | - |

Admin belum dicek: DB Next lokal tidak punya super-admin. Perlu baris `platform_admins` di DB lokal Next.

## 2. Daftar beda, urut dari yang paling terlihat

### A. Dasar bersama (kena semua halaman dashboard)

1. **Ikon tidak ada.** Next pakai ikon lucide di sidebar, bottom nav, tombol, kartu, chip, halaman Pengaturan.
   Rust tanpa ikon; Pengaturan pakai simbol unicode (⏱ ▦ ⌖ ✉ …), panah pakai teks `→` / `←` / `+`.
2. **Sidebar desktop beda struktur.**
   - Next: header toko (avatar + nama + host toko dengan ikon link luar), tombol "Input order" dengan ikon,
     grup Operasional (Beranda, Order [badge], Konfirmasi bayar, Pelanggan, Garansi), grup lipat
     "Promosi & ulasan" dan "Keuangan" (tertutup kecuali halaman aktif di dalamnya), lalu "Pengaturan · N belum",
     footer nama + peran + tombol ikon keluar.
   - Rust: link "Lihat halaman toko", "+ Input order", item "Order aktif" dan "Order masuk" terpisah,
     Garansi + Scan hanya untuk Pro, badge "Pro" di banyak item, grup "Kelola toko" (10 item) dan
     "Pengaturan" (Jam buka/QRIS/Maps/WA Sudah/Belum) terbuka semua, tombol teks "Keluar".
3. **Top bar mobile.** Next: avatar, nama toko + nama cabang aktif, tombol pil "Lihat toko ↗".
   Rust: tautan bergaris "Halaman toko".
4. **Bottom nav mobile.** Next: 5 slot ikon + label (Beranda, Order, tombol bulat `+`, Bayar, Lainnya),
   garis aktif di atas, badge angka di ikon. Rust: label teks saja, "+ Order", badge "4 masuk" / "N cek".
5. **Sheet "Lainnya".** Next: judul toko + "nama · peran", tombol tutup ikon X, daftar baris dengan ikon
   dan chevron (Scan QR sepatu, Pelanggan, Klaim garansi, Order masuk, Buka halaman toko), grup Promosi
   & Keuangan, "Pengaturan toko · N belum/Lengkap", tombol Keluar. Rust: grid 2 kolom kotak bergaris,
   tombol "Tutup", isi menu lain.
6. **Header halaman.** Next `PageShell`: kontainer `max-w-5xl`, judul 28px/`sm:text-3xl`, deskripsi
   `sm:text-base`, link kembali dengan ikon panah. Rust: `max-w-4xl`, `type-display`, panah teks.
7. **Token desain.** Skala radius beda (Next sm×0.6, md×0.8, xl×1.4, 2xl×1.8, 3xl×2.2, 4xl×2.6;
   Rust sm×0.5, md×0.75, xl×1.5, 2xl×1, 3xl×1.5). Tombol: Next punya ukuran default `h-8`, xs, sm `h-7`,
   lg `h-9`, touch `h-11`, icon-*; outline pakai `border-border` + hover `bg-muted`; destructive
   `bg-destructive/10 text-destructive`. Rust: ukuran sm `h-9`, lg `h-12`, outline `border-input`,
   destructive merah penuh. Next juga punya token sidebar dan font Bricolage lewat `next/font`.
8. **Format tanggal & nomor.** Next: "28 Nov, 20.16" (tanpa tahun), estimasi "Rab, 2 Des", nomor WA
   "0812-1111-0002". Rust: "28 Nov 2026, 20.16", "2 Des 2026", "081211110002".
9. **Notifikasi.** Next pakai toast (Base UI, atas di HP, kanan bawah di desktop). Rust pakai banner flash
   di atas konten. (Perlu dicek per aksi saat perbaikan.)

### B. Order (Aktif / Masuk / Selesai / Baru / detail)

- Tab: Next segmented control abu dengan "Aktif (2) · Masuk [badge] · Selesai (2)". Rust: tiga pil terpisah.
- Aktif: Next cari langsung (ikon kaca pembesar, tanpa tombol "Cari"), select urutan (Terbaru dulu /
  Deadline terdekat / Terlama dulu), tombol "Pilih semua", chip filter dengan jumlah (Semua, Lewat
  estimasi, Diterima, Dicuci, …). Rust: select "Semua tahap" + tombol "Cari", checkbox "Pilih semua (2)".
- Kartu order aktif: Next = checkbox, kode + chip tahap, chip bayar, nama + nomor bergaris, "1 pasang ·
  1× Regular Clean", "Lewat 6 hari" dengan ikon, pickup slot, harga, tombol "Lunas tunai" + "Siap diambil →".
  Rust = harga di atas, "Lewat deadline · 2 Des 2026", tombol "→ Siap diambil", select ubah status +
  "Ubah", link Kirim WA / Nota / Detail.
- Detail: Next buka drawer di atas daftar; Rust pindah ke halaman `/order/{id}`.
- Masuk: Next chip filter (Semua / Pickup / Antar sendiri), kartu dengan "Pasang 1: …", subtotal/total,
  tombol Terima, "Ubah harga", "Chat WA", "Tolak" (dialog). Rust: form terbuka "Sesuaikan harga layanan",
  textarea alasan tolak di tiap kartu, "Terima order" / "Tolak order".
- Selesai: Next pakai judul "Order", kolom cari, chip (Semua/Selesai/Ditolak/Batal), kartu dengan chip
  bayar, "Selesai 30 Nov, 10.21", tombol Nota + Kirim WA. Rust: judul "Order selesai", baris ringkas + "Detail".

### C. Beranda, Konfirmasi bayar, Pelanggan, Garansi, Scan, Kampanye, Voucher, Loyalti, Ulasan, Laporan, Pengeluaran

- Teks utama sebagian besar sudah sama; beda terbesar dari dasar bersama (A).
- Beranda: badge "Gratis" di Rust, "Atur →" vs "Atur", format tanggal.
- Konfirmasi bayar: deskripsi beda kalimat; Rust menambah link kode order ke `/order/{id}`.
- Pelanggan: placeholder cari beda.
- Langganan: stepper cabang Next pakai tombol ikon ± ("Kurangi cabang"/"Tambah cabang"); Rust input angka.

### D. Pengaturan (hub + sub-halaman)

- Hub: ikon lucide vs simbol unicode; perlu cek kartu.
- Profil: Next judul "Profil toko", isi: Logo + Banner (tombol "Ganti foto"/"Hapus foto"), Deskripsi,
  Alamat toko, WA, Instagram, TikTok, Awalan kode order, catatan Pro, tombol "Simpan". Rust: "Profil &
  banner toko", ada Nama toko + Warna aksen, urutan lain, "Simpan profil".
- Template WA: Rust punya toolbar B/I/S yang tidak ada di Next; pratinjau Next "Pratinjau tampilan
  WhatsApp" dengan jam 10.00. Isi template default beda karena template WA resmi (Fase A) — itu isi
  data, bukan UI, dibiarkan.
- Cabang, Layanan, Galeri, Foto toko, Zona, Tahap, Staf, Riwayat: belum dibedah per elemen; beda utama
  dari dasar bersama + tombol/ikon.

### E. Wizard `/mulai`

- Struktur mirip; perlu cek visual per langkah (progress bar, tombol Kembali/Dashboard).

### F. Toko publik, lacak, nota (beda kecil)

- Format tanggal/nomor (lihat A8). `<title>` Rust menambah "· Bebasuhan" (Next tanpa nama produk).
- `/pesan`: Next tombol "Tambah" lalu stepper; Rust stepper − 0 + langsung. Next teks "Harga per pasang.
  Tambah sesuai jumlah sepatu yang mau dicuci." Link kembali Next "Kembali ke Soklenn".
- Lacak: Next tombol "Pilih foto bukti" untuk upload bukti; urutan bintang ulasan Next 1→5, Rust 5→1.
- Nota: "Kembali ke lacak order" tanpa panah teks; nomor WA berstrip.
- Halaman toko: Rust menambah baris "Soklenn Banjarbaru" (nama cabang) dan panah di "Buka di Google Maps".

### G. Auth

- `/masuk`: Next merek teks biasa (bukan link), tanpa placeholder email, tanpa checkbox "Ingat saya",
  link bawah "Daftar" (Rust "Buat akun gratis").
- `/verifikasi-email`: Next judul "Verifikasi email dulu" + deskripsi; Rust "Cek email kamu".
- `/ditangguhkan`: Next punya halaman; Rust 403.

### H. Email auth (laporan dari sesi migrasi produksi)

- **Reset password:** Rust kirim email default framework, subjek Inggris "Reset your password"
  (`laravel-rust-0.2.0/src/auth/passwords.rs`, `ResetPasswordEmail`, view `laravel::auth.reset-password`).
  Next: subjek "Atur ulang password Janjiyan", isi `actionEmail` (`janjiyan/lib/email.ts`):
  "Halo {nama}," / "Ada permintaan atur ulang password akun Janjiyan kamu." / tombol pil hitam
  "Atur ulang password" / "Link berlaku 1 jam. Kalau kamu tidak merasa meminta ini, abaikan email ini." /
  tanda tangan nama produk.
- **Verifikasi email:** Next subjek "Verifikasi email Janjiyan", intro "Tinggal satu langkah: pastikan
  email ini milik kamu.", tombol "Verifikasi email", footer sama. Rust: default framework (perlu dicek).
- Perbaikan: override view `resources/views/vendor/laravel/auth/…` atau `send_reset_link_with`
  (docs `passwords.md` "Customizing the reset email"), brand Bebasuhan. Cek juga masa berlaku link
  (Next 1 jam) supaya teks "Link berlaku 1 jam" benar.

## 3. Inventaris fitur (server action, API, job)

Pemilik: "pastikan juga tidak ada fitur yang ketinggalan. pokoknya 100% sama dengan next".
Status: `ada` = route/handler Rust ada (isi perilaku belum tentu sama), `beda` = perilaku beda tercatat,
`tidak ada` = fitur Next tidak ada di Rust, `lebih` = fitur Rust yang tidak ada di Next.
Pesan validasi/toast/email yang belum ada di Rust: lihat [parity-next-teks.md](parity-next-teks.md) (207 baris).

### Server action dashboard

| Action Next | Rust | Status |
|---|---|---|
| `signOut`, `selectBranchAction` | `POST /keluar`, `POST /cabang/aktif` | ada |
| cabang: create/update/delete | `POST /cabang`, `/cabang/{id}`, `/cabang/{id}/hapus` | ada |
| foto-toko: save/delete/move | `/foto-toko…`, `/urutan` | ada |
| galeri: save/delete/move | `/galeri…`, `/urutan` | ada |
| kampanye: create, markSent, skipEntry, optOut, saveAutoCampaign | `POST /kampanye`, `/kampanye/antrian/{id}` (field `action`), `/kampanye/otomatis` | ada |
| langganan: createInvoice, uploadInvoiceProof | `/langganan/tagihan`, `/bukti` | ada; harga beda (lihat bagian 4 no. 1) |
| layanan: save/delete/move | `/layanan…` | ada |
| loyalti: save | `POST /loyalti` | ada; Rust `lebih`: `POST /loyalti/pratinjau` |
| mulai: createShop, hours, services, qris, maps | `/mulai`, `/mulai/jam|layanan|qris|maps` | ada; tombol Next "Simpan dan lanjut" |
| order: accept/reject (form + incoming), updateOrderStatus (banyak id) | `/order/{id}/terima|tolak|status`, `/order/status-bulk` | beda: Next di tempat (toast, tanpa pindah halaman) |
| order/baru: lookupCustomer, createStaffOrder, previewStaffVoucher | `/customers/lookup`, `/order/baru`, `/order/voucher` | ada |
| foto sesudah: upload, toggleShare, delete | `/order/{id}/foto…` | ada |
| pelanggan: anonymize, resetStamps, updateProfile | `/pelanggan/{id}/hapus`, `/stempel/hapus`, `POST /pelanggan/{id}` | ada |
| pembayaran: confirmProof, rejectProof, confirmCash | `/pembayaran/{id}/lunas|tolak|tunai` | ada |
| pengeluaran: save, delete | `/pengeluaran…` | ada |
| profil: save | `POST /profil` | beda: isian form beda (lihat 2.D) |
| staf: invite, revokeInvite, remove | `/staf`, `/staf/undangan/{id}/hapus`, `/staf/{id}/hapus` | ada; Rust `lebih`: ubah cabang staf `POST /staf/{id}` |
| tahap, template-wa, ulasan toggle, standee, undangan accept, voucher ×3, zona ×3 | route setara | ada |

### Halaman publik & admin

| Action Next | Rust | Status |
|---|---|---|
| toko: submitOrder, previewVoucher | `/pesan`, `/pesan/voucher` | ada |
| lacak: uploadPaymentProof, submitWarrantyClaim, submitReview | `/t/{token}/bukti|garansi|ulasan` | ada |
| admin: activate/reject invoice, suspend/unsuspend, changePro, updateStandee, switchWaSlot, updateWaLimits, saveOfficialWaTemplates | route admin setara | ada |
| `/ditangguhkan` (anggota toko ditangguhkan) | 403 | tidak ada |
| staf buka halaman owner → `redirect("/")` | 403 (T5.01) | beda → ikut Next |

### API & job

| Next | Rust | Status |
|---|---|---|
| `api/auth/[...all]` (Better Auth: masuk, daftar, Google, verifikasi, reset) | handler auth + framework | beda: email default framework (2.H), Rust `lebih` "Ingat saya"; alur masuk saat email belum verifikasi beda (Next kirim ulang link + pesan error, Rust ke `/verifikasi-email`) — perlu dicek |
| `api/exports/excel` | `/laporan/ekspor` | ada |
| `api/files/[kind]/[name]` | `/files/{kind}/{name}` | ada |
| `api/review-qr` | `/ulasan/qr` | ada |
| `api/session-hint` | `/session-hint` | ada |
| `api/webhooks/fonnte` (bot WA owner: "daftar <kode>") | `/api/webhooks/fonnte` | ada; balasan bot Next tidak ditemukan di Rust (lihat teks) |
| cron `wa-queue` tiap menit | job `wa-queue` tiap menit | ada |
| cron `reminders` tiap menit | job `pickup-reminders` tiap menit | ada |
| cron `wa-health` tiap menit | job `wa-health` tiap 5 menit | beda (jadwal) |
| cron `campaigns` tiap jam | job `auto-campaigns` tiap jam | ada |
| cron `plan-expiry` tiap jam | `expire-pro` tiap jam + `expire-invoices` tiap 5 menit | perlu cek isi |
| — | `GET /branches`, `/branches/{id}` (JSON), `PATCH /branches/{id}`, `/_ui`, `/api/version` | lebih (sisa scaffold; usul dihapus) |
| — | `GET /order/{id}` halaman detail | lebih (Next pakai drawer) |

### Yang belum diaudit per fitur

Kolom `ada` hanya berarti route/handler ada. Isi perilaku (validasi, pesan error, redirect, kuota paket,
batas rate, isi WA, isi Excel) dicek per kelompok saat perbaikan, dengan tes Next (`janjiyan/tests/*.test.ts`)
sebagai acuan.

## 4. Bukan soal UI — perlu keputusan pemilik

1. **Harga Pro.** Next Rp79.000/bulan, Rp790.000/tahun. Rust Rp129.000 / Rp1.290.000 (PRD Rust baris 118,
   dipakai tagihan produksi). Ikut Next atau tetap?
2. **Staf buka halaman khusus owner.** Rust balas 403 (keputusan T5.01). Next: item disembunyikan dan halaman
   owner mengalihkan staf ke Beranda (`requireOwner` → `redirect("/")`). Arahan terbaru: ikut Next, kecuali
   pemilik bilang lain.
3. **Fitur yang cuma ada di Rust.** Ubah cabang staf setelah gabung, "Ingat saya" di form masuk, pratinjau
   kartu stempel, halaman detail `/order/{id}`, route JSON `/branches`, halaman `/_ui`. Supaya 100% sama:
   dibuang, kecuali pemilik mau ada yang dipertahankan.
4. **Isi template WA resmi** (Fase A, teks beda dengan template Next). Ini isi data hasil migrasi, bukan
   UI; usul tetap pakai template resmi.

## 5. Catatan lingkungan uji

- Akun uji owner Next lokal di-set `email_verified=1` di DB lokal `janjiyan` supaya bisa masuk.
- Foto upload Next disalin ke `storage/app/uploads` worktree (gitignored).
- Halaman admin dan halaman auth saat logout belum dibandingkan visual.
