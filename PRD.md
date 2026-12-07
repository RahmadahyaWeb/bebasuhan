# PRD — Bebasuhan

**SaaS link toko untuk usaha cuci sepatu: halaman toko, order online, lacak status, dan CRM**

| | |
|---|---|
| Versi | 1.0 (draf, hasil wawancara pemilik produk) |
| Tanggal | 28 November 2026 |
| Status | Draf, menunggu review pemilik produk |
| Pembangun | Pemilik produk (solo, juga pemilik usaha cuci sepatu) dibantu AI |
| Pengganti | PRD Janjiyan lama (booking lapangan olahraga) dihentikan. Versi lama tetap ada di riwayat git. |
| Nama produk | **Bebasuhan** (keputusan pemilik 7 Desember 2026), menggantikan nama Janjiyan. Nama internal (repo, crate, binary, database, service, variabel env `JANJIYAN_*`) tetap. |

> **Catatan untuk developer / AI:** Untuk Next.js, shadcn/ui, Drizzle ORM, Better Auth, MySQL, dan Fonnte, selalu cek dokumentasi terbaru lewat Context7 sebelum menulis kode. Jangan mengunci versi atau API dari ingatan.
>
> **Aturan scope:** Semua fitur di dokumen ini masuk MVP. Jangan memotong atau menunda fitur. Sederhanakan cara membangunnya, bukan daftar fiturnya. Hanya dua hal yang memang dijadwalkan nanti: pindah ke WA Cloud API resmi dan konfirmasi bayar otomatis (lihat 5.1).
>
> Semua asumsi saat penulisan sudah dikonfirmasi pemilik produk (28 November 2026).

---

## 1. Executive Summary

### Problem Statement
Usaha cuci sepatu kecil (1–3 outlet) menjalankan semuanya lewat WhatsApp dan nota kertas. Admin habis waktu membalas "harga deep clean berapa?" dan "sepatu saya sudah jadi belum?". Order tercatat di buku sehingga sepatu tertukar, deadline terlewat, dan omzet tidak jelas. Toko juga tidak punya halaman yang rapi untuk meyakinkan calon pelanggan dari IG/TikTok. Ketiga masalah ini sama beratnya.

### Proposed Solution
Bebasuhan memberi tiap toko satu link (`namatoko.bebasuhan.com`) yang ditaruh di bio IG/TikTok. Isinya katalog harga, galeri before-after, ulasan, dan form order online dengan pickup dan bayar QRIS milik toko sendiri. Setiap order punya link lacak tanpa login. Di paket Pro, kabar status terkirim otomatis lewat WA dan pertanyaan status dijawab bot. Pemilik toko mengelola order, pelanggan, loyalti, kampanye, dan laporan laba dari satu dashboard.

### Success Criteria (6 bulan setelah launch)
1. **≥ 50 toko berbayar (Pro)**, perkiraan MRR ≥ Rp6,45 juta (50 × Rp129rb, belum termasuk cabang tambahan).
2. **≥ 20%** toko gratis yang aktif (≥ 1 order per minggu) upgrade ke Pro dalam 60 hari pertama.
3. **≥ 50%** order di toko aktif dibuka link lacaknya oleh pelanggan minimal sekali.
4. **≥ 40%** pelanggan di toko Pro mengaktifkan notif WA (opt-in), sehingga pertanyaan "sudah jadi belum?" ke admin turun.
5. **0 kebocoran data** antar toko, dan 0 data pelanggan terbuka lewat kode order yang ditebak.

---

## 2. User Experience & Functionality

### 2.1 User Personas

| Persona | Deskripsi | Kebutuhan utama |
|---|---|---|
| **Owner** (pemilik toko) | Punya 1–3 outlet cuci sepatu, sibuk, tidak terlalu teknis, aktif di IG/TikTok | Order rapi, chat WA berkurang, pelanggan balik lagi, tahu laba |
| **Staf** | Penerima sepatu dan tukang cuci, pegang HP | Cepat input order, cepat ubah status, sepatu tidak tertukar |
| **Pelanggan** | Pemilik sepatu, order dari HP, tidak mau buat akun | Lihat harga, order/pickup cepat, tahu progres tanpa bertanya |
| **Super-admin** (Anda) | Pemilik platform Bebasuhan | Aktifkan langganan, pantau toko, jaga nomor WA, kirim standee |

### 2.2 Konsep Inti (Model Data)

```
Akun Owner ──< Toko (1 subdomain) ──< Cabang ──< Order ──< Item Order (per pasang sepatu)
                    │                    │          │          └──< Foto (before / after)
                    │                    │          ├──< Riwayat Status
                    │                    │          ├──< Bukti Bayar
                    │                    │          └── Pelanggan (nama + no. WA)
                    │                    ├──< Staf (role)
                    │                    └──< Pengeluaran
                    ├──< Layanan (katalog + harga + estimasi hari)
                    ├──< Tahap Status (nama bisa diubah)
                    ├──< Zona Pickup (ongkir)
                    ├──< Voucher
                    ├──< Program Loyalti ──< Stempel
                    ├──< Kampanye ──< Antrean Kirim
                    ├──< Ulasan
                    └── Pengaturan (QRIS statis, Google Place ID, jam buka, garansi, biaya simpan)
```

- **Toko** = satu subdomain dan satu katalog. **Cabang** = lokasi fisik. Order, staf, pengeluaran, dan batas paket dihitung per cabang.
- **Item order** = satu pasang sepatu dengan satu atau lebih layanan. Foto, label QR, dan garansi menempel ke item.
- **Kode order** untuk manusia, misal `KS-7Q4M2X`: prefix toko + 6 karakter acak (tanpa huruf mirip seperti O/0, I/1), **unik secara global**.
- **Token lacak** terpisah dari kode order: string acak ≥ 22 karakter. Link lacak: `namatoko.bebasuhan.com/t/<token>`. Kode order saja tidak pernah cukup untuk membuka data order.

### 2.3 Status Order & Pembayaran

