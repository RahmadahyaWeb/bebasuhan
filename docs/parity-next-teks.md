# Teks Next yang belum ada di Rust

Dibuat otomatis: kalimat Indonesia (>=12 huruf) dari `app/`, `lib/`, `components/` Next yang tidak ditemukan di `src/` + `resources/` Rust ("Janjiyan" dibaca "Bebasuhan"). Judul tab dan path import dibuang. Tiap baris dicentang saat diperbaiki atau diputuskan beda.


## `app/admin/(panel)/toko/[id]/page.tsx`

- [ ] Ya, aktifkan toko

## `app/dash/cabang/actions.ts`

- [ ] Cabang tidak valid.

## `app/dash/ditangguhkan/page.tsx`

- [ ] Toko sedang ditangguhkan
- [ ] Janjiyan menangguhkan toko ini, jadi dashboard, halaman toko, dan order online sedang tutup. Link lacak pelanggan tetap jalan. Hubungi Janjiyan lewat WA untuk penjelasan.

## `app/dash/foto-toko/[id]/page.tsx`

- [ ] Ubah foto toko
- [ ] Foto akan hilang dari halaman toko.

## `app/dash/foto-toko/page.tsx`

- [ ] Foto suasana toko, tim, proses cuci, atau produk. ${rows.length}/${MAX_SHOP_PHOTOS} foto terpakai.

## `app/dash/galeri/[id]/page.tsx`

- [ ] Foto sebelum dan sesudah hilang dari halaman toko.

## `app/dash/galeri/actions.ts`

- [ ] Pilih foto sebelum dan sesudah.

## `app/dash/galeri/page.tsx`

- [ ] Foto sebelum dan sesudah dari toko kamu sendiri. Tampil di halaman toko dengan urutan ini.
- [ ] Foto hasil cuci bikin pelanggan lebih yakin order.

## `app/dash/langganan/actions.ts`

- [ ] Gagal menyimpan foto bukti bayar. Coba lagi.

## `app/dash/layanan/[id]/page.tsx`

- [ ] Layanan hilang dari halaman toko. Order lama tetap menyimpan nama dan harganya.

## `app/dash/layanan/page.tsx`

- [ ] Tambahkan layanan supaya pelanggan bisa order.

## `app/dash/loyalti/actions.ts`

- [ ] Daftar hadiah tidak valid.

## `app/dash/mulai/actions.ts`

- [ ] Place ID tidak ketemu dari link ini. Cari toko kamu di Place ID Finder lalu tempel Place ID-nya.

## `app/dash/mulai/layanan/page.tsx`

- [ ] Pelanggan memilih layanan ini saat order. Foto dan urutan bisa diatur nanti di menu layanan.

## `app/dash/order/[id]/foto/page.tsx`

- [ ] Kembali ke daftar order

## `app/dash/order/[id]/label/not-found.tsx`

- [ ] Label tidak ditemukan

## `app/dash/order/[id]/nota/page.tsx`

- [ ] Kembali ke daftar order

## `app/dash/order/actions.ts`

- [ ] Isi harga baru dalam rupiah.

## `app/dash/order/masuk/page.tsx`

- [ ] Order online yang menunggu kamu terima atau tolak. Yang paling lama di atas.

## `app/dash/order/page.tsx`

- [ ] Cari order, majukan tahap dengan satu klik, atau pilih beberapa order sekaligus.

## `app/dash/order/photo-actions.ts`

- [ ] Item order tidak valid.
- [ ] Pilih foto sesudah terlebih dahulu.

## `app/dash/pembayaran/page.tsx`

- [ ] Cocokkan bukti bayar pelanggan dengan mutasi rekening sebelum menandai lunas.

## `app/dash/pengeluaran/actions.ts`

- [ ] Pengeluaran tidak ditemukan.

## `app/dash/profil/page.tsx`

- [ ] Yang dilihat pelanggan di halaman toko kamu.

