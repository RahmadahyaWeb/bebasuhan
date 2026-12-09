// Progressive enhancement for Phase 5 dashboard & track-page features.

const WA_PRESETS: Record<string, Record<string, string>> = {
    santai: {
        diterima:
            'Halo {nama}, selamat {salam_waktu}!\nOrder kamu di *{toko}* sudah kami terima ya.\n\nKode: *{kode}*\nLayanan: {layanan}\nTotal: *{total}* ({status_bayar})\nEstimasi selesai: {estimasi}\n\nCek progres atau bayar QRIS di sini:\n{link_lacak}',
        lunas: 'Halo {nama}, terima kasih ya!\nPembayaran untuk order *{kode}* di *{toko}* sudah kami terima (*Lunas*).\n\nLayanan: {layanan}\nTotal dibayar: *{total}*\n\nPantau progres sepatumu di sini:\n{link_lacak}',
        siap_diambil:
            'Halo {nama}, kabar baik!\nSepatu kamu untuk order *{kode}* di *{toko}* sudah *siap diambil*.\n\nLayanan: {layanan}\nTotal: *{total}* ({status_bayar})\n\nLihat nota dan detailnya di sini:\n{link_lacak}',
        diantar:
            'Halo {nama}, selamat {salam_waktu}!\nSepatu untuk order *{kode}* dari *{toko}* lagi dalam perjalanan diantar ke tempatmu.\n\nLayanan: {layanan}\nTotal: *{total}* ({status_bayar})\n\nDetail order:\n{link_lacak}',
        selesai:
            'Halo {nama}, order *{kode}* di *{toko}* sudah *selesai*!\nTerima kasih sudah percaya cuci sepatu di tempat kami.\n\nKalau berkenan, yuk tulis ulasan singkat atau cek notanya di sini:\n{link_lacak}',
        hadiah_voucher:
            'Halo {nama}, ada kabar seru dari *{toko}*!\nKartu stempelmu dapat hadiah *{hadiah}*.\n\nKode voucher: *{kode_voucher}*\nBerlaku sampai {berlaku_sampai}. Masukkan kodenya di kolom voucher waktu order berikutnya ya.\n\nCek kartu stempelmu di sini:\n{link_kartu}',
    },
    hangat: {
        diterima:
            'Halo {nama}, selamat {salam_waktu}! 👋\nSepatu kamu di *{toko}* sudah kami terima dan siap dirawat ✨\n\n🧾 Kode: *{kode}*\n👟 Layanan: {layanan}\n💳 Total: *{total}* ({status_bayar})\n📅 Estimasi selesai: {estimasi}\n\nPantau progres & bayar QRIS di sini ya:\n{link_lacak}',
        lunas: 'Terima kasih, {nama}! 🙏\nPembayaran order *{kode}* di *{toko}* sudah *Lunas* ✅\n\n👟 Layanan: {layanan}\n💳 Total dibayar: *{total}*\n\nCek nota dan progres pengerjaan:\n{link_lacak}',
        siap_diambil:
            'Yeay! Sepatu kamu sudah bersih & *siap diambil*, {nama} ✨👟\n\n🧾 Order: *{kode}* ({toko})\n🧼 Layanan: {layanan}\n💳 Total: *{total}* ({status_bayar})\n\nDetail order & nota:\n{link_lacak}',
        diantar:
            'Halo {nama}, kurir kami sedang meluncur mengantar sepatumu! 🚚👟\n\n🧾 Order: *{kode}* ({toko})\n🧼 Layanan: {layanan}\n💳 Total: *{total}* ({status_bayar})\n\nDetail order:\n{link_lacak}',
        selesai:
            'Order *{kode}* di *{toko}* sudah selesai! 🎉\nTerima kasih banyak sudah mencuci sepatu bersama kami 🙏\n\nBantu kami jadi lebih baik dengan ulasan singkatmu di sini ya:\n{link_lacak}',
        hadiah_voucher:
            'Selamat, {nama}! 🎉\nKartu stempelmu di *{toko}* dapat hadiah *{hadiah}* 🎁\n\n🏷️ Kode voucher: *{kode_voucher}*\n📅 Berlaku sampai {berlaku_sampai}\n\nMasukkan kodenya di kolom voucher waktu order berikutnya ya 👟✨\nKartu stempelmu:\n{link_kartu}',
    },
    profesional: {
        diterima:
            'Selamat {salam_waktu}, {nama_lengkap}.\nOrder *{kode}* di *{toko}* telah diterima.\n• Layanan: {layanan}\n• Total: {total} ({status_bayar})\n• Estimasi selesai: {estimasi}\nDetail & QRIS: {link_lacak}',
        lunas: 'Selamat {salam_waktu}, {nama_lengkap}.\nPembayaran order *{kode}* di *{toko}* telah *Lunas* ({total}).\nLayanan: {layanan}\nNota & progres: {link_lacak}',
        siap_diambil:
            'Selamat {salam_waktu}, {nama_lengkap}.\nSepatu untuk order *{kode}* di *{toko}* sudah *Siap Diambil*.\n• Layanan: {layanan}\n• Total: {total} ({status_bayar})\nNota & jam buka: {link_lacak}',
        diantar:
            'Selamat {salam_waktu}, {nama_lengkap}.\nSepatu untuk order *{kode}* dari *{toko}* sedang dalam proses pengantaran.\n• Layanan: {layanan}\n• Total: {total} ({status_bayar})\nDetail: {link_lacak}',
        selesai: 'Order *{kode}* di *{toko}* telah *Selesai*. Terima kasih.\nNota & ulasan: {link_lacak}',
        hadiah_voucher:
            'Halo {nama_lengkap}.\nHadiah kartu stempel *{toko}*: *{hadiah}*.\n• Kode voucher: *{kode_voucher}*\n• Berlaku sampai: {berlaku_sampai}\nGunakan kode saat order berikutnya. Kartu stempel: {link_kartu}',
    },
};