**Status order** (tahap tengah bisa diganti nama atau dimatikan oleh toko):
```
menunggu_konfirmasi ──(toko terima)──> diterima ──> dicuci ──> dikeringkan ──> qc ──> siap_diambil ──> selesai
   (order online)                                                                └──> diantar ─────┘
        └─(toko tolak)─> ditolak            semua status aktif ──(batal)──> batal
```
- Order yang diinput staf di toko mulai dari `diterima`.
- `siap_diambil` memicu penghitung hari untuk pengingat ambil dan biaya simpan.
- `selesai` memicu ajakan ulasan, stempel loyalti, dan masa garansi.

**Status bayar** (terpisah dari status order):
```
belum_bayar ──(pelanggan upload bukti)──> menunggu_verifikasi ──(toko klik Lunas)──> lunas
     └──────────────(toko klik Lunas tanpa bukti, misal tunai)───────────────────────┘
```

### 2.4 Pembagian Paket

| Fitur | Gratis | Pro |
|---|---|---|
| Halaman toko: katalog + harga, galeri before-after, info + jam buka + peta, ulasan internal | ✅ | ✅ |
| QR ulasan Google Maps + bingkai siap cetak (PDF/PNG) | ✅ | ✅ |
| Order online: pilih layanan + jumlah, antar sendiri atau pickup (ongkir per zona) | ✅ | ✅ |
| Bayar QRIS dinamis toko + upload bukti + tombol Lunas | ✅ | ✅ |
| Link lacak: timeline, foto, nota + tagihan, ulasan setelah selesai | ✅ | ✅ |
| Kirim kabar ke pelanggan | Tombol `wa.me` dari HP toko | Otomatis dari nomor Bebasuhan + bot |
| Kabar "order baru" ke HP pemilik (nomor Bebasuhan) | ✅ | ✅ |
| Batas order | 30 per cabang per bulan | Tanpa batas |
| Badge "Dibuat dengan Bebasuhan" di halaman toko dan link lacak | Tampil | Hilang |
| Foto before-after per order + tombol share ke IG Story/WA | 3 foto per order | Tanpa batas |
| Kartu stempel loyalti | – | ✅ |
| Garansi + "Cuci lagi" sekali klik | – | ✅ |
| Pengingat ambil + biaya simpan | – | ✅ |
| Daftar pelanggan + riwayat order | ✅ | ✅ |
| CRM: segmen otomatis, tag + catatan, antrean kampanye, voucher | – | ✅ |
| Laporan | Ringkasan hari ini (order, omzet) | Omzet harian/bulanan, layanan terlaris, belum lunas, pengeluaran & laba, ekspor Excel |
| Akun staf + riwayat perubahan | – (owner saja) | ✅ |
| Label QR sepatu + scan untuk ubah status | – | ✅ |
| Multi cabang | 1 cabang | Per cabang, laporan gabungan |
| Standee akrilik fisik | Beli terpisah | Gratis 1 per cabang dengan paket tahunan |

**Harga Pro:** Rp129.000 per cabang per bulan, atau Rp1.290.000 per cabang per tahun (gratis 2 bulan).

**Batas 30 order:** dihitung dari order online + input staf per cabang per bulan kalender. Order yang `batal` atau `ditolak` tidak dihitung (kuotanya dikembalikan). Di order ke-24 (80%) owner dapat peringatan di dashboard. Saat batas tercapai, form order online di halaman toko diganti tombol chat WA toko, dan input order baru meminta upgrade. Order yang sudah ada tetap bisa diproses sampai selesai.

### 2.5 User Stories & Acceptance Criteria

#### A. Pelanggan — Halaman Toko & Order Online

**A1. Lihat toko**
*Sebagai pelanggan, saya ingin melihat layanan, harga, dan hasil kerja toko supaya yakin sebelum order.*
- Halaman `namatoko.bebasuhan.com` menampilkan: logo, nama, deskripsi, katalog (nama layanan, harga, estimasi hari, foto opsional), galeri before-after, preview kartu stempel loyalti (Pro, jika aktif), alamat + peta Google Maps, jam buka per hari (dan status "Buka/Tutup sekarang"), tombol chat WA toko, link sosmed, dan ulasan internal (rata-rata + daftar).
- Bisa dibuka tanpa login. LCP < 2,5 detik di 4G.
- Toko gratis menampilkan badge "Dibuat dengan Bebasuhan" yang menaut ke landing page.

**A2. Order online**
*Sebagai pelanggan, saya ingin memesan dari HP supaya tidak perlu chat bolak-balik.*
- Pelanggan memilih layanan per pasang sepatu dan jumlahnya, lalu melihat total sementara.
- Pilih **antar sendiri** atau **pickup**. Pickup wajib isi alamat, zona, tanggal, dan rentang jam. Ongkir dihitung dari zona yang diatur toko.
- Isi nama dan nomor WA (divalidasi format Indonesia), catatan opsional, dan kode voucher opsional (Pro).
- Harga, ongkir, dan diskon **dihitung ulang di server**. Angka dari browser tidak dipercaya.
- Setelah kirim, order berstatus `menunggu_konfirmasi`. Pelanggan diarahkan ke link lacak dan melihat tombol "Aktifkan notif WA" (lihat C1).
- Rate limit: maksimal 5 order per nomor WA per jam dan 30 request per menit per IP.

**A3. Bayar QRIS**
*Sebagai pelanggan, saya ingin membayar dengan QRIS dengan nominal pas.*
- Sistem membuat QRIS dinamis dari QRIS statis toko dengan menyisipkan nominal total (pakai logika `qris-dinamis`, MIT). Uang masuk langsung ke rekening/e-wallet toko. Bebasuhan tidak memegang uang.
- QRIS tampil di link lacak selama status bayar `belum_bayar`, dengan nominal dan nama merchant terlihat.
- Pelanggan bisa upload bukti bayar (gambar ≤ 5 MB). Status bayar menjadi `menunggu_verifikasi`, dan owner dapat kabar.
- QRIS statis toko divalidasi (struktur + CRC) saat disimpan di pengaturan.

#### B. Pelanggan — Link Lacak

**B1. Lacak order**
*Sebagai pelanggan, saya ingin tahu progres sepatu saya tanpa bertanya ke admin.*
- Link lacak menampilkan: kode order, nama toko, timeline status dengan jam, estimasi selesai, item per pasang dengan foto before (dan after jika sudah ada), nota (layanan, ongkir, diskon, total), status bayar, dan QRIS jika belum lunas.
- Data pribadi di halaman ini dibatasi: nama depan pelanggan dan alamat pickup yang disamarkan sebagian.
- Tombol "Chat toko" membuka WA ke nomor toko.

