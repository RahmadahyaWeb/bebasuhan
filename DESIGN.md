---
version: alpha
name: Janjiyan
description: SaaS toko cuci sepatu. Terang, hitam-putih, dengan satu warna aksen per toko di halaman publik.
colors:
  background: "#ffffff"
  foreground: "#141414"
  card: "#ffffff"
  card-foreground: "#141414"
  popover: "#ffffff"
  popover-foreground: "#141414"
  primary: "#141414"
  primary-foreground: "#ffffff"
  secondary: "#f3f3f3"
  secondary-foreground: "#141414"
  muted: "#f3f3f3"
  muted-foreground: "#636363"
  accent: "#f3f3f3"
  accent-foreground: "#141414"
  destructive: "#c81e1e"
  border: "#e0e0e0"
  input: "#8f8f8f"
  ring: "#141414"
  brand: "#141414"
  brand-foreground: "#ffffff"
typography:
  heading:
    fontFamily: Bricolage Grotesque
  sans:
    fontFamily: Plus Jakarta Sans
  display:
    fontFamily: Bricolage Grotesque
    fontSize: 28px
    fontWeight: 600
    lineHeight: 36px
    letterSpacing: -0.02em
  headline:
    fontFamily: Bricolage Grotesque
    fontSize: 20px
    fontWeight: 600
    lineHeight: 26px
    letterSpacing: -0.01em
  title:
    fontFamily: Plus Jakarta Sans
    fontSize: 16px
    fontWeight: 600
    lineHeight: 22px
  body:
    fontFamily: Plus Jakarta Sans
    fontSize: 16px
    fontWeight: 400
    lineHeight: 24px
  body-sm:
    fontFamily: Plus Jakarta Sans
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
  label:
    fontFamily: Plus Jakarta Sans
    fontSize: 13px
    fontWeight: 500
    lineHeight: 16px
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  2xl: 32px
  3xl: 40px
rounded:
  sm: 8px
  md: 12px
  base: 16px
  xl: 24px
  full: 9999px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-foreground}"
    rounded: "{rounded.full}"
    height: 44px
  button-brand:
    backgroundColor: "{colors.brand}"
    textColor: "{colors.brand-foreground}"
    rounded: "{rounded.full}"
    height: 48px
  button-outline:
    backgroundColor: "{colors.background}"
    textColor: "{colors.foreground}"
    rounded: "{rounded.full}"
    height: 44px
  button-touch:
    height: 44px
    rounded: "{rounded.full}"
  card:
    backgroundColor: "{colors.card}"
    textColor: "{colors.card-foreground}"
    rounded: "{rounded.base}"
    padding: "{spacing.lg}"
  card-selected:
    backgroundColor: "{colors.muted}"
    textColor: "{colors.foreground}"
    rounded: "{rounded.base}"
    padding: "{spacing.lg}"
  input:
    backgroundColor: "{colors.background}"
    textColor: "{colors.foreground}"
    rounded: "{rounded.md}"
    height: 44px
    padding: "{spacing.md}"
  badge-status:
    backgroundColor: "{colors.foreground}"
    textColor: "{colors.background}"
    rounded: "{rounded.full}"
    height: 24px
  badge-muted:
    backgroundColor: "{colors.muted}"
    textColor: "{colors.muted-foreground}"
    rounded: "{rounded.full}"
    height: 24px
  badge-destructive:
    backgroundColor: "{colors.background}"
    textColor: "{colors.destructive}"
    rounded: "{rounded.full}"
    height: 24px
---

# DESIGN — Janjiyan

## Overview

Janjiyan dipakai pemilik dan staf toko cuci sepatu untuk mengelola order, dan dipakai pelanggan untuk melihat toko, memesan, dan melacak sepatu dari HP. Arahnya terang, hitam-putih, dan bersih, dengan rasa aplikasi toko sneaker: latar putih, teks hitam, tombol pil, kartu datar bergaris tipis. Hanya ada mode terang.

Nada bahasa memakai "kamu", santai tapi sopan, dengan huruf kalimat biasa. Label tidak memakai huruf kapital semua.

Sebelum menulis atau mengubah layar, komponen, atau interaksi:

1. Muat skill `emil-design-eng` dan `mobile-native`.
2. Baca guide Base UI di https://base-ui.com/llms.txt (lihat AGENTS.md).
3. Ikuti dokumen ini.