function initCopyButtons(): void {
    document.querySelectorAll<HTMLButtonElement>('[data-copy]').forEach((btn) => {
        btn.addEventListener('click', async () => {
            try {
                await navigator.clipboard.writeText(btn.dataset.copy ?? '');
                const label = btn.textContent;
                btn.textContent = 'Tersalin';
                window.setTimeout(() => (btn.textContent = label), 2000);
            } catch {
                // Clipboard unavailable outside secure contexts; the link stays selectable.
            }
        });
    });
}

function initConfirmForms(): void {
    const dialog = document.querySelector<HTMLDialogElement>('[data-confirm-dialog]');
    const okBtn = dialog?.querySelector<HTMLButtonElement>('[data-confirm-ok]');
    let pending: { form: HTMLFormElement; submitter: HTMLElement | null } | null = null;
    dialog?.addEventListener('click', (ev) => {
        if (ev.target === dialog || (ev.target as HTMLElement).closest('[data-dialog-close]')) dialog.close();
    });
    okBtn?.addEventListener('click', () => {
        dialog?.close();
        if (!pending) return;
        pending.form.dataset.confirmed = '';
        pending.form.requestSubmit(pending.submitter);
    });

    document.querySelectorAll<HTMLFormElement>('form[data-confirm]').forEach((form) => {
        form.addEventListener('submit', (ev) => {
            if (form.dataset.confirmed !== undefined) {
                delete form.dataset.confirmed;
                return;
            }
            ev.preventDefault();
            // "Title? Description" in one attribute, or data-confirm-body for the description.
            const text = form.dataset.confirm ?? 'Lanjutkan?';
            const split = text.indexOf('? ');
            const title = split >= 0 && !form.dataset.confirmBody ? text.slice(0, split + 1) : text;
            const body = form.dataset.confirmBody ?? (split >= 0 ? text.slice(split + 2) : '');
            const submitter = ev.submitter instanceof HTMLElement ? ev.submitter : null;
            if (!dialog || !okBtn) {
                if (window.confirm(text)) {
                    form.dataset.confirmed = '';
                    form.requestSubmit(submitter);
                }
                return;
            }
            pending = { form, submitter };
            dialog.querySelector('[data-confirm-title]')!.textContent = title;
            const desc = dialog.querySelector<HTMLElement>('[data-confirm-desc]')!;
            desc.textContent = body;
            desc.hidden = !body;
            okBtn.textContent = form.dataset.confirmLabel ?? submitter?.textContent?.trim() ?? 'Hapus';
            dialog.showModal();
        });
    });
    document
        .querySelectorAll<HTMLSelectElement | HTMLInputElement>('select[data-autosubmit], input[data-autosubmit-check]')
        .forEach((field) => field.addEventListener('change', () => field.form?.requestSubmit()));
}