**B2. Ulasan setelah selesai**
*Sebagai pelanggan, saya ingin memberi ulasan setelah order selesai.*
- Saat status `selesai`, link lacak menampilkan form rating 1–5 + komentar (satu ulasan per order). Ulasan tampil di halaman toko. Toko bisa menyembunyikan ulasan, tapi tidak bisa mengubahnya.
- Tombol **"Ulas di Google Maps"** tampil untuk **semua** pelanggan, apa pun rating internalnya. Menampilkannya hanya untuk rating tinggi termasuk *review gating* yang dilarang Google.
- Stempel, voucher, dan hadiah **tidak boleh** dikaitkan dengan memberi ulasan Google.

**B3. Share before-after**
*Sebagai pelanggan, saya ingin membagikan hasil sepatu saya ke IG Story/WA.*
- Tombol share membuat gambar 9:16 (foto before + after berdampingan, bingkai, nama dan link toko). Pakai Web Share API, dengan fallback unduh gambar.
- Hanya tampil jika toko sudah upload foto after dan mengizinkan foto itu dibagikan.

**B4. Stempel, garansi, dan pesan ulang (Pro)**
- Link lacak menampilkan kartu stempel pelanggan sesuai desain kustom toko (judul, warna, grid slot, ikon stempel, milestone hadiah pada slot tertentu, dan catatan), dihitung per nomor WA, beserta voucher hadiah yang sudah terbuka.
- Selama masa garansi (diatur toko, misal 3 hari setelah `selesai`), ada tombol **Klaim garansi** dengan alasan + foto opsional. Klaim membuat order garansi Rp0 yang ditautkan ke order asal, dan owner dapat kabar.
- Tombol **Cuci lagi** membuka form order online dengan layanan dan data pelanggan dari order ini sudah terisi.

#### C. WhatsApp — Aturan Tetap

Dua jalur dengan tugas yang tidak boleh tertukar:

| Jalur | Isi | Cara kirim |
|---|---|---|
| **Nomor Bebasuhan** (satu nomor platform, Fonnte) | Hanya pesan transaksi dan bot sederhana | Otomatis dari server |
| **Nomor toko** | Kabar manual (paket Gratis), kampanye CRM (Pro), chat bebas | Tombol `wa.me`, staf menekan kirim sendiri |

**Promo, kampanye, ucapan ulang tahun, dan broadcast tidak pernah dikirim lewat nomor Bebasuhan.**

**C1. Opt-in pelanggan (syarat notif otomatis)**
*Sebagai platform, saya hanya mengirim notif ke pelanggan yang menghubungi nomor Bebasuhan lebih dulu, supaya nomor tidak diblokir.*
- **Hanya untuk toko Pro:** halaman konfirmasi order, link lacak, nota cetak, dan label QR menampilkan tombol/QR **"Aktifkan notif WA"**. Toko Gratis hanya menampilkan "Chat toko". Tombol ini membuka `wa.me/<nomor Bebasuhan>?text=cek <kode order>`.
- Saat pesan `cek <kode>` masuk dari nomor yang **sama dengan nomor WA di order**, nomor itu ditandai opt-in untuk toko tersebut. Bot membalas status order + "Notif otomatis aktif. Balas STOP untuk berhenti."
- Pelanggan yang tidak pernah opt-in **tidak menerima WA dari nomor Bebasuhan**. Link lacak tetap jalan, dan staf melihat tombol `wa.me` manual sebagai cadangan.
- `STOP` mencabut opt-in. `MULAI` mengaktifkannya lagi.

**C2. Notif otomatis ke pelanggan (Pro, hanya untuk yang opt-in)**
- Pesan terkirim saat: order diterima (+ link lacak + QRIS jika belum bayar), pembayaran lunas, siap diambil / sedang diantar, pengingat belum diambil (hari ke-X yang diatur toko, maksimal 2 kali), dan order selesai (+ link ulasan).
- Setiap pesan unik (nama, kode order, layanan, nominal), hanya memakai link dari domain `bebasuhan.com`, dan diakhiri "Balas STOP untuk berhenti."
- Median waktu dari status berubah sampai pesan terkirim ≤ 5 menit (ada jeda antrean, lihat 4.3).

**C3. Bot sederhana di nomor Bebasuhan (Pro)**
Bot berbasis kata kunci. Konteks toko diambil dari kode order, atau dari order terakhir nomor pengirim.

| Perintah | Balasan |
|---|---|
| `cek <kode>` | Jika nomor pengirim = nomor di order: status, estimasi, total, status bayar, link lacak. Jika beda: status saja ("siap diambil"), tanpa nama, alamat, atau nominal. |
| `harga` | Link katalog toko dari order terakhir pengirim. Kalau tidak ada order: pesan bantuan. |
| `jam` | Jam buka + alamat toko dari order terakhir pengirim. |
| `toko` | Link `wa.me` ke nomor toko dari order terakhir pengirim. |
| `STOP` / `MULAI` | Cabut / aktifkan lagi notif. |
| Lainnya | Pesan bantuan: daftar perintah + link `wa.me` toko terakhir. Bot tidak meneruskan chat bebas. |

| `daftar <kode toko>` | Opt-in pemilik toko untuk kabar toko (C4). Hanya diterima dari tombol di wizard onboarding yang sedang aktif untuk toko itu. |

- **Aturan semua paket:** link lacak atau detail order apa pun hanya dikirim jika nomor pengirim = nomor di order. Pengirim lain mendapat balasan umum + link `wa.me` toko.
- Toko gratis tidak memakai bot. Kalau pelanggan toko gratis (nomornya cocok) mengirim `cek <kode>`, bot membalas link lacak + link chat toko, tanpa menandai opt-in.
- Rate limit: maksimal 10 perintah `cek` per nomor per jam, untuk mencegah tebak kode.

