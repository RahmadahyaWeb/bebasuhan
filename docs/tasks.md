# Bebasuhan (dulu Janjiyan) MVP — Laravel for Rust Rewrite Task List

Source of truth: [PRD.md](../PRD.md) (sections 2 & 5.1) and [DESIGN.md](../DESIGN.md).
Every PRD feature is in scope for MVP. Simplify implementation where appropriate, never cut features.

## Stack & Conventions

- Backend: **Laravel for Rust (`laravel-rust 0.2`)** with `minijinja` and `database-mysql` features.
- Frontend: **MiniJinja** `.html` templates + **Tailwind CSS v4** (Vite Plus) + lightweight progressive-enhancement TypeScript where interactivity requires it (photo compression, QR camera scanner, before-after 9:16 canvas/share, lightbox swipe, live stamp preview).
- Database & Queue: **MySQL 26.10** (UTC session enforced), `database` queue/session/cache drivers, built-in Laravel Rust scheduler & jobs.
- Testing & Local Verification: All work is built and verified locally (`cargo test`, `cargo clippy --all-targets`, `npm run build`, `npm run check`, and local browser check). Production deployment happens only after all local tasks pass.

---

## Phase 1 — Foundation

- [x] **T1.01** Scaffold `janjiyan-rust` with Laravel CLI, configure Cargo features (`minijinja`, `database-mysql`), Vite Plus + Tailwind v4, MySQL local databases (`janjiyan_rust`, `janjiyan_rust_test`) with non-root app user and UTC session init. Check: `laravel migrate`, `cargo test`, `cargo clippy --all-targets`, `npm run build`, `npm run check` all pass.
- [x] **T1.02** Design tokens & base MiniJinja layouts/components (`DESIGN.md`): Bricolage Grotesque + Plus Jakarta Sans, black-and-white palette, per-shop `--brand` CSS variable, pill buttons, cards, form inputs, status badges, validation error/flash banners. Check: base components render cleanly in local browser at 375px & desktop.
- [x] **T1.03** Core multi-tenant tables & models: `shops` (slug, name, accent color, timezone, plan, profile fields), `branches`, `shop_members` (owner/staff role), plus Soklenn seed command/seeder. Check: migrations run cleanly on MySQL, Soklenn seed is idempotent.
- [x] **T1.04** Tenant scoping & authorization policies: shop-scoped query helpers + `#[policy]` checks + cross-tenant HTTP feature tests proving a user in Shop A receives `404` when reading or mutating Shop B records. Check: `cargo test` passes and fails if scope filter is removed.
- [x] **T1.05** Subdomain & host routing: `bebasuhan.com` (landing), `app.` (dashboard), `admin.` (super-admin), `{slug}.` (shop storefront & `/t/{token}` tracking), rejecting reserved slugs (`app`, `admin`, `www`, `api`, `t`, `r`), supporting local dev (`localhost:8000`, `www.localhost:8000`, `soklenn.localhost:8000`, and `*.nip.io`). Check: feature tests verify all 4 host modes and 404 on unknown slugs.
- [x] **T1.06** Email + password authentication (`laravel::auth`): register, login, logout, session cookie scoped to dashboard/admin, login rate limiting, password reset & email verification via Resend/log mailer. Check: feature tests cover register, login, logout, rate limit, and password reset mail (`mail::fake`).
- [x] **T1.07** Google OAuth social login (`laravel::auth::social`): redirect & callback, account linking by verified email, nullable password support. Env: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`. Check: feature tests pass with social fake / OAuth flow verified locally.
- [x] **T1.08** Onboarding wizard (steps 1–3): shop name + unique/valid slug + WCAG ≥ 4.5:1 accent color + first branch; opening hours per day + timezone; initial services or shoe-care sample import. Check: new owner completes steps 1–3 and `{slug}.localhost:8000` becomes live.
- [x] **T1.09** Onboarding wizard (steps 4–6): static QRIS (paste string or upload QR image decoded server-side with structure + CRC16 validation), Google Maps URL / Place ID extraction, and owner WA opt-in link (`wa.me/<janjiyan>?text=daftar <shop-code>`). Check: invalid QRIS rejected, valid Soklenn QRIS accepted, Place ID saved, opt-in WA link formatted accurately.

## Phase 2 — Storefront & Order Flow

- [x] **T2.01** Private image upload pipeline: image-only validation (≤ 5 MB), random filename, server-side resize & WebP compression (≤ 300 KB), stored in private `storage/app/uploads/` served via authorized/tokenized routes. Check: non-images and > 5 MB rejected, saved WebP ≤ 300 KB.
- [x] **T2.02** Services catalog CRUD (name, price, estimated days, optional photo, active toggle, display order) + before-after gallery CRUD + free shop photo gallery (`shop_photos`, max 24) + shop banner. Check: dashboard mutations reflect on `{slug}.` storefront; 25th shop photo rejected.
- [x] **T2.03** Pickup zones CRUD (zone name + fee) & customizable middle status stages (rename or toggle active). Check: zones appear on order form; disabled stages are hidden from status transitions.
- [x] **T2.04** Public storefront page (`{slug}.`): brand ribbon, hero banner, logo, description, services catalog, before-after gallery, shop photo grid with full-screen lightbox (click/keyboard/touch swipe), loyalty card preview (Pro), address + Google Maps embed, opening hours + live "Buka/Tutup sekarang" badge, WA chat button, social links, internal reviews. Check: renders cleanly at 375px & desktop, fast SSR HTML, Lighthouse Accessibility ≥ 90.
- [x] **T2.05** Order tables & domain rules: `customers`, `orders`, `order_items`, `order_status_logs`, `order_photos`; globally unique human code (`<PREFIX>-<6 safe chars>`) and ≥ 22-char `track_token`. Check: unit & DB tests verify code format, uniqueness, and token entropy.
- [x] **T2.06** Online customer order form: per-pair service selection & quantities with live subtotal, drop-off vs pickup (address, zone, date, time window), Indonesian WA phone normalization & validation, optional voucher code, server-side price/fee/discount recalculation, rate limiting (5/WA/hour, 30/IP/min). Check: tampered client prices ignored, pickup without address rejected, 6th order/hour rate-limited.
- [x] **T2.07** Dashboard incoming orders (`menunggu_konfirmasi` accept with optional price adjustment + reason, or reject), fast staff walk-in order entry (≤ 60s target: lookup/create customer, multi-pair items, condition notes, before photos, starts at `diterima`), and single + bulk status transitions. Check: feature tests cover all flows and bulk update of 3 orders.
- [x] **T2.08** Public order tracking link (`/t/{token}`): status timeline with timestamps in shop timezone, estimated completion, per-pair items with before/after photos, itemized receipt, masked customer privacy (first name & partial pickup address), chat shop button. Check: bare order code cannot access order data; masked fields verified.

## Phase 3 — Payments & Receipts

- [x] **T3.01** Dynamic QRIS generator (`qris-dinamis` logic in Rust: TLV parse, tag `01` → `12`, inject tag `54`, recompute CRC16-CCITT) + QR PNG/SVG rendering on `/t/{token}` while `belum_bayar`. Check: unit tests against real Soklenn static QRIS produce valid dynamic QRIS; hides once `lunas`.
- [x] **T3.02** Payment proof upload on `/t/{token}` (image ≤ 5 MB, rate-limited, moves payment status to `menunggu_verifikasi`) served only to authenticated shop owner/staff. Check: unauthenticated access to proof URL returns 401/403/404.
- [x] **T3.03** Payment verification queue (oldest first, expected amount clearly shown): mark `lunas`, reject proof with reason, or mark cash `lunas` without proof; plus `audit_logs` recording payment confirmation, price changes, shop cancellations, and settings changes. Check: all three paths + audit log entries verified by tests.
- [x] **T3.04** Printable / mobile-friendly receipt view & print stylesheet. Check: renders cleanly at 375px and print preview.

## Phase 4 — WhatsApp Automation & Dashboard Shell

- [x] **T4.01** `wa_messages`, `wa_optins`, `webhook_logs`, and `platform_settings` tables + Fonnte HTTP client service (`laravel::client`) with `client::fake()` tests. Env: `FONNTE_TOKEN`, `FONNTE_TOKEN_BACKUP`, `JANJIYAN_WA_NUMBER`. Check: unit & fake-HTTP tests verify outbound payload and error handling.
- [x] **T4.02** Native Laravel Rust WA queue worker & scheduler: randomized 5–15s pacing, configurable hourly/daily caps, max 3 retries, hard code-level block rejecting `promo` message types on Janjiyan's platform number. Check: direct job tests verify promo rejection, rate caps, and retry behavior.
- [x] **T4.03** Fonnte inbound webhook (`/api/webhooks/fonnte`): secret verification, idempotency by event ID, raw storage in `webhook_logs`. Env: `FONNTE_WEBHOOK_SECRET`. Check: invalid secret rejected; duplicate event processed once.
- [x] **T4.04** Owner WA notifications (C4): `daftar <shop-code>` opt-in registration + alerts for new online order, payment proof uploaded, warranty claim, Pro activated, and 7/1-day Pro expiry reminders. Check: feature tests verify opt-in binding and queued owner notices.
- [x] **T4.05** Customer WA opt-in (C1), automatic Pro status notifications (C2), keyword bot (C3: `cek <kode>`, `harga`, `jam`, `toko`, `STOP`, `MULAI`, fallback help, strict phone matching for order details, 10 `cek`/hour rate limit), and manual `wa.me` buttons for Free shops (C5). Check: tests cover every command, cross-phone privacy, Free-shop gating, and opt-in rules.
- [x] **T4.06** Fonnte device health check scheduled job + super-admin failover alert (email + WA) + switch to backup number (reply-only & re-opt-in only). Check: simulated disconnect triggers one-shot alert on state transition and routes new opt-in links to backup number.
- [x] **T4.07** Dashboard app shell: desktop sidebar, mobile 5-slot bottom nav (`Beranda`, `Order`, `+ Order`, `Bayar`, `Lainnya`) + bottom sheet, quick order tabs (active/incoming/closed), and action-focused Home summary. Check: verified in local browser at 375px & desktop with zero horizontal overflow.

## Phase 5 — Pro Operations

- [x] **T5.01** Staff invitations via email + strict role authorization (staff can manage orders, statuses, payments, QR labels; denied access to revenue/profit reports, expenses, shop settings, and billing) + activity history feed. Check: staff requests to restricted routes return 403.
- [x] **T5.02** Per-item QR labels (58 mm thermal & A4 sticker PDF/print formats) + mobile camera QR scanner in dashboard linking straight to item status update. Check: PDF generation tests pass and scanner flow navigates to target item.
- [x] **T5.03** After photos per item (Free max 3 photos/order, Pro unlimited) with share-consent toggle + 9:16 before-after share card generator (Web Share API + download fallback). Check: 4th photo on Free shop rejected; 9:16 card renders cleanly.
- [x] **T5.04** Warranty period & claims (reason + optional photo → Rp0 linked warranty order + owner WA notice) + one-click "Cuci lagi" reorder prefilling online order form. Check: expired warranty claim rejected; reorder prefill verified.
- [x] **T5.05** Scheduled pickup reminders (max 2 notices after configurable days in `siap_diambil`) + automatic daily storage fee calculation reflected in order bill & `/t/{token}`. Check: time-travel tests (`app.travel(...)`) verify reminder count cap and storage fee math.
- [x] **T5.06** Multi-branch management (Pro): create/switch branches, branch-scoped orders/staff/expenses/quotas, combined & per-branch views. Check: Branch A orders do not leak into Branch B filter.

## Phase 6 — CRM, Loyalty & Reports

- [x] **T6.01** Customer directory & order history + UU PDP customer deletion (anonymizes customer name/phone while preserving order & revenue aggregates, logged in `audit_logs`). Check: deletion removes PII while keeping report totals intact.
- [x] **T6.02** Automatic customer segments (`baru`, `langganan`, `VIP`, `tidur`) + manual tags & notes. Check: unit & DB tests verify every segment rule.
- [x] **T6.03** Vouchers (Pro): percentage/fixed amount, minimum spend, total & per-customer usage limits, expiry window, optional segment restriction, server-side validation on online & staff orders. Check: expired/over-limit/ineligible vouchers rejected.
- [x] **T6.04** Manual & automated CRM campaign queues (Pro): target by segment/tag, message template variables (`{nama}`, `{voucher}`, `{link_toko}`), per-recipient `wa.me` send tracking, opt-out promo flag, and scheduled auto-campaigns (repeat wash reminder, win-back, birthday). Check: opted-out customers excluded; time-travel tests verify auto-campaign generation.
- [x] **T6.05** Customizable multi-milestone loyalty stamp card (Pro): per-pair or per-order earning on `selesai` + `lunas`, 2–30 slots, multiple milestone rewards (% discount, Rp discount, free service) auto-issuing personal vouchers, full-card reset modes (carry-over, reset-to-zero, manual pause), visual customization + live preview in `/loyalti`, promo card on storefront, real progress card on `/t/{token}`. Check: tests verify multi-milestone rewards and all 3 reset modes; browser verified at 375px & desktop.
- [x] **T6.06** Internal reviews on `/t/{token}` (1 per completed order, rate-limited, hideable by shop, never editable) + Google Maps review button shown unconditionally for ALL ratings (no review gating, no incentives) + printable Google Maps review QR frame (PDF A5/A6 & PNG). Check: 1-star review still displays Google Maps button; PDF/PNG exports valid.
- [x] **T6.07** Expenses CRUD (category, amount, date, branch) + Revenue & net profit reports (Pro: daily/monthly revenue by paid date, order/pair counts, top services, unpaid list, per-branch breakdown, net profit; Free: today's summary only) + Excel (`.xlsx`) export via `rust_xlsxwriter` for orders, customers, and expenses. Check: report math verified against fixtures; `.xlsx` bytes valid.

## Phase 7 — Monetization, Super-Admin, Landing & Deployment Prep

- [x] **T7.01** Free vs Pro plan gating at server level + atomic `usage_counters` 30-order/branch/month quota (refunded on `batal`/`ditolak`, dashboard warning at 24/30, storefront order form replaced by WA button at 30/30) + "Dibuat dengan Janjiyan" badge on Free shops. Check: 31st order rejected, cancellation restores quota, badge hidden on Pro.
- [x] **T7.02** Pro subscription billing: monthly (Rp129.000/branch) & yearly (Rp1.290.000/branch) server-side calculation, Janjiyan dynamic QRIS + bank transfer fallback, proof upload notifying super-admin (email + WA), 3-day automatic invoice expiry. Check: server pricing & expiry verified with time travel.
- [x] **T7.03** Super-admin panel (`admin.`): shop list & status, suspend/reactivate shop, pending subscription invoice queue (approve extending Pro window / reject with reason), manual Pro grant/extend/revoke with reason, standee request queue, Fonnte health & webhook log viewer, all recorded in `audit_logs`. Check: non-admin access denied; activation extends Pro expiry accurately.
- [x] **T7.04** Scheduled Pro expiry downgrade (reverts to Free without deleting data) + 7-day & 1-day expiry notices. Check: time-travel tests verify notices and downgrade behavior.
- [x] **T7.05** Public landing page (`bebasuhan.com`), `/harga`, and `/privasi` (UU PDP privacy policy linked from landing, storefront, and tracking pages) aligned with `docs/landing-copy.md` and `DESIGN.md`. Check: verified in local browser at 375px & desktop; Lighthouse mobile Accessibility ≥ 90.
- [x] **T7.06** Full local end-to-end verification (Soklenn seed + customer order + QRIS + tracking + WA bot + staff flow + reports + super-admin) + Docker-free VPS deploy setup: Linux x86_64 release binary (`deploy/build.sh`, cross-compiled via cargo-zigbuild or built on the VPS) + systemd units for web, queue worker and scheduler (`deploy/systemd/`) + Caddy wildcard SSL via Cloudflare DNS-01 (`deploy/Caddyfile`) + native MySQL on localhost + daily backup (`deploy/backup.sh`) + `docs/deploy.md` runbook. Check: full `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, `npm run build`, `npm run check`, every E2E step passes, Linux release build succeeds (or the reason it cannot is documented), and every script passes `bash -n`.