Tanpa mockup kecuali pemilik produk meminta: langsung bangun layar asli dengan data Soklenn, lalu pemilik mencobanya di browser atau HP.

## Colors

Kode hanya memakai nama token (`bg-primary`, `text-muted-foreground`, `bg-brand`), tidak pernah hex mentah.

- **Foreground / primary:** teks utama dan tombol utama di dashboard, admin, dan landing.
- **Muted / secondary / accent:** area latar lembut, foto placeholder, kartu terpilih, dan hover.
- **Muted-foreground:** teks pendukung (estimasi hari, keterangan, jam, caption).
- **Border:** garis pemisah `1px` untuk kartu, baris, dan bar lengket.
- **Input:** batas kolom isian. Sengaja lebih gelap dari `border` supaya kontras batas kontrol lulus 3:1.
- **Destructive:** pesan galat, status batal/ditolak, dan aksi hapus.
- **Brand:** aksen toko. Halaman publik toko (halaman toko, form order, link lacak) menimpa `--brand` secara inline dengan warna toko dan memakainya untuk tombol utama, garis kartu terpilih, indikator aktif, dan header fallback. Dashboard, admin, dan landing tetap memakai brand bawaan yang hitam.

```tsx
<div style={{ "--brand": shop.accentColor } as React.CSSProperties}>
  <Button variant="brand">Pesan</Button>
</div>
```

Warna aksen toko yang disimpan wajib lulus kontras 4,5:1 dengan putih; wizard menolak warna yang tidak lulus. Di halaman publik, `theme-color` mengikuti warna permukaan paling atas layar (putih saat halaman mulai dari hero foto + lembar putih, atau warna `--brand` saat memakai header solid).

## Typography

Dua keluarga huruf: **Bricolage Grotesque (`font-heading`)** untuk judul dan angka besar, **Plus Jakarta Sans (`font-sans`)** untuk semua teks isi dan kontrol.

Skala bertingkat untuk HP (`375px`):

- **Display (`display`, `28px/36px`, 600, `font-heading`):** nama toko di halaman publik, judul layar selesai, dan kode order besar. Di desktop (`sm:` ke atas) boleh naik ke `32px/40px`.
- **Headline (`headline`, `20px/26px`, 600, `font-heading`):** judul bagian (`Layanan`, `Hasil kerja`, `Jam buka`, `Lokasi`), judul langkah form order, dan total nominal di bar bawah.
- **Title (`title`, `16px/22px`, 600, `font-sans`):** nama layanan pada kartu, label opsi pengiriman/zona, dan harga utama layanan.
- **Body (`body`, `16px/24px`, 400, `font-sans`):** deskripsi toko, alamat, baris jam buka, isi nota, dan semua kolom isian (`input`, `textarea`, `select` wajib minimal `16px` agar iOS tidak memperbesar layar).
- **Body Small (`body-sm`, `14px/20px`, 400–500, `font-sans`):** estimasi pengerjaan, keterangan sekunder, caption galeri, dan rincian ringkas di bar bawah.
- **Label (`label`, `13px/16px`, 500, `font-sans`):** badge status, label `Sebelum` / `Sesudah`, penanda langkah (`Langkah 1 dari 3`), dan tab bagian.

Aturan tambahan:
- Harga, jam, tanggal, jumlah pasang, dan kode order memakai `tabular-nums`.
- Panjang baris teks maksimal sekitar 70 karakter (`max-w-prose`).

## Layout

| Layar | Dirancang untuk dulu | Ukuran keberhasilan |
|---|---|---|
| Halaman toko, link lacak, form order | HP lebar 375px | LCP di bawah 2,5 detik di 4G, Lighthouse Accessibility minimal 90 |
| Layar staf (input order, ubah status, scan) | HP | Input 1 pasang selesai dalam 60 detik |
| Dashboard owner, laporan, admin | Desktop, tetap bisa dipakai di HP | Angka penting terlihat tanpa gulir |