## `app/dash/staf/actions.ts`

- [ ] Pilihan cabang tidak valid.

## `app/dash/tahap/page.tsx`

- [ ] Tahap di tengah bisa kamu ganti nama atau matikan. Tahap yang mati tidak muncul saat mengubah status dan di link lacak.

## `app/dash/undangan/[token]/page.tsx`

- [ ] ${invite.inviterName} mengundang kamu sebagai staf${invite.branchName ?
- [ ] Kamu diundang sebagai staf${invite.branchName ?

## `app/dash/verifikasi-email/page.tsx`

- [ ] Pastikan email kamu aktif sebelum membuat atau mengelola toko.

## `app/dash/zona/[id]/page.tsx`

- [ ] Zona hilang dari form order. Order lama tetap menyimpan nama zona dan ongkirnya.

## `app/dash/zona/actions.ts`

- [ ] Isi nama zona (2–60 karakter).
- [ ] Ongkir harus angka rupiah, 0 sampai 1 juta.

## `app/landing/page.tsx`

- [ ] Pelanggan cek sendiri kapan sepatunya siap.
- [ ] Kamu fokus merawat sepatu, bukan balas chat.

## `app/landing/privasi/page.tsx`

- [ ] Cloudflare, untuk alamat domain janjiyan.web.id

## `app/not-found.tsx`

- [ ] Halaman tidak ditemukan

## `app/shop/[slug]/page.tsx`

- [ ] Lihat foto sebelum dan sesudah${heroGallery.caption ?

## `app/shop/[slug]/t/[token]/actions.ts`

- [ ] Gagal menyimpan foto bukti bayar. Coba lagi.
- [ ] Pilihan pasang sepatu tidak valid.
- [ ] Gagal menyimpan foto klaim. Coba lagi.

## `app/shop/[slug]/t/[token]/nota/page.tsx`

- [ ] Nota tidak ditemukan

## `app/shop/[slug]/t/[token]/page.tsx`

- [ ] ? `Pickup · ${order.pickupZoneName ??

## `components/admin/admin-form.tsx`

- [ ] Batas harian harus >= batas per jam.

## `components/auth/auth-errors.ts`

- [ ] Email ini sudah terdaftar. Coba masuk.
- [ ] Format email belum benar.
- [ ] Email belum diverifikasi. Kami baru mengirim ulang link verifikasi — cek kotak masuk atau folder spam kamu.
- [ ] Link sudah tidak berlaku. Minta link baru.
- [ ] Link sudah kedaluwarsa. Minta link baru dengan masuk atau kirim ulang verifikasi.

## `components/auth/forgot-password-form.tsx`

- [ ] Format email belum benar.
- [ ] Isi email akun kamu.

## `components/auth/reset-password-form.tsx`

- [ ] Link sudah tidak berlaku atau tidak lengkap.

## `components/auth/sign-in-form.tsx`

- [ ] Isi email kamu.
- [ ] Format email belum benar.
- [ ] Isi password kamu.

## `components/auth/sign-up-form.tsx`

- [ ] Isi email kamu.
- [ ] Format email belum benar.

## `components/auth/verification-sent.tsx`

- [ ] Link verifikasi baru sudah dikirim. Cek kotak masuk dan folder spam.

## `components/dash/active-orders.tsx`

- [ ] Order terpilih sudah berstatus ${stageLabel}.
- [ ] ${res.updated} order dipindahkan ke ${stageLabel}.
- [ ] Cari kode order, nama, atau nomor WA…
- [ ] Cari order aktif
- [ ] Urutkan daftar order
- [ ] Filter tahap status order
- [ ] Tidak ada order yang cocok dengan “${query.trim()}”
- [ ] Tidak ada order di filter ini
- [ ] Lihat detail order ${o.code}
- [ ] Aksi lainnya untuk order ${o.code}
- [ ] Ubah status beberapa order sekaligus
- [ ] Status tujuan untuk order terpilih
- [ ] ${selected.length} order terpilih

## `components/dash/after-photo-manager.tsx`

- [ ] Pilih foto sesudah terlebih dahulu.

## `components/dash/branches-manager.tsx`

- [ ] ${branch.orderCount} order tercatat
- [ ] Cabang ini belum memiliki order dan akan dihapus dari daftar cabang toko.

## `components/dash/closed-orders.tsx`

- [ ] Cari kode order, nama, nomor WA, atau layanan…
- [ ] Cari order selesai
- [ ] Filter status akhir order
- [ ] Tidak ada order yang cocok
- [ ] Lihat detail order ${o.code}
- [ ] Order ${cashConfirm.code} senilai ${rupiah(cashConfirm.total)} akan dicatat sudah dibayar tunai di kasir.

## `components/dash/dash-shell.tsx`

- [ ] Pilih cabang aktif

## `components/dash/incoming-actions.tsx`

- [ ] Isi harga baru dalam rupiah.

## `components/dash/incoming-orders.tsx`

- [ ] Order ${o.code} diterima dan dipindahkan ke Order aktif.
- [ ] Lihat di Order aktif
- [ ] Tidak ada order yang menunggu
- [ ] Cari order masuk
- [ ] Tidak ada order masuk yang cocok dengan “${query.trim()}”
- [ ] Tidak ada order masuk di filter ini
- [ ] Isi harga baru dalam rupiah.
- [ ] Gagal menolak order.
- [ ] Terima dengan harga baru
- [ ] Contoh: jadwal pickup penuh atau sepatu tidak bisa dikerjakan

## `components/dash/loyalty-form.tsx`

- [ ] Teks badge slot ke-${m.stampNumber} wajib diisi (maks 12 karakter).
- [ ] Nama hadiah slot ke-${m.stampNumber} harus 2 sampai 80 karakter.
- [ ] Persentase diskon slot ke-${m.stampNumber} harus 1 sampai 100.
- [ ] Pilih layanan atau isi nilai hadiah di slot ke-${m.stampNumber}.
- [ ] Pilih warna stempel dan hadiah

## `components/dash/order-detail-drawer.tsx`

- [ ] Tutup detail order
- [ ] detail-pelanggan

## `components/dash/order-tabs.tsx`

- [ ] Jenis daftar order

## `components/dash/qr-scanner-panel.tsx`

- [ ] Kirim WA ke pelanggan

## `components/dash/service-form.tsx`

- [ ] Harga harus angka rupiah, maksimal 10 juta.
- [ ] Matikan kalau layanan sedang tidak tersedia.

## `components/dash/shop-photo-form.tsx`

- [ ] Suasana ruang tunggu toko

## `components/dash/staff-order-form.tsx`

- [ ] Isi nomor WA pelanggan yang valid, misal 0812 3456 7890.
- [ ] Isi nama pelanggan (2–100 karakter).
- [ ] pelanggan-heading
- [ ] Mencari pelanggan…
- [ ] Layanan berubah. Ketuk Pakai lagi untuk cek ulang.

## `components/dash/standee-form.tsx`

- [ ] Harga dan ongkir dikabari Janjiyan lewat WA sebelum standee dibuat.

## `components/dash/zone-form.tsx`

- [ ] Isi nama zona (2–60 karakter).
- [ ] Ongkir harus angka rupiah, 0 sampai 1 juta.
- [ ] Pakai nama yang pelanggan kenal, misal kecamatan atau jarak.
- [ ] Isi 0 kalau gratis.
- [ ] Bisa dipilih pelanggan

## `components/receipt/receipt-view.tsx`

- [ ] Pickup${order.pickupZoneName ?

## `components/shop/order-form.tsx`

- [ ] Pilih tanggal penjemputan yang tersedia.
- [ ] pilih-heading
- [ ] Layanan berubah. Ketuk Pakai lagi untuk cek ulang.

## `components/shop/payment-proof-form.tsx`

- [ ] Toko sedang memeriksa pembayaran kamu. Status akan berubah menjadi lunas setelah diverifikasi.
- [ ] Gagal mengirim bukti. Periksa koneksi internet lalu coba lagi.

## `components/shop/review-section.tsx`

- [ ] Pilih jumlah bintang dulu.

## `components/wa/wa-template-editor.tsx`

- [ ] Gaya "${preset.label}" diterapkan. Klik Simpan template untuk menyimpan.

## `components/wizard/hours-form.tsx`

- [ ] Simpan dan lanjut

## `components/wizard/maps-form.tsx`

- [ ] Simpan dan lanjut

## `components/wizard/qris-form.tsx`

- [ ] Upload atau tempel yang baru kalau mau mengganti.
- [ ] Foto QRIS statis toko
- [ ] Simpan dan lanjut

## `components/wizard/services-form.tsx`

- [ ] Simpan dan lanjut

## `components/wizard/shop-form.tsx`

- [ ] Untuk tombol &ldquo;Chat toko&rdquo; di halaman toko.

## `lib/auth.ts`

- [ ] Ada permintaan atur ulang password akun Janjiyan kamu.
- [ ] Tinggal satu langkah: pastikan email ini milik kamu.

## `lib/data/admin-alerts.ts`

- [ ] Gagal kirim email ke super-admin:

## `lib/data/audit.ts`

- [ ] Riwayat perubahan hanya untuk paket Pro
- [ ] : " order"}
- [ ] Hapus data pribadi pelanggan (UU PDP)
- [ ] ${m.orders} order tetap tercatat tanpa nama dan nomor

## `lib/data/auto-campaigns.ts`

- [ ] Hanya owner yang bisa mengatur kampanye otomatis
- [ ] Kampanye otomatis hanya untuk paket Pro

## `lib/data/billing.ts`

- [ ] Hanya owner yang bisa mengatur langganan
- [ ] Tagihan tidak ditemukan.

## `lib/data/branches.ts`

- [ ] Hanya owner yang bisa menambah cabang
- [ ] Hanya owner yang bisa menghapus cabang

## `lib/data/campaigns.ts`

- [ ] Hanya owner yang bisa membuat kampanye
- [ ] Kampanye hanya untuk paket Pro
- [ ] Antrean kampanye hanya untuk paket Pro

## `lib/data/customers.ts`

- [ ] Segmen dan tag pelanggan hanya untuk paket Pro
- [ ] Hanya owner yang bisa menghapus data pelanggan
- [ ] Pelanggan tidak valid.
- [ ] if(${waMessages.status} in ('queued','sending'), 'pelanggan dihapus', ${waMessages.lastError})
- [ ] Tag, catatan, dan tanggal lahir pelanggan hanya untuk paket Pro
- [ ] Tag pelanggan hanya untuk paket Pro

## `lib/data/expenses.ts`

- [ ] Hanya owner yang bisa mengelola pengeluaran
- [ ] Kategori tidak valid.
- [ ] Nominal tidak valid.
- [ ] Pengeluaran & laba hanya untuk paket Pro

## `lib/data/exports.ts`

- [ ] Hanya owner yang bisa mengekspor data
- [ ] Ekspor Excel hanya untuk paket Pro

## `lib/data/gallery.ts`

- [ ] Hanya owner yang bisa mengubah galeri

## `lib/data/loyalty.ts`

- [ ] Hanya owner yang bisa mengatur kartu stempel
- [ ] Kartu stempel hanya untuk paket Pro

## `lib/data/orders.ts`

- [ ] Label QR hanya untuk paket Pro
- [ ] Cabang toko tidak ditemukan.
- [ ] Scan label QR hanya untuk paket Pro

## `lib/data/payments.ts`

- [ ] || order.status ===
- [ ] Order tidak valid.

## `lib/data/plan.ts`

- [ ] Fitur ini hanya untuk paket Pro

## `lib/data/public-orders.ts`

- [ ] Sudah ada beberapa order dari nomor ini dalam sejam terakhir. Coba lagi nanti atau chat toko.

## `lib/data/reports.ts`

- [ ] Hanya owner yang bisa melihat laporan
- [ ] Laporan lengkap hanya untuk paket Pro

## `lib/data/reviews.ts`

- [ ] Hanya owner yang bisa mengelola ulasan
- [ ] Hanya owner yang bisa mengunduh QR ulasan

## `lib/data/scope.ts`

- [ ] Bukan anggota toko ini
- [ ] Hanya owner yang bisa mengakses fitur ini

## `lib/data/services.ts`

- [ ] Hanya owner yang bisa mengubah layanan

## `lib/data/shop-photos.ts`

- [ ] Hanya owner yang bisa mengubah foto toko

## `lib/data/shops.ts`

- [ ] Garansi, pengingat ambil, dan biaya simpan hanya untuk paket Pro

## `lib/data/staff.ts`

- [ ] Hanya owner yang bisa mengundang staf
- [ ] Hanya owner yang bisa membatalkan undangan
- [ ] Hanya owner yang bisa menghapus akses staf

## `lib/data/stages.ts`

- [ ] Hanya owner yang bisa mengubah tahap status

## `lib/data/standee.ts`

- [ ] Hanya owner yang bisa memesan standee
- [ ] Toko <strong>${escapeHtml(res.shop.name)}</strong> (${res.shop.slug}), cabang ${escapeHtml(res.branch.name)}, meminta <strong>${quantity}</strong> standee${res.freeQuantity ?
- [ ] Permintaan tidak ditemukan.

## `lib/data/vouchers.ts`

- [ ] Hanya owner yang bisa membuat voucher
- [ ] Voucher hanya untuk paket Pro
- [ ] Hanya owner yang bisa mengubah voucher
- [ ] Hanya owner yang bisa menghapus voucher

## `lib/data/wa-templates.ts`

- [ ] Template WA tidak valid.
- [ ] Hanya owner yang bisa mengubah template WA

## `lib/data/wa.ts`

- [ ] Jenis pesan WA "${kind}" dilarang lewat nomor Janjiyan. Promo dan kampanye harus lewat WA toko.
- [ ] shopId wajib diisi untuk pesan WA jenis "${input.kind}"

## `lib/data/warranty.ts`

- [ ] Garansi hanya untuk paket Pro

## `lib/data/zones.ts`

- [ ] Hanya owner yang bisa mengubah zona pickup

## `lib/email.ts`

- [ ] Link berlaku 1 jam. Kalau kamu tidak merasa meminta ini, abaikan email ini.
- [ ] untuk cabang <strong>${escape(branchName)}</strong>
- [ ] mengundang kamu bergabung sebagai staf di
- [ ] Sebagai staf, kamu bisa input order, ubah status sepatu, konfirmasi pembayaran, dan cetak nota atau label QR.
- [ ] Undangan berlaku 7 hari. Kalau kamu tidak merasa mengenal toko ini, abaikan email ini.

## `lib/services-rules.ts`

- [ ] Harga harus angka rupiah, maksimal 10 juta.

## `lib/uploads.ts`

- [ ] File harus berupa gambar (JPG, PNG, atau WebP).
- [ ] Gambar ini tidak bisa diperkecil. Coba foto lain.

## `lib/wa/owner-notices.ts`

- [ ] Format tidak valid. Kirim: daftar <kode toko> dari tombol di halaman Kabar WA dashboard.
- [ ] Kode toko tidak ditemukan atau sudah dipakai. Buka halaman Kabar WA di dashboard lalu tekan Buka WhatsApp lagi.