**C4. Kabar ke pemilik toko (semua paket)**
- Saat onboarding, owner menekan tombol yang membuka `wa.me/<nomor Bebasuhan>?text=daftar <kode toko>` dari HP-nya. Nomor itu menjadi penerima kabar toko.
- Kabar terkirim saat: ada order online baru, bukti bayar diupload, klaim garansi masuk, langganan Pro aktif, dan 7/1 hari sebelum Pro habis.

**C5. Kabar manual (paket Gratis)**
- Di setiap perubahan status, staf melihat tombol **Kirim WA** yang membuka WA di HP toko dengan pesan sudah terisi (template sama dengan C2). Staf menekan kirim sendiri.

#### D. Owner & Staf — Operasional

**D1. Onboarding toko**
- Daftar dengan email + password atau Google. Wizard: nama toko + slug subdomain, cabang pertama, jam buka, QRIS statis (upload gambar atau tempel string), layanan awal (atau impor contoh layanan cuci sepatu), Google Maps link/Place ID, dan opt-in WA owner (C4).
- Slug divalidasi: huruf kecil, angka, tanda hubung, unik, dan tidak memakai kata cadangan (`app`, `admin`, `www`, `api`, `t`, `r`).

**D2. Kelola katalog, galeri, zona, tahap status**
- CRUD layanan (nama, harga, estimasi hari, foto, aktif/nonaktif, urutan). CRUD foto galeri. CRUD zona pickup + ongkir. Ganti nama atau matikan tahap status tengah.

**D3. Input order di toko**
- Staf input order dalam ≤ 60 detik: cari atau buat pelanggan (nomor WA), tambah item per pasang, pilih layanan, catatan kondisi, foto before.
- Order online masuk ke daftar `menunggu_konfirmasi`. Toko bisa terima (opsional ubah harga setelah lihat sepatu, dengan alasan) atau tolak.

**D4. Ubah status cepat**
- Ubah status per order atau beberapa order sekaligus. Upload foto after per item.
- **(Pro) Label QR:** cetak label per item (kode order, nomor pasang "1/2", nama depan, QR). Format: printer thermal 58 mm dan A4 stiker. Scan QR dengan kamera HP di dashboard membuka item itu untuk ubah status.

**D5. Konfirmasi bayar**
- Daftar order `menunggu_verifikasi` urut dari yang tertua, dengan bukti + nominal yang diharapkan. Tombol **Lunas** atau **Tolak bukti** (dengan alasan). Lunas tunai bisa langsung tanpa bukti.

**D6. Akun staf (Pro)**
- Owner mengundang staf lewat email. Staf bisa input order, ubah status, konfirmasi bayar, dan cetak label. Staf **tidak bisa** melihat laporan omzet/laba, pengeluaran, pengaturan, atau langganan.
- Riwayat perubahan mencatat siapa mengubah status, harga, pembayaran, dan pengaturan.

**D7. Pengingat ambil + biaya simpan (Pro)**
- Toko mengatur hari pengingat dan biaya simpan per hari setelah X hari (opsional). Biaya simpan otomatis ditambahkan ke tagihan dan tampil di link lacak.

#### E. Owner — CRM, Loyalti, dan Laporan

**E1. Data pelanggan**
- Daftar pelanggan per toko: nama, nomor WA, total order, total belanja, order terakhir, status opt-in, dan stempel. Detail berisi riwayat order.
- Owner bisa menghapus data pelanggan atas permintaan (UU PDP). Order lama tetap tercatat tanpa nama dan nomor.

**E2. Segmen otomatis + tag (Pro)**
- Segmen otomatis: **baru** (1 order), **langganan** (≥ 3 order dalam 90 hari), **VIP** (10% belanja tertinggi), **tidur** (> 60 hari tanpa order). Owner bisa menambah tag dan catatan manual.

**E3. Antrean kampanye (Pro)**
- Owner membuat kampanye: pilih segmen/tag, tulis pesan dengan variabel (`{nama}`, `{voucher}`, `{link_toko}`), dan voucher opsional.
- Kampanye otomatis yang bisa diaktifkan: **pengingat cuci ulang** (X hari setelah order terakhir), **ajakan balik** (masuk segmen tidur), dan **ulang tahun** (jika tanggal lahir diisi).
- Sistem membuat **antrean kirim**. Staf menekan **Kirim** per penerima, WA toko terbuka dengan pesan terisi (`wa.me`), lalu staf menekan kirim. Antrean mencatat yang sudah diklik.
- Pelanggan yang meminta berhenti bisa ditandai "jangan dikirimi promo" dan tidak masuk antrean lagi.

**E4. Voucher (Pro)**
- Diskon persen atau nominal, minimum belanja, batas pakai total dan per pelanggan, masa berlaku, dan opsional khusus segmen. Dipakai di order online atau saat input order. Divalidasi di server.

**E5. Kartu stempel loyalti (Pro)**
- Toko mengatur: 1 stempel per pasang (atau per order) yang `selesai` dan `lunas`, jumlah total slot (2–30), serta **multi-milestone** hadiah bebas di nomor slot mana pun (diskon %, potongan Rp, atau gratis layanan tertentu, dengan teks badge singkat di lingkaran slot seperti `15%`, `FREE 1`, `50%`).
- Setiap milestone yang tercapai otomatis membuat voucher pribadi untuk pelanggan tersebut.
- Toko memilih perilaku setelah kartu penuh: reset otomatis dengan sisa stempel lanjut ke kartu baru (*carry-over*), reset otomatis ke 0 tanpa *carry-over*, atau berhenti di slot terakhir sampai direset manual oleh toko.
- Toko bebas mengkustomisasi tampilan kartu dengan *live preview*: judul kartu (misal "Kartu Andalan"), warna latar & warna stempel/hadiah, jumlah kolom grid (3–6), ikon stempel terisi (centang, bintang, kilap, atau logo toko), dan catatan/syarat kartu. Contoh kartu tampil di halaman toko publik (jika aktif) dan progres nyatanya tampil di link lacak.

**E6. Laporan (Pro; Gratis hanya ringkasan hari ini)**
- Omzet harian/bulanan (berdasarkan tanggal lunas), jumlah order dan pasang, layanan terlaris, daftar belum lunas, dan perbandingan per cabang.
- Pengeluaran: catat kategori (sabun & bahan, gaji, sewa, listrik, lainnya), nominal, tanggal, dan cabang. **Laba bersih** = omzet − pengeluaran per periode.
- Ekspor Excel (.xlsx) untuk order, pelanggan, dan pengeluaran.