function escapeHtml(text: string): string {
    return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

// Same token order as the WA preview bubble: URLs first so underscores inside links stay literal.
function formatWaPreview(text: string): string {
    return escapeHtml(text).replace(
        /(https?:\/\/[^\s]+|\*[^*\n]+\*|~[^~\n]+~|(?<![\w])_[^_\n]+_(?![\w]))/g,
        (token) => {
            if (/^https?:/.test(token)) return `<span class="underline underline-offset-2 break-all">${token}</span>`;
            const inner = token.slice(1, -1);
            if (token.startsWith('*')) return `<strong class="font-semibold">${inner}</strong>`;
            if (token.startsWith('_')) return `<em>${inner}</em>`;
            return `<del class="text-muted-foreground">${inner}</del>`;
        },
    );
}

function initWaTemplateEditor(): void {
    const form = document.querySelector<HTMLFormElement>('[data-wa-template-editor]');
    if (!form) return;
    const sample = JSON.parse(form.dataset.sample ?? '{}') as Record<string, string>;
    const maxLen = Number(form.dataset.maxLen ?? 1000);
    const footer = form.dataset.footer ?? '';
    const sections = Array.from(form.querySelectorAll<HTMLElement>('[data-wa-event]'));
    const resetAll = form.querySelector<HTMLButtonElement>('[data-wa-reset-all]');

    const refresh = (section: HTMLElement) => {
        const area = section.querySelector<HTMLTextAreaElement>('[data-wa-textarea]')!;
        const event = section.dataset.waEvent ?? '';
        const isCustom =
            area.value.replace(/\r\n/g, '\n').trim() !== (section.dataset.default ?? '').trim() &&
            area.value.trim() !== '';
        const badge = section.querySelector<HTMLElement>('[data-wa-badge]');
        if (badge) {
            badge.textContent = isCustom ? 'Diubah' : 'Bawaan';
            badge.className = `inline-flex h-6 items-center rounded-full px-2.5 text-[13px] font-medium ${isCustom ? 'bg-foreground text-background' : 'border border-border bg-muted text-muted-foreground'}`;
        }
        const reset = section.querySelector<HTMLElement>('[data-wa-reset]');
        reset?.classList.toggle('hidden', !isCustom);
        reset?.classList.toggle('inline-flex', isCustom);
        const count = section.querySelector<HTMLElement>('[data-wa-count]');
        if (count) count.textContent = `${area.value.trim().length}/${maxLen}`;
        const source = area.value.trim() || section.dataset.default || '';
        let text = source;
        for (const [key, val] of Object.entries(sample)) {
            const value = key === '{status_bayar}' && event === 'lunas' ? sample['{status_bayar_lunas}'] : val;
            text = text.split(key).join(value);
        }
        text = text
            .replace(/[ \t]+\n/g, '\n')
            .replace(/\n{3,}/g, '\n\n')
            .trim();
        if (footer) text = `${text}\n${footer}`;
        const preview = section.querySelector<HTMLElement>('[data-wa-preview]');
        if (preview) preview.innerHTML = formatWaPreview(text);
        return isCustom;
    };
    const refreshAll = () => {
        const any = sections.map(refresh).some(Boolean);
        resetAll?.classList.toggle('hidden', !any);
        resetAll?.classList.toggle('inline-flex', any);
    };

    sections.forEach((section) => {
        const area = section.querySelector<HTMLTextAreaElement>('[data-wa-textarea]')!;
        const insert = (text: string, spacer: boolean) => {
            const start = area.selectionStart ?? area.value.length;
            const end = area.selectionEnd ?? area.value.length;
            const before = area.value.slice(0, start);
            const sep = spacer && before && !/\s$/.test(before) ? ' ' : '';
            area.value = `${before}${sep}${text}${area.value.slice(end)}`;
            const cursor = start + sep.length + text.length;
            area.focus();
            area.setSelectionRange(cursor, cursor);
            refreshAll();
        };
        area.addEventListener('input', refreshAll);
        section
            .querySelectorAll<HTMLButtonElement>('[data-wa-insert]')
            .forEach((btn) =>
                btn.addEventListener('click', () =>
                    insert(btn.dataset.waInsert ?? '', btn.hasAttribute('data-wa-spacer')),
                ),
            );
        section.querySelectorAll<HTMLButtonElement>('[data-wa-wrap]').forEach((btn) =>
            btn.addEventListener('click', () => {
                const marker = btn.dataset.waWrap ?? '*';
                const start = area.selectionStart ?? area.value.length;
                const end = area.selectionEnd ?? area.value.length;
                const selected = area.value.slice(start, end);
                const inner = selected || 'teks';
                area.value = `${area.value.slice(0, start)}${marker}${inner}${marker}${area.value.slice(end)}`;
                area.focus();
                if (selected) area.setSelectionRange(start + inner.length + 2, start + inner.length + 2);
                else area.setSelectionRange(start + 1, start + 1 + inner.length);
                refreshAll();
            }),
        );
        section.querySelector('[data-wa-reset]')?.addEventListener('click', () => {
            area.value = section.dataset.default ?? '';
            refreshAll();
        });
    });

    form.querySelectorAll<HTMLButtonElement>('[data-wa-preset]').forEach((btn) =>
        btn.addEventListener('click', () => {
            const preset = WA_PRESETS[btn.dataset.waPreset ?? ''] ?? {};
            sections.forEach((section) => {
                const area = section.querySelector<HTMLTextAreaElement>('[data-wa-textarea]')!;
                const tpl = preset[section.dataset.waEvent ?? ''];
                if (tpl) area.value = tpl;
            });
            refreshAll();
        }),
    );
    resetAll?.addEventListener('click', () => {
        sections.forEach((section) => {
            section.querySelector<HTMLTextAreaElement>('[data-wa-textarea]')!.value = section.dataset.default ?? '';
        });
        refreshAll();
    });
    refreshAll();
}

function initLabelView(): void {
    const root = document.querySelector<HTMLElement>('[data-label-view]');
    if (!root) return;
    const pdf = root.querySelector<HTMLAnchorElement>('[data-label-pdf]');
    root.querySelectorAll<HTMLButtonElement>('[data-label-format]').forEach((tab) =>
        tab.addEventListener('click', () => {
            const format = tab.dataset.labelFormat ?? 'thermal58';
            root.querySelectorAll<HTMLButtonElement>('[data-label-format]').forEach((t) => {
                const on = t === tab;
                t.setAttribute('aria-selected', String(on));
                t.classList.toggle('text-muted-foreground', !on);
            });
            root.querySelectorAll<HTMLElement>('[data-label-pane]').forEach((pane) => {
                pane.hidden = pane.dataset.labelPane !== format;
            });
            if (pdf) pdf.href = pdf.href.replace(/format=[a-z0-9]+/, `format=${format}`);
        }),
    );
}

type BarcodeDetectorLike = { detect: (source: HTMLVideoElement) => Promise<{ rawValue?: string }[]> };
type BarcodeDetectorCtor = new (opts?: { formats?: string[] }) => BarcodeDetectorLike;

const ORDER_CODE = /^[A-Z]{2,5}-[A-Z0-9]{6}$/;

// Mirrors src/support/qr_label.rs so a bad scan is caught before a round trip.
export function parseItemQrPayload(raw: string): string | null {
    const trimmed = raw.trim();
    if (!trimmed) return null;
    let candidate = trimmed;
    if (/^https?:\/\//i.test(trimmed) || trimmed.startsWith('/')) {
        try {
            const url = new URL(trimmed, 'http://localhost');
            const param = url.searchParams.get('code') ?? url.searchParams.get('item');
            if (!param) return null;
            candidate = param.trim();
        } catch {
            return null;
        }
    }
    const normalized = candidate.toUpperCase().replace(/\s+/g, '');
    const withPair = normalized.match(/^([A-Z]{2,5}-[A-Z0-9]{6})[-#](\d{1,3})$/);
    if (withPair) return Number(withPair[2]) >= 1 ? `${withPair[1]}-${Number(withPair[2])}` : null;
    return ORDER_CODE.test(normalized) ? normalized : null;
}

function initQrScanner(): void {
    const root = document.querySelector<HTMLElement>('[data-qr-scanner]');
    if (!root) return;
    const startBtn = root.querySelector<HTMLButtonElement>('[data-qr-start]')!;
    const stopBtn = root.querySelector<HTMLButtonElement>('[data-qr-stop]')!;
    const viewport = root.querySelector<HTMLElement>('[data-qr-viewport]')!;
    const video = root.querySelector<HTMLVideoElement>('[data-qr-video]')!;
    const canvas = root.querySelector<HTMLCanvasElement>('[data-qr-canvas]')!;
    const cameraError = root.querySelector<HTMLElement>('[data-qr-camera-error]')!;
    const scanError = root.querySelector<HTMLElement>('[data-qr-scan-error]')!;
    const form = root.querySelector<HTMLFormElement>('[data-qr-form]')!;
    const input = form.querySelector<HTMLInputElement>('input[name="code"]')!;
    let stream: MediaStream | null = null;
    let timer: number | null = null;

    const showError = (el: HTMLElement, msg: string | null) => {
        el.textContent = msg ?? '';
        el.hidden = !msg;
    };
    const stop = () => {
        if (timer !== null) window.clearInterval(timer);
        timer = null;
        stream?.getTracks().forEach((t) => t.stop());
        stream = null;
        video.srcObject = null;
        viewport.hidden = true;
        startBtn.hidden = false;
        stopBtn.hidden = true;
    };
    const open = (raw: string): boolean => {
        const code = parseItemQrPayload(raw);
        if (!code) {
            showError(scanError, 'QR atau kode tidak dikenali. Gunakan format seperti SKL-7Q4M2X-1.');
            return false;
        }
        stop();
        window.location.assign(`/scan?code=${encodeURIComponent(code)}`);
        return true;
    };

    form.addEventListener('submit', (ev) => {
        ev.preventDefault();
        open(input.value);
    });
    stopBtn.addEventListener('click', stop);
    window.addEventListener('pagehide', stop);
    startBtn.addEventListener('click', async () => {
        showError(cameraError, null);
        showError(scanError, null);
        if (!navigator.mediaDevices?.getUserMedia) {
            showError(
                cameraError,
                'Kamera tidak tersedia di browser ini (atau butuh koneksi HTTPS di HP). Masukkan kode label secara manual di bawah.',
            );
            return;
        }
        try {
            stream = await navigator.mediaDevices.getUserMedia({
                video: { facingMode: { ideal: 'environment' } },
                audio: false,
            });
        } catch {
            stop();
            showError(
                cameraError,
                'Izin kamera ditolak atau kamera tidak ditemukan. Kamu tetap bisa mengetik kode label di kolom manual.',
            );
            return;
        }
        viewport.hidden = false;
        startBtn.hidden = true;
        stopBtn.hidden = false;
        video.srcObject = stream;
        void video.play();

        const Detector = (window as unknown as { BarcodeDetector?: BarcodeDetectorCtor }).BarcodeDetector;
        const detector = Detector ? new Detector({ formats: ['qr_code'] }) : null;
        const jsQR = detector ? null : (await import('jsqr')).default;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });

        timer = window.setInterval(async () => {
            if (video.readyState < 2 || video.videoWidth === 0) return;
            if (detector) {
                try {
                    const found = (await detector.detect(video)).find((b) => b.rawValue)?.rawValue;
                    if (found) open(found);
                } catch {
                    // Some engines expose BarcodeDetector without QR support; the manual field still works.
                }
                return;
            }
            if (!jsQR || !ctx) return;
            const w = Math.min(video.videoWidth, 640);
            const h = Math.round((video.videoHeight / video.videoWidth) * w);
            canvas.width = w;
            canvas.height = h;
            ctx.drawImage(video, 0, 0, w, h);
            const decoded = jsQR(ctx.getImageData(0, 0, w, h).data, w, h, { inversionAttempts: 'dontInvert' });
            if (decoded?.data) open(decoded.data);
        }, 220);
    });
}

const CARD_WIDTH = 1080;
const CARD_HEIGHT = 1920;

// object-fit: cover crop, same math as the Next.js card.
export function computeCoverCrop(sw: number, sh: number, dw: number, dh: number) {
    if (sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0) return { sx: 0, sy: 0, sw: Math.max(1, sw), sh: Math.max(1, sh) };
    const dstRatio = dw / dh;
    if (sw / sh > dstRatio) {
        const w = sh * dstRatio;
        return { sx: (sw - w) / 2, sy: 0, sw: w, sh };
    }
    const h = sw / dstRatio;
    return { sx: 0, sy: (sh - h) / 2, sw, sh: h };
}

function loadImage(src: string): Promise<HTMLImageElement> {
    return new Promise((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve(img);
        img.onerror = () => reject(new Error('Gagal memuat foto.'));
        img.src = src;
    });
}

function drawPill(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, bg: string, fg: string): void {
    ctx.font = '600 30px system-ui, -apple-system, sans-serif';
    const w = Math.ceil(ctx.measureText(text).width) + 56;
    ctx.fillStyle = bg;
    ctx.beginPath();
    ctx.roundRect(x, y, w, 56, 999);
    ctx.fill();
    ctx.fillStyle = fg;
    ctx.textBaseline = 'middle';
    ctx.fillText(text, x + 28, y + 29);
}

async function renderBeforeAfterPng(o: {
    before: string;
    after: string;
    shopName: string;
    shopLink: string;
    accent: string;
    service: string;
}): Promise<Blob> {
    const [beforeImg, afterImg] = await Promise.all([loadImage(o.before), loadImage(o.after)]);
    const canvas = document.createElement('canvas');
    canvas.width = CARD_WIDTH;
    canvas.height = CARD_HEIGHT;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas tidak tersedia di browser ini.');
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, CARD_WIDTH, CARD_HEIGHT);
    ctx.strokeStyle = '#e0e0e0';
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.roundRect(36, 36, CARD_WIDTH - 72, CARD_HEIGHT - 72, 44);
    ctx.stroke();

    const pad = 72;
    ctx.fillStyle = '#141414';
    ctx.textBaseline = 'top';
    ctx.font = '700 54px system-ui, -apple-system, sans-serif';
    ctx.fillText(o.shopName.slice(0, 28), pad, 88);
    ctx.fillStyle = '#636363';
    ctx.font = '500 32px system-ui, -apple-system, sans-serif';
    ctx.fillText(o.service.slice(0, 42), pad, 160);
    ctx.fillStyle = o.accent;
    ctx.beginPath();
    ctx.roundRect(pad, 214, 96, 8, 999);
    ctx.fill();

    const frameW = CARD_WIDTH - pad * 2;
    const frameH = 690;
    const frames = [
        { img: beforeImg, y: 264, label: 'Sebelum', bg: 'rgba(255,255,255,0.95)', fg: '#141414' },
        { img: afterImg, y: 984, label: 'Sesudah', bg: o.accent, fg: '#ffffff' },
    ];
    for (const f of frames) {
        const c = computeCoverCrop(f.img.naturalWidth, f.img.naturalHeight, frameW, frameH);
        ctx.save();
        ctx.beginPath();
        ctx.roundRect(pad, f.y, frameW, frameH, 32);
        ctx.clip();
        ctx.drawImage(f.img, c.sx, c.sy, c.sw, c.sh, pad, f.y, frameW, frameH);
        ctx.restore();
        ctx.strokeStyle = '#e0e0e0';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.roundRect(pad, f.y, frameW, frameH, 32);
        ctx.stroke();
        drawPill(ctx, f.label, pad + 24, f.y + 24, f.bg, f.fg);
    }

    ctx.fillStyle = '#636363';
    ctx.textBaseline = 'top';
    ctx.font = '500 28px system-ui, -apple-system, sans-serif';
    ctx.fillText('Pesan & lihat katalog di', pad, 1726);
    ctx.fillStyle = '#141414';
    ctx.font = '700 36px system-ui, -apple-system, sans-serif';
    ctx.fillText(o.shopLink, pad, 1768);

    return new Promise((resolve, reject) =>
        canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Gagal membuat gambar PNG.'))), 'image/png'),
    );
}