Skala jarak dasar `8px` (`xs: 4px`, `sm: 8px`, `md: 12px`, `lg: 16px`, `xl: 24px`, `2xl: 32px`, `3xl: 40px`):
- Padding samping layar HP `16px` (`px-4`), desktop di kolom tengah `max-w-2xl` (atau `max-w-5xl` untuk tata letak 2 kolom desktop di halaman toko).
- Jarak judul bagian ke konten di bawahnya `12px–16px`.
- Jarak antar kartu layanan atau kartu pilihan `12px` (`gap-3`).
- Jarak antar bagian besar `32px–40px` (`mt-8` hingga `mt-10`).

Aturan fondasi layar:
- Halaman dashboard memakai `PageShell` (tautan kembali, judul, aksi utama di kanan judul, isi).
- Rata kiri. Rata tengah hanya untuk state kosong dan layar sukses.
- Tinggi layar penuh: app shell memakai `h-dvh`, hero/halaman publik memakai `min-h-svh`. Jangan `100vh`.
- Header lengket, bar bawah lengket, toast, dan sheet diberi jarak aman `env(safe-area-inset-*)`. Isi halaman diberi ruang bawah (`pb-[calc(env(safe-area-inset-bottom)+6.5rem)]`) agar tidak tertutup bar bawah.
- Area gulir di dalam sheet atau daftar memakai `overscroll-contain`.
- Foto pertama di atas layar dimuat `loading="eager"` dengan `fetchPriority="high"`; foto lain `lazy`. Peta Google baru dimuat setelah diketuk.

### Layout per layar

#### 1. Halaman toko (`{slug}.janjiyan.web.id`)
Mengikuti ritme vertikal ringkas untuk HP `375px` (dan 2 kolom di desktop `lg:` dengan kartu ringkasan/aksi lengket di kanan):
1. **Hero media (atas):** jika toko punya galeri before-after, pasangan pertama tampil penuh (rasio `7:5` atau sepasang `1:1` berdampingan full-bleed dengan label `Sebelum` / `Sesudah` dan badge jumlah foto bila lebih dari 1). Jika belum ada galeri, tampilkan header ringkas solid warna `--brand` dengan jarak aman atas.
2. **Lembar identitas toko:** menumpuk naik (`-mt-6 rounded-t-3xl bg-background pt-5`) di bawah hero foto (atau langsung menyambung header fallback), berisi logo bulat (`48px`), nama toko (`display`), baris status (`Buka sekarang · tutup 18.00` dengan titik indikator), alamat singkat dalam chip/baris satu tautan ke bagian lokasi, dan deskripsi singkat.
3. **Tab bagian lengket (muncul & menempel di atas saat digulir):** baris horizontal yang bisa digulir (`Layanan`, `Hasil kerja` jika ada, `Jam buka`, `Lokasi`) dengan garis bawah aktif warna `--brand`. Di atasnya saat melewati judul, nama toko tampil ringkas.
4. **Layanan (`#layanan`):** tumpukan kartu datar ber-border `1px` (`rounded-2xl`, jarak `12px`). Setiap kartu berisi foto layanan opsional (`56px`, `rounded-xl`), nama (`title`), estimasi hari (`body-sm`), harga (`title tabular-nums`), dan tombol pil `Pesan` di kanan yang mengarah ke `/pesan?layanan=<id>`.
5. **Hasil kerja (`#hasil`):** pasangan foto before-after lainnya (atau seluruh daftar galeri lengkap dengan caption). Jika pasangan pertama sudah menjadi hero di atas, tetap tampilkan galeri lainnya rapi di sini (atau tampilkan caption + semua pasangan bila lebih dari satu).
6. **Jam buka (`#jam`):** 7 baris Senin–Minggu berjarak nyaman, hari ini ditebalkan dengan titik status aktif.
7. **Lokasi (`#lokasi`):** alamat yang bisa diseleksi (`select-text`), kartu peta klik-untuk-muat (`rounded-2xl`), dan tautan `Buka di Google Maps`.
8. **Sosmed:** chip pil `Instagram` / `TikTok` jika diisi.
9. **Bar bawah lengket (`min-h-20`):** tombol sekunder `Chat WA` dan tombol utama `brand` `Pesan sekarang` (atau info jumlah layanan + `Pesan sekarang` jika nomor WA belum diisi). Di desktop `lg:`, CTA berpindah ke kartu samping lengket di kanan sehingga tidak perlu bar bawah penuh.