**E7. QR ulasan Google Maps + standee**
- Dari Place ID / link Maps toko, sistem membuat link ulasan langsung + QR dalam bingkai berisi logo dan nama toko. Unduh PDF (A5, A6) dan PNG.
- **Standee akrilik fisik:** tombol "Pesan standee" membuat permintaan ke super-admin (alamat kirim, jumlah). Produksi, pengiriman, dan pembayaran diproses manual oleh super-admin. Harga *TBD*. Setiap cabang dengan Pro tahunan mendapat 1 gratis. Tidak dibangun toko online untuk standee.

#### F. Super-admin & Langganan

**F1. Tagihan Pro dengan konfirmasi manual**
- Owner menekan **Upgrade** di dashboard, lalu memilih bulanan atau tahunan dan jumlah cabang. Total = harga × jumlah cabang, dihitung di server.
- Sistem membuat tagihan dengan nomor unik dan menampilkan **QRIS dinamis milik Bebasuhan** dengan nominal pas (logika QRIS yang sama dengan order toko). Rekening transfer bank ditampilkan sebagai alternatif.
- Owner upload bukti bayar. Tagihan menjadi `menunggu_verifikasi`, dan super-admin dapat kabar (email + WA ke nomor pribadi).
- Super-admin cek mutasi, lalu klik **Aktifkan** atau **Tolak** (dengan alasan). Saat aktif, masa Pro bertambah 1 bulan atau 1 tahun dari tanggal habis sebelumnya (atau dari hari ini jika sudah habis), dan owner dapat kabar (C4).
- Tagihan yang tidak dibayar dalam 3 hari otomatis kedaluwarsa.
- Super-admin juga bisa mengaktifkan, memperpanjang, atau menonaktifkan Pro tanpa tagihan (misal promo atau kompensasi), dengan catatan alasan.
- Target: median waktu dari upload bukti sampai Pro aktif ≤ 12 jam.

**F2. Panel super-admin**
- Daftar toko (paket, cabang, jumlah order bulan ini, masa aktif Pro), suspend/aktifkan toko, aktivasi manual, antrean tagihan `menunggu_verifikasi`, antrean permintaan standee, status nomor WA Fonnte (terhubung/putus), dan log webhook Fonnte.
- Saat Pro habis, toko turun ke Gratis (data tidak dihapus). Fitur Pro terkunci, badge kembali tampil, dan batas 30 order berlaku mulai bulan berikutnya.

### 2.6 Alur Pengguna Utama

```
Pelanggan:  buka link di bio IG ─> lihat katalog ─> order (pickup/antar) ─> link lacak
            ─> [Aktifkan notif WA: kirim "cek <kode>"] ─> bayar QRIS + upload bukti
            ─> dapat kabar status (Pro: otomatis / Gratis: dari staf) ─> ambil sepatu
            ─> ulas (internal + Google Maps) ─> share before-after ─> stempel bertambah

Staf:       order online masuk / pelanggan datang ─> input order + foto before + label QR
            ─> scan QR, ubah status per tahap ─> foto after ─> konfirmasi Lunas ─> selesai

Owner:      daftar ─> wizard toko ─> taruh link di bio ─> pantau order + laporan
            ─> kampanye ke pelanggan tidur (antrean klik WA toko) ─> upgrade Pro: bayar QRIS + upload bukti ─> super-admin aktifkan
```

### 2.7 Non-Goals (tidak dibangun)

- **Konfirmasi bayar otomatis** (payment gateway / cek mutasi). MVP memakai konfirmasi manual (lihat 5.1).
- **Bebasuhan memegang uang pelanggan** atau menjadi payment processor. Uang order selalu langsung ke QRIS toko.
- **Kampanye atau promo lewat nomor WA Bebasuhan**, dan kirim massal otomatis dari nomor toko.
- **Toko menyambungkan nomor WA sendiri lewat API.**
- **Menarik ulasan Google ke halaman toko.** Butuh Google Places API berbayar. Halaman hanya menampilkan ulasan internal.
- **Bot AI / chat bebas.** Bot hanya mengenali kata kunci di C3.
- **Aplikasi mobile native.** Dashboard dan halaman publik adalah web responsif.
- **n8n atau layanan otomasi terpisah.** Semua logika ada di aplikasi Next.js.
- **Akun pelanggan, marketplace antar toko, dan custom domain toko.**
- **Toko online standee.** Permintaan standee diproses manual.

---

## 3. AI System Requirements

Tidak berlaku. Bebasuhan tidak memakai model AI. Bot WA berbasis kata kunci (C3) dengan balasan dari template dan data order.

---

## 4. Technical Specifications

### 4.1 Tech Stack

| Lapisan | Pilihan |
|---|---|
| Frontend + backend | **Next.js** (App Router, TypeScript) |
| UI | **shadcn/ui** + Tailwind CSS |
| Database | **MySQL 26.10** (sama di Mac dan VPS), terpasang langsung di VPS, hanya listen `127.0.0.1` |
| ORM & migrasi | **Drizzle ORM** + drizzle-kit |
| Auth | **Better Auth** (email + password, Google OAuth), sesi di MySQL |
| Penyimpanan file | Disk VPS, folder privat di luar `public/` (foto sepatu, bukti bayar, logo, galeri) |
| QRIS dinamis | Logika dari `verssache/qris-dinamis` (MIT, TypeScript): parse TLV, tag 01 → `12`, sisip tag 54, hitung ulang CRC16 |
| Job terjadwal | Scheduler bawaan aplikasi (`schedule:run`) dipicu systemd timer tiap 1 menit; job berat jalan di queue worker (`queue:work --queue=wa,default`) |
| Hosting | VPS Linux x86_64, tanpa Docker: satu binary release + 3 unit systemd (web, queue worker, scheduler) + Caddy + MySQL native. Runbook: `docs/deploy.md` |
| Reverse proxy + SSL | Caddy dengan wildcard SSL `*.bebasuhan.com` lewat DNS-01 (DNS di Cloudflare) |
| WhatsApp | **Fonnte**, satu nomor platform Bebasuhan + satu nomor cadangan. Kirim lewat API, terima lewat webhook pesan masuk (untuk bot dan opt-in). |
| Tagihan langganan | QRIS dinamis + rekening milik Bebasuhan, upload bukti, konfirmasi manual super-admin |
| Email | SMTP murah/gratis (misal Resend tier gratis) untuk auth dan undangan staf |
| Excel | Library xlsx di server untuk ekspor |