function initShareCards(): void {
    const dialog = document.querySelector<HTMLDialogElement>('[data-share-dialog]');
    if (!dialog) return;
    const q = <T extends HTMLElement>(sel: string) => dialog.querySelector<T>(sel)!;
    const loading = q<HTMLElement>('[data-share-loading]');
    const errorEl = q<HTMLElement>('[data-share-error]');
    const preview = q<HTMLImageElement>('[data-share-preview]');
    const notice = q<HTMLElement>('[data-share-notice]');
    const shareBtn = q<HTMLButtonElement>('[data-share-now]');
    const downloadBtn = q<HTMLButtonElement>('[data-share-download]');
    const { shopName = '', shopLink = '', accent = '#141414' } = dialog.dataset;
    let current: { blob: Blob; url: string; filename: string } | null = null;

    const say = (msg: string | null) => {
        notice.textContent = msg ?? '';
        notice.hidden = !msg;
    };
    const download = () => {
        if (!current) return;
        const a = document.createElement('a');
        a.href = current.url;
        a.download = current.filename;
        document.body.append(a);
        a.click();
        a.remove();
    };

    document.querySelectorAll<HTMLButtonElement>('[data-share-card]').forEach((btn) =>
        btn.addEventListener('click', async () => {
            if (current) URL.revokeObjectURL(current.url);
            current = null;
            loading.hidden = false;
            preview.hidden = true;
            errorEl.hidden = true;
            downloadBtn.hidden = true;
            shareBtn.disabled = true;
            say(null);
            dialog.showModal();
            try {
                const blob = await renderBeforeAfterPng({
                    before: btn.dataset.before ?? '',
                    after: btn.dataset.after ?? '',
                    service: btn.dataset.service ?? '',
                    shopName,
                    shopLink,
                    accent,
                });
                current = { blob, url: URL.createObjectURL(blob), filename: btn.dataset.filename ?? 'hasil.png' };
                preview.src = current.url;
                preview.hidden = false;
                downloadBtn.hidden = false;
                shareBtn.disabled = false;
            } catch (err) {
                errorEl.textContent = err instanceof Error ? err.message : 'Gagal menyiapkan gambar.';
                errorEl.hidden = false;
            } finally {
                loading.hidden = true;
            }
        }),
    );
    q<HTMLButtonElement>('[data-share-close]').addEventListener('click', () => dialog.close());
    downloadBtn.addEventListener('click', () => {
        download();
        say('Gambar PNG diunduh.');
    });
    shareBtn.addEventListener('click', async () => {
        if (!current) return;
        say(null);
        const file = new File([current.blob], current.filename, { type: 'image/png' });
        if (navigator.canShare?.({ files: [file] })) {
            try {
                await navigator.share({
                    files: [file],
                    title: `Hasil cuci di ${shopName}`,
                    text: `Hasil cuci sepatu di ${shopName} (${shopLink})`,
                });
                say('Gambar dibagikan.');
                return;
            } catch (err) {
                if (err instanceof DOMException && err.name === 'AbortError') return;
            }
        }
        download();
        say('Gambar 9:16 diunduh. Siap diunggah ke IG Story atau status WA.');
    });
}