#### 2. Form order (`/pesan`)
Alur bertahap 3 langkah di satu rute `/pesan` tanpa pindah halaman, dioptimalkan untuk 1 tangan di `375px`:
1. **Header lengket atas:** tombol kembali (kembali ke langkah sebelumnya, atau ke `/` dari langkah 1), nama toko kecil + penanda `Langkah X dari 3`, dan garis progres tipis berwarna `--brand`.
2. **Langkah 1 — Pilih layanan:** judul `headline`, keterangan singkat `Harga per pasang`, daftar kartu layanan ber-border `1px`. Layanan terpilih berubah menjadi garis `2px` warna `--brand` + latar `muted` halus dengan stepper pil `− 1 +` (`44px` target sentuh). Jika dibuka dari tombol `Pesan` di halaman toko (`/pesan?layanan=<id>`), layanan itu otomatis terisi `1`.
3. **Langkah 2 — Antar sendiri atau pickup:** dua kartu pilihan radio besar (`Antar sendiri ke toko` vs `Dijemput (pickup)`). Saat `pickup` dipilih, tampil alamat penjemputan, daftar kartu pilihan zona (nama + ongkir), input tanggal (`min` besok, `max` 14 hari), dan grid 3 pilihan rentang jam.
4. **Langkah 3 — Data kamu & ringkasan:** kartu ringkasan order (daftar layanan + jumlah, cara kirim + jadwal/ongkir, total sementara), lalu isian Nama, Nomor WA (`type="tel"`), dan Catatan opsional. Galat validasi server langsung mengarahkan ke langkah yang bermasalah dan menggulir ke pesan galat pertama.
5. **Bar bawah lengket (`min-h-20`):** kiri menampilkan `Total sementara` (`body-sm` + jumlah pasang + info ongkir) dan nominal (`headline tabular-nums`); kanan tombol pil `brand` (`Lanjut` di langkah 1–2, `Kirim order` di langkah 3). Setelah terkirim, arahkan pelanggan ke link lacak `/t/<token>`.

#### 3. Link lacak (`/t/<token>`)
Halaman tanpa login untuk pelanggan memantau progres sepatu di HP `375px`:
1. **Header ringkas toko:** tautan ke halaman toko (logo kecil + nama toko) di latar putih bersih bergaris bawah tipis (atau aksen `--brand` tipis).
2. **Kartu status utama:** kode order (`display tabular-nums select-text`), `StatusBadge` status sekarang, estimasi selesai (`est_ready_date`), dan status bayar.
3. **Timeline status:** daftar vertikal kronologis dengan titik aktif berwarna `--brand`, label tahap (mengikuti nama tahap toko), jam & tanggal lokal toko (`tabular-nums`), dan catatan jika ada.
4. **Daftar sepatu & foto:** kartu per pasang (`Pasang 1`, layanan yang dipilih, catatan kondisi, foto before dan after jika tersedia).
5. **Nota & data pelanggan terbatas:** rincian layanan, ongkir, total (`tabular-nums`), nama depan pelanggan saja, dan alamat pickup yang disamarkan sebagian.
6. **Bar bawah lengket:** tombol pil utama `Chat toko` (membuka `wa.me` ke nomor WA toko).

#### 4. Dashboard (`app.janjiyan.web.id`)
Dirancang untuk dipakai harian oleh owner & staf di HP maupun desktop, tetap terang hitam-putih tanpa warna aksen toko (`--brand` tetap `#141414`):
1. **Desktop (`lg:` ke atas) — Sidebar kiri tetap (`w-64`, `h-dvh sticky top-0`):**
   - Identitas toko (logo bulat atau inisial + nama toko + tautan buka halaman publik toko).
   - Tombol pil utama `+ Input order` di atas daftar navigasi.
   - Destinasi dikelompokkan dengan label tenang: **Operasional** (`Beranda`, `Order aktif`, `Order masuk`, `Konfirmasi bayar`), **Kelola toko** khusus owner (`Profil toko`, `Layanan & harga`, `Galeri hasil`, `Zona pickup`, `Tahap status`), dan **Pengaturan** khusus owner (`Jam buka`, `QRIS`, `Google Maps`, `Kabar WA`).
   - Penanda halaman aktif jelas dengan bentuk pil gelap + berat huruf (`bg-foreground text-background font-semibold`), bukan sekadar tint tipis. Badge angka hanya muncul untuk antrean nyata (`> 0`).
   - Footer akun di bawah sidebar (nama pengguna, peran, tombol `Keluar`).