**Kenapa Fonnte, bukan WA Cloud API resmi:** Fonnte biaya flat dan setup cepat. API resmi butuh verifikasi bisnis Meta dan bayar per pesan (lihat 5.1). Pindah dijadwalkan saat Pro mencapai 50 toko.

### 4.2 Arsitektur & Routing

```
                ┌────────── Cloudflare DNS: *.bebasuhan.com → IP VPS ──────────┐
Browser ───────►│ Caddy (wildcard SSL)                                            │
                │   ├─ www.bebasuhan.com     → 301 ke bebasuhan.com             │
                │   ├─ bebasuhan.com         → binary (landing + harga)         │
                │   ├─ app.bebasuhan.com     → binary (dashboard owner/staf)    │
                │   ├─ admin.bebasuhan.com   → binary (super-admin)             │
                │   └─ {slug}.bebasuhan.com  → binary (halaman toko, /t/<token> lacak, /r/<token> ulasan) │
                │   binary = systemd janjiyan-web di 127.0.0.1:8000               │
                │   MySQL → native, hanya 127.0.0.1                               │
                └─────────────────────────────────────────────────────────────────┘
Fonnte  ──webhook pesan masuk──►  /api/webhooks/fonnte  (opt-in, bot, STOP)
systemd timer ──tiap 1 menit──►  schedule:run → antrean WA, pengingat, cek perangkat WA, kampanye, Pro & tagihan kedaluwarsa
                                   (job dikerjakan janjiyan-queue: queue:work --queue=wa,default)
```

- Middleware aplikasi membaca header Host untuk menentukan mode (landing/app/admin/toko).
- Halaman toko dan link lacak tidak butuh login. Cookie auth hanya berlaku di `app.` dan `admin.`.

### 4.3 Aturan Kunci

1. **Multi-tenant:** setiap tabel milik toko punya `shop_id` (dan `branch_id` bila relevan). Semua query lewat helper data-access yang wajib menerima `shop_id` dari sesi yang sudah dicek keanggotaannya. Wajib ada test otomatis: user toko A tidak bisa membaca atau mengubah data toko B.
2. **Kode & token:** `orders.code` UNIQUE global (prefix toko + 6 karakter acak). `orders.track_token` UNIQUE, acak ≥ 22 karakter, satu-satunya kunci untuk link lacak dan ulasan.
3. **Harga di server:** total, ongkir, diskon voucher, biaya simpan, dan nominal QRIS selalu dihitung di server.
4. **Batas paket & kuota:** dicek di server. Jumlah order per cabang per bulan memakai `usage_counters` yang dinaikkan atomik (`UPDATE ... SET n = n + 1 WHERE n < batas`) dan diturunkan saat order menjadi `batal` atau `ditolak`, dalam transaksi yang sama dengan perubahan status.
5. **Antrean WA:** tabel `wa_messages` (tujuan, isi, jenis, status, percobaan). Worker cron mengirim dengan jeda acak 5–15 detik, batas per jam dan per hari yang bisa diatur super-admin, dan retry maksimal 3 kali. Jenis `promo` ditolak di level kode untuk nomor Bebasuhan.
6. **Opt-in:** tabel `wa_optins (phone, shop_id, status, source_order_id, updated_at)`. Notif pelanggan hanya dikirim jika status `aktif`.
7. **Waktu:** disimpan UTC, ditampilkan sesuai zona waktu toko (default Asia/Jakarta).
8. **Webhook:** semua webhook memeriksa secret/signature, idempoten berdasarkan ID event, dan disimpan mentah di `webhook_logs` untuk debug.
9. **Foto:** dikompres ke WebP ≤ 300 KB di server sebelum disimpan.

**Tabel utama (draf):** tabel Better Auth (`user`, `session`, `account`, `verification`), `shops`, `branches`, `shop_members`, `services`, `status_stages`, `pickup_zones`, `customers`, `orders`, `order_items`, `order_status_logs`, `order_photos`, `payment_proofs`, `reviews`, `warranty_claims`, `loyalty_programs`, `loyalty_stamps`, `vouchers`, `voucher_redemptions`, `customer_tags`, `campaigns`, `campaign_queue`, `expenses`, `subscriptions`, `subscription_payments`, `usage_counters`, `wa_messages`, `wa_optins`, `standee_requests`, `webhook_logs`, `audit_logs`.

### 4.4 Integration Points

- **Better Auth:** email + password dan Google OAuth untuk owner, staf, dan super-admin.
- **Fonnte:**
  - Kirim: dari worker antrean (4.3 no. 5).
  - Terima: webhook pesan masuk → parser perintah C3 → balas lewat antrean.
  - Status perangkat: dicek berkala. Jika putus, super-admin dapat alert (email + WA ke nomor pribadi) dan bisa mengalihkan pengiriman ke nomor cadangan.
- **QRIS:** QRIS statis toko disimpan sebagai string. Konversi ke dinamis terjadi di server setiap kali tagihan ditampilkan.
- **Google Maps:** link ulasan dibangun dari Place ID (`https://search.google.com/local/writereview?placeid=<id>`). Peta di halaman toko memakai embed tanpa API key berbayar.
- **Cloudflare:** DNS wildcard + token API untuk DNS-01 SSL.

### 4.5 Security & Privacy