// "Kirim via WA" posts into a new tab (server records the tap, then redirects that tab to wa.me); drop the card here.
function initCampaignQueue(): void {
    document.querySelectorAll<HTMLFormElement>('form[data-queue-send]').forEach((form) => {
        form.addEventListener('submit', () => {
            window.setTimeout(() => form.closest<HTMLElement>('[data-queue-entry]')?.remove(), 300);
        });
    });
}

// /loyalti: server renders the preview from the unsaved form (one stamp-card template for every page).
function initLoyaltyForm(): void {
    const form = document.querySelector<HTMLFormElement>('form[data-loyalty-form]');
    if (!form) return;
    const preview = form.querySelector<HTMLElement>('[data-loyalty-preview]');
    const list = form.querySelector<HTMLElement>('[data-milestone-list]');
    const template = form.querySelector<HTMLTemplateElement>('template[data-milestone-template]');
    const empty = form.querySelector<HTMLElement>('[data-milestone-empty]');
    let timer = 0;
    let seq = 0;

    const refresh = (): void => {
        window.clearTimeout(timer);
        timer = window.setTimeout(async () => {
            if (!preview || !form.dataset.previewUrl) return;
            const mine = ++seq;
            const res = await fetch(form.dataset.previewUrl, {
                method: 'POST',
                body: new FormData(form),
                headers: { Accept: 'text/html' },
            });
            if (res.ok && mine === seq) preview.innerHTML = await res.text();
        }, 250);
    };
    const field = (name: string): HTMLInputElement | null => form.querySelector<HTMLInputElement>(`[name="${name}"]`);
    const setValue = (name: string, value: string): void => {
        const el = field(name);
        if (el) el.value = value;
        const picker = form.querySelector<HTMLInputElement>(`[data-color-for="${name}"]`);
        if (picker && /^#[0-9a-f]{6}$/i.test(value)) picker.value = value;
    };
    const reindex = (): void => {
        list?.querySelectorAll<HTMLElement>('[data-milestone]').forEach((row, i) => {
            row.querySelectorAll<HTMLInputElement>('[data-field]').forEach((el) => {
                el.name = `milestones[${i}][${el.dataset.field}]`;
            });
            const title = row.querySelector('[data-milestone-title]');
            if (title) title.textContent = `Hadiah #${i + 1}`;
            row.querySelector('[data-milestone-remove]')?.setAttribute('aria-label', `Hapus hadiah #${i + 1}`);
        });
        if (empty) empty.hidden = (list?.children.length ?? 0) > 0;
    };
    const addRow = (values: Record<string, string>): void => {
        if (!list || !template) return;
        const row = template.content.firstElementChild?.cloneNode(true) as HTMLElement | undefined;
        if (!row) return;
        row.querySelectorAll<HTMLInputElement>('[data-field]').forEach((el) => {
            const v = values[el.dataset.field ?? ''];
            if (v !== undefined) el.value = v;
        });
        list.append(row);
        reindex();
    };
    const target = (): number => Math.min(30, Math.max(2, Number(field('target_stamps')?.value) || 10));
    const nextFreeSlot = (): string => {
        const used = new Set(
            [...form.querySelectorAll<HTMLInputElement>('[data-field="stamp_number"]')].map((el) => Number(el.value)),
        );
        for (let n = target(); n >= 1; n--) if (!used.has(n)) return String(n);
        return String(target());
    };

    form.addEventListener('input', (ev) => {
        const el = ev.target as HTMLInputElement;
        if (el.dataset.colorFor) setValue(el.dataset.colorFor, el.value);
        else if (el.name === 'card_bg_color' || el.name === 'card_accent_color') setValue(el.name, el.value);
        if (el.type !== 'range') refresh();
    });
    form.addEventListener('change', (ev) => {
        const el = ev.target as HTMLSelectElement;
        if (el.dataset.field === 'reward_service_id' && el.value) {
            const opt = el.selectedOptions[0];
            const row = el.closest<HTMLElement>('[data-milestone]');
            const set = (f: string, v: string): void => {
                const input = row?.querySelector<HTMLInputElement>(`[data-field="${f}"]`);
                if (input) input.value = v;
            };
            set('reward_type', 'gratis_layanan');
            set('reward_value', opt.dataset.price ?? '');
            set('reward_label', `Gratis 1x ${opt.textContent?.replace(/\s*\(.*\)\s*$/, '') ?? ''}`);
        }
        refresh();
    });
    form.addEventListener('click', (ev) => {
        const btn = (ev.target as HTMLElement).closest<HTMLButtonElement>('button');
        if (!btn) return;
        if (btn.matches('[data-milestone-remove]')) {
            btn.closest('[data-milestone]')?.remove();
            reindex();
            refresh();
        } else if (btn.matches('[data-milestone-add]')) {
            addRow({ stamp_number: nextFreeSlot() });
            refresh();
        } else if (btn.matches('[data-loyalty-theme]')) {
            if (btn.dataset.bg) setValue('card_bg_color', btn.dataset.bg);
            if (btn.dataset.accent) setValue('card_accent_color', btn.dataset.accent);
            refresh();
        } else if (btn.matches('[data-loyalty-sample]')) {
            setValue('target_stamps', '18');
            setValue('card_title', 'Kartu Andalan');
            setValue('card_bg_color', '#173558');
            setValue('card_accent_color', '#ea580c');
            setValue('stamp_icon', 'check');
            const six = form.querySelector<HTMLInputElement>('input[name="card_columns"][value="6"]');
            if (six) six.checked = true;
            const svc = template?.content.querySelector<HTMLOptionElement>(
                '[data-field="reward_service_id"] option[data-price]',
            );
            const name = svc?.textContent?.replace(/\s*\(.*\)\s*$/, '') ?? '';
            const free = (badge: string, fallback: string, value: string, label: string): Record<string, string> =>
                svc
                    ? {
                          badge_text: badge,
                          reward_type: 'gratis_layanan',
                          reward_value: svc.dataset.price ?? '',
                          reward_service_id: svc.value,
                          reward_label: label,
                      }
                    : {
                          badge_text: badge,
                          reward_type: 'nominal',
                          reward_value: value,
                          reward_service_id: '',
                          reward_label: fallback,
                      };
            if (list) list.innerHTML = '';
            addRow({
                stamp_number: '4',
                badge_text: '15%',
                reward_type: 'persen',
                reward_value: '15',
                reward_service_id: '',
                reward_label: 'Diskon 15%',
            });
            addRow({ stamp_number: '9', ...free('FREE 1', 'Gratis 1x cuci', '30000', `Gratis 1x ${name}`) });
            addRow({
                stamp_number: '13',
                badge_text: '50%',
                reward_type: 'persen',
                reward_value: '50',
                reward_service_id: '',
                reward_label: 'Diskon 50%',
            });
            addRow({ stamp_number: '18', ...free('FREE 2', 'Gratis cuci spesial', '50000', `Gratis ${name}`) });
            const range = form.querySelector<HTMLInputElement>('input[name="preview_stamps"]');
            if (range) {
                range.max = '18';
                range.value = '6';
            }
            refresh();
        }
    });
}

export function initProFeatures(): void {
    initLoyaltyForm();
    initCampaignQueue();
    initShareCards();
    initLabelView();
    initQrScanner();
    initCopyButtons();
    initConfirmForms();
    initWaTemplateEditor();
}