2. **HP & Tablet (`< lg`) — Header ringkas + Bottom nav 5 slot + Sheet `Lainnya`:**
   - Header atas lengket ringkas (`h-14` + `safe-area-inset-top`) berisi identitas toko dan tautan halaman toko.
   - Bottom nav tetap di bawah (`pb-[env(safe-area-inset-bottom)]`, bayangan tipis Level 1) dengan 5 slot target sentuh `≥ 44px`: `Beranda`, `Order` (dengan badge order masuk bila ada), tombol pil tengah `+ Order` (`/order/baru`), `Bayar` (dengan badge verifikasi bila ada), dan `Lainnya`.
   - Ketuk `Lainnya` membuka **bottom sheet** Base UI `Dialog` naik dari bawah (`rounded-t-3xl`, kurva `ease-(--ease-drawer)`, `overscroll-contain`, `Escape` menutup dan mengembalikan fokus) berisi pintasan `Order masuk`, grup **Kelola toko**, **Pengaturan**, status `Sudah`/`Belum`, dan `Keluar`.
   - Layar auth (`/masuk`, `/daftar`, `/lupa-password`, `/reset-password`), wizard onboarding (`/mulai/*`), dan nota cetak (`/order/[id]/nota`) tampil bersih tanpa chrome navigasi.
3. **Beranda dashboard (`/`):**
   - Berfokus pada aksi hari ini dengan data nyata MySQL (tanpa kartu statistik identik berulang atau angka palsu):
     - **Ringkasan hari ini (komposisi asimetris):** angka utama `Omzet lunas hari ini` (`display tabular-nums`) didampingi strip metrik operasional nyata (`Order hari ini`, `Order aktif`, `Siap diambil`).
     - **Perlu ditindak sekarang:** antrean nyata `Order masuk` (pratinjau hingga 3 order tertua dengan nominal) dan `Konfirmasi bayar`, atau state kosong yang jujur dengan aksi `Input order`.
     - **Lengkapi pengaturan toko:** hanya muncul bila masih ada langkah setup yang belum selesai, menampilkan sisa langkah saja dan hilang otomatis setelah lengkap.
4. **Halaman pengelolaan & order:**
   - `/order` dan `/order/masuk` berbagi tab berpindah cepat (`Order aktif` / `Order masuk`) di bagian atas.
   - Bar aksi massal lengket di `/order` dan bar submit di `/order/baru` memberi ruang aman di atas bottom nav HP (`bottom-[calc(env(safe-area-inset-bottom)+4.5rem)] lg:bottom-0`).

## Elevation & Depth

Permukaan tetap datar agar konten dan foto sepatu menjadi pusat perhatian. Empat level kedalaman:

- **Level 0 — Datar (kartu standar):** latar `background` + garis `1px` `border`, tanpa bayangan. Dipakai pada kartu layanan, kartu pilihan, kartu ringkasan, dan daftar order.
- **Level 0 aktif — Terpilih:** latar `muted` + garis `2px` warna `--brand` (atau `foreground` di dashboard), tanpa bayangan.
- **Level 1 — Melayang tipis:** garis pemisah `1px border` + bayangan sangat halus (`0 -4px 16px rgb(0 0 0 / 0.05)` untuk bar bawah lengket; `0 2px 8px rgb(0 0 0 / 0.12)` untuk tombol bulat di atas foto hero).
- **Level 2 — Overlay:** dialog, bottom sheet, alert konfirmasi, dan popover memakai bayangan sedang (`0 8px 30px rgb(0 0 0 / 0.12)`) di atas backdrop redup.

## Shapes

Skala radius teratur:
- **`sm` (`8px` / `rounded-lg`):** thumbnail foto kecil, badge kotak kecil.
- **`md` (`12px` / `rounded-xl`):** kolom isian (`input`, `textarea`, `select`), foto di dalam kartu layanan, kotak galat.
- **`base` (`16px` / `rounded-2xl`):** kartu layanan, kartu pilihan pickup/zona, kartu peta, kartu order di dashboard, panel ringkasan.
- **`xl` (`24px` / `rounded-3xl`):** lembar identitas menumpuk di hero halaman toko (`rounded-t-3xl`), bottom sheet, dialog.
- **`full` (`9999px` / `rounded-full`):** semua tombol, tombol stepper, chip sosmed, tab pil, dan `StatusBadge`.