- **UU PDP No. 27/2022:** nama, nomor WA, alamat pickup, dan foto sepatu pelanggan adalah data pribadi. Wajib ada Kebijakan Privasi. Data hanya dipakai untuk order dan CRM toko yang bersangkutan, tidak dibagi antar toko. Owner bisa menghapus data pelanggan atas permintaan.
- **Anti tebak kode:** link lacak hanya bisa dibuka dengan token panjang. Bot hanya memberi detail jika nomor pengirim = nomor di order, ditambah rate limit `cek` per nomor.
- **Rate limit** endpoint publik: order, upload bukti, dan form ulasan.
- **Upload:** hanya tipe gambar, divalidasi di server, ≤ 5 MB, nama file acak. Bukti bayar hanya bisa dibuka owner/staf toko itu. Foto order bisa dibuka lewat token lacak.
- **Audit log:** konfirmasi bayar, ubah harga order, batal oleh toko, hapus pelanggan, dan semua aksi super-admin.
- **Backup:** `mysqldump` harian + salinan folder upload ke penyimpanan di luar VPS, simpan 14 hari. Uji restore sebulan sekali.
- **Secret** (token Fonnte, password MySQL, `APP_KEY`, token Cloudflare) hanya ada di environment server (`.env` mode 600 / drop-in systemd).

### 4.6 Target Non-Fungsional

| Metrik | Target |
|---|---|
| LCP halaman toko dan link lacak (4G, mobile) | < 2,5 detik |
| Input order di toko (staf terlatih) | ≤ 60 detik per order 1 pasang |
| Median status berubah → notif WA terkirim (Pro, opt-in) | ≤ 5 menit |
| Balasan bot untuk `cek <kode>` | ≤ 30 detik |
| Uptime | ≥ 99% per bulan |
| Lighthouse Accessibility halaman publik | ≥ 90 |
| Kebocoran data antar toko | 0 |

### 4.7 Perkiraan Biaya Bulanan

| Item | Perkiraan |
|---|---|
| VPS, domain `bebasuhan.com` | Sudah dimiliki |
| Cloudflare DNS, MySQL, Better Auth, disk VPS, email tier gratis | Rp0 |
| Fonnte (2 nomor: utama + cadangan) | *TBD*. Cek harga paket Fonnte terbaru. |
| Tagihan langganan | Rp0 biaya platform. QRIS Bebasuhan bisa kena MDR (potongan per transaksi) dari penyedia QRIS. Cek tarif ke penyedia. |
| Standee akrilik | Biaya produksi + ongkir per unit. *TBD*, dibebankan ke harga jual standee. |

---

## 5. Risks & Roadmap

### 5.1 Phased Rollout

**MVP (tanpa deadline, semua fitur bagian 2).** Semua dibangun dan dites di lokal dulu. Deploy ke VPS dilakukan paling akhir (keputusan pemilik produk, 28 November 2026). Urutan bangun:

| Tahap | Fokus | Hasil yang bisa dicek |
|---|---|---|
| 1 | Fondasi | Next.js + shadcn + Drizzle + Better Auth, MySQL lokal. Routing subdomain. Wizard toko. |
| 2 | Halaman toko & order | Katalog, galeri, info, zona pickup, order online, input order staf, status order, link lacak dengan token. |
| 3 | Pembayaran | QRIS dinamis, upload bukti, konfirmasi Lunas, nota. |
| 4 | WhatsApp | Fonnte kirim + webhook, opt-in, notif otomatis, bot C3, kabar owner, tombol `wa.me` manual, nomor cadangan + alert. Pemanasan nomor 2–4 minggu dengan volume kecil. |
| 5 | Operasional Pro | Akun staf, label QR + scan, foto after + share, garansi, cuci lagi, pengingat ambil + biaya simpan, multi cabang. |
| 6 | CRM & laporan | Pelanggan, segmen, tag, antrean kampanye, voucher, stempel loyalti, ulasan + QR Google Maps + bingkai, laporan + pengeluaran + laba + ekspor. |
| 7 | Monetisasi, deploy & launch | Paket + batas, badge, tagihan Pro (QRIS Bebasuhan + bukti + aktivasi manual), panel super-admin, permintaan standee, landing page + harga, Kebijakan Privasi. Lalu deploy: VPS + binary release + systemd + MySQL native + Caddy wildcard SSL + backup. **Pilot di toko milik sendiri + 2–3 toko kenalan**, lalu **launch publik.** |

**v1.1, pemicu: 50 toko Pro.** Pindah nomor Bebasuhan ke **WA Cloud API resmi**:
- Verifikasi bisnis di Meta Business Suite (NIB/akta + NPWP, alamat dan website yang sama dengan dokumen), daftarkan nomor, ajukan nama tampilan dan template.
- Biaya per 1 Oktober 2026 menurut halaman harga Meta: tarif per pesan terkirim. Pesan **utility** (notif status) dikenai biaya, termasuk yang dikirim di dalam jendela 24 jam. Pesan **service** (balasan bot) gratis 1.000 pertama per nomor per bulan, sesudahnya bayar.
- Tarif utility Indonesia ≈ Rp357 per pesan sebelum PPN. **Belum diverifikasi:** angka ini dari reseller (Sleekflow), bukan tabel IDR resmi Meta. Cek di Business Suite sebelum menghitung ulang harga Pro. Perkiraan ≈ Rp800 per order (2 notif).
- Batas kirim akun baru 250 nomor unik per 24 jam, naik ke 2.000 setelah verifikasi, lalu bertahap sampai tanpa batas.

**v2.0, pemicu: toko meminta dan volume order cukup.** **Konfirmasi bayar otomatis** lewat payment gateway (Midtrans/Xendit, sub-merchant + KYC per toko) atau layanan cek mutasi.

### 5.2 Risiko

| # | Risiko | Dampak | Mitigasi |
|---|---|---|---|
| R1 | **Nomor Bebasuhan diblokir WA.** Fonnte tidak resmi. Risiko kecil dengan opt-in, tapi tidak nol. | Notif dan bot semua toko Pro mati | Opt-in wajib, pesan transaksi saja, isi unik, jeda antrean, pemanasan nomor. Link lacak tetap sumber utama. Tombol `wa.me` manual sebagai cadangan. Pindah ke API resmi di v1.1. |
| R2 | **Nomor cadangan tidak punya opt-in.** Saat pindah ke cadangan, pelanggan belum pernah chat ke nomor itu. | Kirim ke nomor cadangan = kirim ke orang asing, risiko blokir tinggi | Setelah pindah, nomor cadangan **hanya membalas** pesan masuk dan mengirim ke pelanggan yang opt-in ulang. Link opt-in di lacak/nota otomatis menunjuk nomor aktif. |
| R3 | **Pelanggan tidak mau opt-in**, sehingga notif otomatis jarang terpakai | Nilai Pro terasa kecil | Tombol opt-in mencolok di konfirmasi order, lacak, nota, dan label. Pantau target ≥ 40% (Success Criteria 4). |
| R4 | **Kode order ditebak** untuk melihat data pelanggan lain | Data pribadi bocor | Token lacak panjang terpisah, bot membatasi detail ke nomor pemilik order, rate limit. |
| R5 | **Aktivasi Pro manual lambat** atau terlewat saat super-admin sibuk | Owner sudah bayar tapi Pro belum aktif, kesal | Kabar ke super-admin setiap bukti masuk, antrean urut dari yang tertua, target ≤ 12 jam. Owner bisa lihat status tagihan di dashboard. |
| R6 | **Bukti bayar palsu** atau QRIS dibayar dengan nominal salah | Toko rugi | Toko wajib cek mutasi sebelum klik Lunas. Nominal yang diharapkan tampil jelas. Konfirmasi otomatis di v2.0. |
| R7 | **Tanpa RLS di MySQL**, satu query lupa filter `shop_id` | Data bocor antar toko | Helper data-access wajib `shop_id`, test otomatis lintas toko, review khusus query baru. |
| R8 | **Biaya WA melonjak setelah pindah ke API resmi** (≈ Rp800/order) | Margin Pro Rp129rb tergerus di toko ramai | Hitung ulang harga sebelum pindah. Opsi: kuota notif per cabang + top-up, atau naikkan harga Pro. |
| R9 | **Pelanggaran kebijakan ulasan Google** | Ulasan toko dihapus Google | Tombol ulasan Google tampil untuk semua rating. Tidak ada insentif untuk ulasan Google. |
| R10 | **Scope besar untuk pembangun solo** | Launch mundur | Urutan tahap 5.1. Soklenn dipakai sebagai data uji di lokal sejak tahap 2. Pilot nyata baru setelah deploy di tahap 7. |
| R11 | **Disk VPS penuh** oleh foto sepatu | Upload gagal | Kompres WebP ≤ 300 KB, pantau disk, kebijakan simpan foto order (misal hapus otomatis foto order > 12 bulan kecuali galeri). Pindah ke object storage bila perlu. |
| R12 | **VPS tunggal** jadi titik gagal | Semua toko mati | Pantau uptime, dokumentasi restore ke VPS baru < 2 jam. |

---

## Lampiran A: Riset Pasar Singkat (November 2026)

| Kompetitor | Harga per bulan | Catatan |
|---|---|---|
| Nara POS | Rp35rb (1 outlet, 1 kasir) + Rp5rb per outlet/kasir | Ada kategori cuci sepatu, foto before-after di nota. Android saja. |
| Indry | Rp35rb / Rp50rb / Rp75rb per outlet | WA otomatis dari nomor outlet di paket Standard ke atas. Generik laundry. |
| Edobi | Rp30rb / Rp55rb / Rp105rb | Generik laundry. |
| BOS CLEAN | Rp199rb / Rp249rb per cabang | Khusus laundry + cuci sepatu. |
| Lynk.id Pro | ~Rp99rb | Link-in-bio umum, tidak paham order sepatu. |

Dari halaman yang diperiksa, tidak ada kompetitor yang menyebut halaman toko publik, order online pelanggan, atau link lacak untuk pelanggan. Di situ celah Bebasuhan.

## Lampiran B: Keputusan & Pertanyaan Terbuka

**Sudah diputuskan:**
- **Produk:** Janjiyan (sekarang Bebasuhan) pindah ke SaaS cuci sepatu: halaman toko + order online + lacak status + CRM dalam satu produk.
- **Paket:** Gratis (30 order per cabang per bulan, WA manual, badge) dan Pro Rp129rb per cabang per bulan / Rp1.290rb per tahun.
- **Pembayaran order:** QRIS dinamis milik toko, konfirmasi manual. Otomatis di v2.0.
- **Tagihan Pro:** manual. Owner bayar QRIS dinamis Bebasuhan (atau transfer), upload bukti, super-admin aktifkan. Lynk.id tidak dipakai.
- **WA:** satu nomor Bebasuhan via Fonnte untuk notif transaksi + bot sederhana, wajib opt-in. Promo selalu lewat nomor toko dengan antrean klik. Pindah ke API resmi di 50 toko Pro.
- **QR ulasan Google Maps:** file siap cetak untuk semua + standee fisik (jual / bonus Pro tahunan).
- **Target:** 50 toko Pro dalam 6 bulan setelah launch, plus target 2–5 di Success Criteria. Tanpa deadline launch.
- **Batas Gratis:** 1 cabang, 30 order per bulan (order batal/ditolak tidak dihitung), daftar pelanggan tetap bisa dilihat.
- **Standee bonus:** 1 per cabang dengan Pro tahunan.
- **Tanpa n8n:** logika WA dan bot ada di aplikasi Next.js.
- **Stack:** Next.js + shadcn + MySQL + Drizzle + Better Auth, self-host di VPS.

**Masih terbuka:**
1. QRIS statis + rekening resmi milik Bebasuhan untuk tagihan Pro.
2. Harga paket Fonnte untuk 2 nomor, dan batas kirim per jam/hari awal.
3. Harga jual standee akrilik dan vendor produksinya.
4. Spesifikasi VPS (RAM ≥ 2 GB, cek dengan `free -h` dan `df -h`).

## Lampiran C: Referensi

- Harga kompetitor: [BOS CLEAN](https://bosclean.com/), [Nara POS](https://narapos.id/), [Indry](https://indry.id/), [Edobi](https://edobi.id/)
- Lynk.id Pro: [DailySocial](https://en.dailysocial.id/post/what-is-link-id)
- QRIS dinamis: [verssache/qris-dinamis](https://github.com/verssache/qris-dinamis) (MIT)
- WhatsApp Business Platform: [Pricing](https://developers.facebook.com/docs/whatsapp/pricing), [Messaging limits](https://developers.facebook.com/docs/whatsapp/messaging-limits)
- Tarif Rupiah WA (reseller, belum diverifikasi): [Sleekflow](https://help.sleekflow.io/id_ID/whatsapp/daftar-harga)