## Components

- **Button (`components/ui/button.tsx`):** berbentuk pil (`rounded-full`). Varian `default` (`primary`) di dashboard, `brand` di halaman publik toko, `outline` untuk aksi sekunder (`Chat WA`, `Pesan` di kartu), `destructive` untuk hapus/tolak. Tinggi `44px` (`size="touch"`) untuk kontrol HP dan `48px` (`h-12`) untuk CTA utama di bar bawah lengket. Semua tombol memberi umpan balik tekan `active:scale-[0.97]`.
- **Card:** datar dengan `rounded-2xl border border-border bg-card p-4`. Saat terpilih berubah ke `border-2 border-brand bg-muted/60` (kompensasi padding `1px` atau gunakan `ring-2 ring-brand border-transparent` agar layout tidak bergeser). Tidak memakai drop shadow.
- **Input (`components/ui/input.tsx`):** tinggi minimal `44px` (`h-11`), radius `12px` (`rounded-xl`), batas `border-input` (kontras ≥ 3:1), teks minimal `16px` (`text-base`), fokus `focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50`, galat `aria-invalid:border-destructive`. Keyboard HP mengikuti isi: `type="tel"` + `inputMode="tel"` untuk WA, `inputMode="numeric"` untuk harga, `enterKeyHint` sesuai aksi.
- **Badge (`StatusBadge`):** pil `rounded-full h-6 px-2.5 text-[13px] font-medium` selalu menampilkan teks label status, bukan warna saja. Nada: aktif = `bg-foreground text-background`, menunggu konfirmasi = `border-foreground bg-background text-foreground`, selesai = `bg-muted text-muted-foreground border-border`, batal/ditolak = `bg-destructive/10 text-destructive border-destructive/40`.
- **Foto (`PhotoInput`):** pratinjau + kompres ukuran di browser untuk kamera staf + validasi ulang dan kompres WebP ≤ 300 KB di server.
- **Hapus atau tolak (`ConfirmDelete`):** aksi tak bisa dibatalkan wajib memakai Base UI `AlertDialog`.
- **Gerak & Interaksi:**
  - Kurva token Tailwind: `ease-out` untuk masuk/keluar, tekan tombol, dan dropdown; `ease-in-out` untuk perpindahan elemen di layar; `ease-(--ease-drawer)` untuk drawer/sheet.
  - Durasi: tekan tombol `100–160ms`, popover `125–200ms`, dropdown `150–250ms`, dialog/sheet `200–500ms`.
  - Popover membesar dari pemicunya (`origin-(--transform-origin)` Base UI); dialog tetap di tengah.
  - Gerak keluar lebih cepat dari gerak masuk.
  - Yang dilihat puluhan kali sehari (daftar order staf, ubah status) hampir tanpa animasi.
  - Hover hanya untuk pointer presisi (varian `hover:` Tailwind 4 sudah aman; hover custom dibungkus `@media (hover: hover) and (pointer: fine)`).
  - Teks konten (alamat, kode order, nomor WA) tetap bisa diseleksi (`select-text`); hanya kontrol yang `select-none`.

## Do's and Don'ts

- Do: hormati `prefers-reduced-motion`. Buang gerak posisi, sisakan opacity.
- Do: anggap fitur sentuh (sheet, kamera, scan QR, keyboard) beres hanya setelah dicoba di HP asli, dan sebut terang-terangan kalau belum.
- Don't: pakai mode gelap.
- Don't: pakai foto stok. Foto selalu dari toko sendiri (placeholder abu-abu hanya untuk seed lokal).
- Don't: pakai `ease-in` atau `transition-all`. Sebut properti yang dianimasikan, dan animasikan hanya `transform` dan `opacity`.
- Don't: munculkan elemen dari `scale(0)`. Mulai dari `scale(0.95)` dengan `opacity: 0`.
- Don't: animasikan aksi keyboard.
- Don't: matikan zoom (`user-scalable=no`, `maximum-scale=1`).
- Don't: gaya "AI slop": teks gradien, label pil kecil di atas setiap judul, statistik diulang-ulang, kartu UI palsu di hero, testimoni generik.
- Don't: kumpulan kartu identik dengan bayangan sama, atau gradien sebagai hiasan.
