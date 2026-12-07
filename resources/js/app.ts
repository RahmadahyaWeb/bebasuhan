import { initLanding } from './landing';
import { initProFeatures } from './pro';

document.documentElement.dataset.jsReady = '1';

function slugify(name: string): string {
    return name
        .toLowerCase()
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 40)
        .replace(/-+$/, '');
}

function contrastWithWhite(hex: string): number | null {
    if (!/^#[0-9a-f]{6}$/i.test(hex)) return null;
    const channels = [1, 3, 5].map((i) => {
        const c = parseInt(hex.slice(i, i + 2), 16) / 255;
        return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    const l = 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
    return 1.05 / (l + 0.05);
}

function initWizardStep1(): void {
    const form = document.querySelector<HTMLFormElement>('[data-wizard-step1]');
    if (!form) return;

    const nameInput = form.querySelector<HTMLInputElement>('[name="name"]');
    const slugInput = form.querySelector<HTMLInputElement>('[name="slug"]');
    const slugPreview = form.querySelector<HTMLElement>('[data-slug-preview]');
    const shopPreview = form.querySelector<HTMLElement>('[data-shop-name-preview]');
    const brandPreview = form.querySelector<HTMLElement>('[data-brand-preview]');
    const colorValue = form.querySelector<HTMLInputElement>('[data-color-value]');
    const colorPicker = form.querySelector<HTMLInputElement>('[data-color-picker]');
    const contrastStatus = form.querySelector<HTMLElement>('[data-contrast-status]');
    const submitBtn = form.querySelector<HTMLButtonElement>('[data-submit-step1]');
    const presets = form.querySelectorAll<HTMLInputElement>('[data-color-preset]');

    let slugEdited = Boolean(slugInput?.value);

    const updateColor = (hex: string) => {
        const normalized = hex.toLowerCase();
        if (colorValue) colorValue.value = normalized;
        if (colorPicker && colorPicker.value.toLowerCase() !== normalized) {
            colorPicker.value = normalized;
        }
        if (brandPreview) brandPreview.style.setProperty('--brand', normalized);
        presets.forEach((p) => {
            p.checked = p.value.toLowerCase() === normalized;
        });

        const ratio = contrastWithWhite(normalized);
        if (contrastStatus && ratio !== null) {
            if (ratio < 4.5) {
                contrastStatus.textContent =
                    'Warna terlalu terang. Tulisan putih di atasnya susah dibaca. Pilih yang lebih gelap.';
                contrastStatus.className = 'type-body-sm text-destructive';
                if (submitBtn) submitBtn.disabled = true;
            } else {
                contrastStatus.textContent = `Kontras dengan tulisan putih ${ratio.toFixed(1)}:1. Aman dibaca.`;
                contrastStatus.className = 'type-body-sm text-muted-foreground';
                if (submitBtn) submitBtn.disabled = false;
            }
        }
    };

    nameInput?.addEventListener('input', () => {
        const value = nameInput.value;
        if (shopPreview) shopPreview.textContent = value.trim() || 'Nama toko';
        if (!slugEdited && slugInput) {
            slugInput.value = slugify(value);
            if (slugPreview) slugPreview.textContent = slugInput.value || 'namatoko';
        }
    });

    slugInput?.addEventListener('input', () => {
        slugEdited = true;
        slugInput.value = slugInput.value.toLowerCase().replace(/[^a-z0-9-]/g, '');
        if (slugPreview) slugPreview.textContent = slugInput.value || 'namatoko';
    });

    presets.forEach((preset) => {
        preset.addEventListener('change', () => {
            if (preset.checked) updateColor(preset.value);
        });
    });

    colorPicker?.addEventListener('input', () => {
        updateColor(colorPicker.value);
    });

    if (colorValue?.value) {
        updateColor(colorValue.value);
    }
}

function initWizardStep2(): void {
    const rows = document.querySelectorAll<HTMLElement>('[data-hour-row]');
    rows.forEach((row) => {
        const toggle = row.querySelector<HTMLInputElement>('[data-hour-toggle]');
        const times = row.querySelectorAll<HTMLInputElement>('[data-hour-time]');
        if (!toggle) return;

        toggle.addEventListener('change', () => {
            times.forEach((input) => {
                input.disabled = !toggle.checked;
            });
        });
    });
}

interface ServiceDraftRow {
    name: string;
    price: number | string;
    est_days: number | string;
}

function initWizardStep3(): void {
    const form = document.querySelector<HTMLFormElement>('[data-services-form]');
    if (!form) return;

    const container = form.querySelector<HTMLElement>('[data-service-rows]');
    const addBtn = form.querySelector<HTMLButtonElement>('[data-add-service]');
    const importBtn = form.querySelector<HTMLButtonElement>('[data-import-samples]');
    if (!container) return;

    const reindex = () => {
        const rows = container.querySelectorAll<HTMLElement>('[data-service-row]');
        rows.forEach((row, index) => {
            const label = row.querySelector<HTMLElement>('[data-row-label]');
            if (label) label.textContent = `Layanan #${index + 1}`;
            const nameEl = row.querySelector<HTMLInputElement>('input[name$="[name]"]');
            const priceEl = row.querySelector<HTMLInputElement>('input[name$="[price]"]');
            const daysEl = row.querySelector<HTMLInputElement>('input[name$="[est_days]"]');
            if (nameEl) nameEl.name = `services[${index}][name]`;
            if (priceEl) priceEl.name = `services[${index}][price]`;
            if (daysEl) daysEl.name = `services[${index}][est_days]`;
        });
    };

    const appendRow = (row: ServiceDraftRow = { name: '', price: '', est_days: 3 }) => {
        const first = container.querySelector<HTMLElement>('[data-service-row]');
        if (!first) return;
        const clone = first.cloneNode(true) as HTMLElement;
        const nameEl = clone.querySelector<HTMLInputElement>('input[name$="[name]"]');
        const priceEl = clone.querySelector<HTMLInputElement>('input[name$="[price]"]');
        const daysEl = clone.querySelector<HTMLInputElement>('input[name$="[est_days]"]');
        if (nameEl) nameEl.value = row.name;
        if (priceEl) priceEl.value = String(row.price);
        if (daysEl) daysEl.value = String(row.est_days);
        container.appendChild(clone);
        reindex();
    };

    container.addEventListener('click', (event) => {
        const target = event.target as HTMLElement | null;
        if (!target?.matches('[data-remove-service]')) return;
        const rows = container.querySelectorAll<HTMLElement>('[data-service-row]');
        if (rows.length <= 1) return;
        target.closest('[data-service-row]')?.remove();
        reindex();
    });

    addBtn?.addEventListener('click', () => {
        appendRow();
    });

    importBtn?.addEventListener('click', () => {
        const raw = form.dataset.samples;
        if (!raw) return;
        const samples = JSON.parse(raw) as ServiceDraftRow[];
        const template = container.querySelector<HTMLElement>('[data-service-row]');
        if (!template || samples.length === 0) return;
        container.replaceChildren(template);
        const firstName = template.querySelector<HTMLInputElement>('input[name$="[name]"]');
        const firstPrice = template.querySelector<HTMLInputElement>('input[name$="[price]"]');
        const firstDays = template.querySelector<HTMLInputElement>('input[name$="[est_days]"]');
        if (firstName) firstName.value = samples[0].name;
        if (firstPrice) firstPrice.value = String(samples[0].price);
        if (firstDays) firstDays.value = String(samples[0].est_days);
        samples.slice(1).forEach((s) => appendRow(s));
        reindex();
    });
}

function initDashboardDrawer(): void {
    const openBtn = document.querySelector<HTMLButtonElement>('[data-dash-menu-open]');
    const closeBtn = document.querySelector<HTMLButtonElement>('[data-dash-menu-close]');
    const dialog = document.querySelector<HTMLDialogElement>('[data-dash-menu-dialog]');
    if (!openBtn || !dialog) return;

    openBtn.addEventListener('click', () => {
        if (!dialog.open) {
            dialog.showModal();
            openBtn.setAttribute('aria-expanded', 'true');
        }
    });

    closeBtn?.addEventListener('click', () => {
        dialog.close();
    });

    dialog.addEventListener('close', () => {
        openBtn.setAttribute('aria-expanded', 'false');
    });

    dialog.addEventListener('click', (event) => {
        if (event.target === dialog) dialog.close();
    });
}

interface LightboxSlide {
    kind: 'single' | 'pair';
    id: string;
    src?: string | null;
    alt?: string | null;
    before_src?: string | null;
    after_src?: string | null;
    before_alt?: string | null;
    after_alt?: string | null;
    caption?: string | null;
}

type PairMode = 'both' | 'before' | 'after';

function resolveSwipeOutcome(input: {
    axis: 'x' | 'y' | null;
    dx: number;
    dy: number;
    elapsedMs: number;
    hasPrev: boolean;
    hasNext: boolean;
}): 'close' | 'next' | 'prev' | 'none' {
    const elapsed = Math.max(1, input.elapsedMs);
    if (input.axis === 'y') {
        if (input.dy >= 80 || (input.dy > 24 && input.dy / elapsed > 0.3)) return 'close';
        return 'none';
    }
    if (input.axis === 'x') {
        const vx = Math.abs(input.dx) / elapsed;
        if ((input.dx <= -56 || (input.dx < -20 && vx > 0.11)) && input.hasNext) return 'next';
        if ((input.dx >= 56 || (input.dx > 20 && vx > 0.11)) && input.hasPrev) return 'prev';
    }
    return 'none';
}

function initShopLightbox(): void {
    const dialog = document.querySelector<HTMLDialogElement>('[data-lightbox-dialog]');
    if (!dialog) return;

    const raw = dialog.dataset.lightboxGroups;
    if (!raw) return;
    const groups = JSON.parse(raw) as Record<string, LightboxSlide[]>;

    const contentEl = dialog.querySelector<HTMLElement>('[data-lightbox-content]');
    const counterEl = dialog.querySelector<HTMLElement>('[data-lightbox-counter]');
    const captionEl = dialog.querySelector<HTMLElement>('[data-lightbox-caption]');
    const pairTabsEl = dialog.querySelector<HTMLElement>('[data-lightbox-pair-tabs]');
    const prevBtn = dialog.querySelector<HTMLButtonElement>('[data-lightbox-prev]');
    const nextBtn = dialog.querySelector<HTMLButtonElement>('[data-lightbox-next]');
    const closeBtn = dialog.querySelector<HTMLButtonElement>('[data-lightbox-close]');
    const stageEl = dialog.querySelector<HTMLElement>('[data-lightbox-stage]');

    let currentSlides: LightboxSlide[] = [];
    let currentIndex = 0;
    let pairMode: PairMode = 'both';
    let returnFocusTo: HTMLElement | null = null;

    const render = () => {
        const slide = currentSlides[currentIndex];
        if (!slide || !contentEl) return;

        if (counterEl) counterEl.textContent = `${currentIndex + 1} / ${currentSlides.length}`;
        if (captionEl) captionEl.textContent = slide.caption ?? '';
        if (prevBtn) prevBtn.disabled = currentIndex <= 0;
        if (nextBtn) nextBtn.disabled = currentIndex >= currentSlides.length - 1;

        if (pairTabsEl) {
            pairTabsEl.classList.toggle('hidden', slide.kind !== 'pair');
            pairTabsEl.classList.toggle('flex', slide.kind === 'pair');
            pairTabsEl.querySelectorAll<HTMLButtonElement>('[data-pair-mode]').forEach((btn) => {
                const active = btn.dataset.pairMode === pairMode;
                btn.classList.toggle('bg-white', active);
                btn.classList.toggle('text-foreground', active);
                btn.classList.toggle('text-white/85', !active);
            });
        }

        contentEl.replaceChildren();
        if (slide.kind === 'single' && slide.src) {
            const img = document.createElement('img');
            img.src = slide.src;
            img.alt = slide.alt ?? '';
            img.className = 'max-h-[76dvh] w-auto max-w-full rounded-2xl object-contain';
            contentEl.appendChild(img);
        } else if (slide.kind === 'pair') {
            const wrapper = document.createElement('div');
            wrapper.className = pairMode === 'both' ? 'grid grid-cols-2 gap-2' : 'flex justify-center';

            const makeFigure = (src: string, alt: string, badge: string) => {
                const fig = document.createElement('figure');
                fig.className = 'relative';
                const img = document.createElement('img');
                img.src = src;
                img.alt = alt;
                img.className = 'max-h-[72dvh] w-auto max-w-full rounded-2xl object-contain';
                const cap = document.createElement('figcaption');
                cap.textContent = badge;
                cap.className =
                    'absolute top-2 left-2 rounded-full bg-background/90 px-2.5 py-0.5 text-xs font-medium text-foreground';
                fig.append(img, cap);
                return fig;
            };

            if ((pairMode === 'both' || pairMode === 'before') && slide.before_src) {
                wrapper.appendChild(makeFigure(slide.before_src, slide.before_alt ?? 'Sebelum', 'Sebelum'));
            }
            if ((pairMode === 'both' || pairMode === 'after') && slide.after_src) {
                wrapper.appendChild(makeFigure(slide.after_src, slide.after_alt ?? 'Sesudah', 'Sesudah'));
            }
            contentEl.appendChild(wrapper);
        }
    };

    const goPrev = () => {
        if (currentIndex > 0) {
            currentIndex -= 1;
            render();
        }
    };

    const goNext = () => {
        if (currentIndex < currentSlides.length - 1) {
            currentIndex += 1;
            render();
        }
    };

    document.addEventListener('click', (event) => {
        const trigger = (event.target as HTMLElement | null)?.closest<HTMLElement>('[data-lightbox-open]');
        if (!trigger) return;
        const groupKey = trigger.dataset.lightboxOpen;
        const list = groupKey ? groups[groupKey] : undefined;
        if (!list || list.length === 0) return;

        returnFocusTo = trigger;
        currentSlides = list;
        currentIndex = Math.max(0, Math.min(Number(trigger.dataset.lightboxIndex ?? 0), list.length - 1));
        pairMode = 'both';
        render();
        dialog.showModal();
    });

    closeBtn?.addEventListener('click', () => dialog.close());
    prevBtn?.addEventListener('click', goPrev);
    nextBtn?.addEventListener('click', goNext);

    pairTabsEl?.addEventListener('click', (event) => {
        const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('[data-pair-mode]');
        const mode = btn?.dataset.pairMode as PairMode | undefined;
        if (!mode) return;
        pairMode = mode;
        render();
    });

    dialog.addEventListener('keydown', (event) => {
        if (event.key === 'ArrowLeft') {
            event.preventDefault();
            goPrev();
        } else if (event.key === 'ArrowRight') {
            event.preventDefault();
            goNext();
        }
    });

    dialog.addEventListener('close', () => {
        returnFocusTo?.focus();
        returnFocusTo = null;
    });

    let drag: { id: number; startX: number; startY: number; startTime: number; axis: 'x' | 'y' | null } | null = null;

    stageEl?.addEventListener('pointerdown', (event) => {
        if (event.pointerType === 'mouse' || drag) return;
        drag = {
            id: event.pointerId,
            startX: event.clientX,
            startY: event.clientY,
            startTime: Date.now(),
            axis: null,
        };
    });

    stageEl?.addEventListener('pointermove', (event) => {
        if (!drag || drag.id !== event.pointerId) return;
        const dx = event.clientX - drag.startX;
        const dy = event.clientY - drag.startY;
        if (!drag.axis) {
            if (Math.abs(dx) < 8 && Math.abs(dy) < 8) return;
            drag.axis = Math.abs(dx) > Math.abs(dy) && currentSlides.length > 1 ? 'x' : 'y';
        }
    });

    stageEl?.addEventListener('pointerup', (event) => {
        if (!drag || drag.id !== event.pointerId) return;
        const dx = event.clientX - drag.startX;
        const dy = event.clientY - drag.startY;
        const outcome = resolveSwipeOutcome({
            axis: drag.axis,
            dx,
            dy,
            elapsedMs: Date.now() - drag.startTime,
            hasPrev: currentIndex > 0,
            hasNext: currentIndex < currentSlides.length - 1,
        });
        drag = null;
        if (outcome === 'close') dialog.close();
        else if (outcome === 'next') goNext();
        else if (outcome === 'prev') goPrev();
    });
}

function initMapEmbed(): void {
    document.addEventListener('click', (event) => {
        const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('[data-map-embed]');
        if (!btn) return;
        const query = btn.dataset.mapQuery;
        const title = btn.dataset.mapTitle ?? 'Peta lokasi';
        if (!query) return;

        const iframe = document.createElement('iframe');
        iframe.src = `https://www.google.com/maps?q=${encodeURIComponent(query)}&output=embed`;
        iframe.title = title;
        iframe.loading = 'lazy';
        iframe.className = 'aspect-[4/3] w-full rounded-2xl border-0 bg-muted';
        iframe.referrerPolicy = 'no-referrer-when-downgrade';
        btn.replaceWith(iframe);
    });
}

function initSectionNav(): void {
    const nav = document.querySelector<HTMLElement>('[data-section-nav]');
    if (!nav) return;

    const tabs = Array.from(nav.querySelectorAll<HTMLAnchorElement>('[data-section-tab]'));
    const activate = (id: string) => {
        tabs.forEach((tab) => {
            const active = tab.dataset.sectionTab === id;
            tab.classList.toggle('font-semibold', active);
            tab.classList.toggle('text-foreground', active);
            tab.classList.toggle('text-muted-foreground', !active);
            const bar = tab.querySelector<HTMLElement>('[data-tab-bar]');
            bar?.classList.toggle('opacity-100', active);
            bar?.classList.toggle('opacity-0', !active);
        });
    };

    tabs.forEach((tab) => {
        tab.addEventListener('click', () => {
            if (tab.dataset.sectionTab) activate(tab.dataset.sectionTab);
        });
    });
}

function formatRupiah(amount: number): string {
    return `Rp${Math.max(0, Math.round(amount)).toLocaleString('id-ID')}`;
}

function initOnlineOrderForm(): void {
    const form = document.querySelector<HTMLFormElement>('[data-online-order-form]');
    if (!form) return;

    const steps = Array.from(form.querySelectorAll<HTMLElement>('[data-order-step]'));
    const indicator = form.querySelector<HTMLElement>('[data-step-indicator]');
    const progress = form.querySelector<HTMLElement>('[data-step-progress]');
    const backBtn = form.querySelector<HTMLButtonElement>('[data-order-back]');
    const nextBtn = form.querySelector<HTMLButtonElement>('[data-step-next]');
    const submitWrap = form.querySelector<HTMLElement>('[data-order-submit]');
    const barPairs = form.querySelector<HTMLElement>('[data-bar-pairs]');
    const barTotal = form.querySelector<HTMLElement>('[data-bar-total]');
    const summaryLines = form.querySelector<HTMLElement>('[data-summary-lines]');
    const summaryTotal = form.querySelector<HTMLElement>('[data-summary-total]');
    const pickupBox = form.querySelector<HTMLElement>('[data-pickup-fields]');
    const serviceCards = Array.from(form.querySelectorAll<HTMLElement>('[data-service-card]'));
    const zoneCards = Array.from(form.querySelectorAll<HTMLElement>('[data-zone-card]'));
    const voucherInput = form.querySelector<HTMLInputElement>('#voucher_code');
    const voucherBtn = form.querySelector<HTMLButtonElement>('[data-apply-voucher]');
    const voucherFeedback = form.querySelector<HTMLElement>('[data-voucher-feedback]');

    let currentStep = Math.max(1, Math.min(3, Number(form.dataset.initialStep ?? 1)));
    let appliedDiscount = 0;
    let appliedSubtotal = -1;

    const computeState = () => {
        let subtotal = 0;
        let pairs = 0;
        const lines: string[] = [];
        const quantities: Record<string, number> = {};

        serviceCards.forEach((card) => {
            const id = card.dataset.serviceId ?? '';
            const name = card.dataset.serviceName ?? '';
            const price = Number(card.dataset.servicePrice ?? 0);
            const input = card.querySelector<HTMLInputElement>('[data-qty-input]');
            const qty = Math.max(0, Math.min(20, Number(input?.value ?? 0) || 0));
            if (input && Number(input.value) !== qty) input.value = String(qty);

            const selected = qty > 0;
            card.classList.toggle('ring-2', selected);
            card.classList.toggle('ring-brand', selected);
            card.classList.toggle('border-transparent', selected);
            card.classList.toggle('bg-muted/60', selected);
            card.classList.toggle('border-border', !selected);
            card.classList.toggle('bg-card', !selected);

            if (qty > 0) {
                pairs += qty;
                subtotal += price * qty;
                quantities[id] = qty;
                lines.push(`${qty}× ${name} (${formatRupiah(price * qty)})`);
            }
        });

        const deliveryEl = form.querySelector<HTMLInputElement>('input[name="delivery"]:checked');
        const isPickup = deliveryEl?.value === 'pickup';
        if (pickupBox) {
            pickupBox.classList.toggle('hidden', !isPickup);
        }

        let pickupFee = 0;
        if (isPickup) {
            const selectedZone = form.querySelector<HTMLInputElement>('input[name="pickup_zone_id"]:checked');
            const zoneCard = selectedZone?.closest<HTMLElement>('[data-zone-card]');
            pickupFee = Number(zoneCard?.dataset.zoneFee ?? 0);
            const zoneName = zoneCard?.querySelector('.type-title')?.textContent ?? 'Pickup';
            lines.push(`Ongkir ${zoneName} (${pickupFee > 0 ? formatRupiah(pickupFee) : 'Gratis'})`);
        } else {
            lines.push('Antar sendiri ke toko (Gratis)');
        }

        const discount = appliedSubtotal === subtotal ? appliedDiscount : 0;
        if (discount > 0) {
            lines.push(`Diskon voucher (-${formatRupiah(discount)})`);
        }
        const total = Math.max(0, subtotal - discount) + pickupFee;

        if (barPairs) barPairs.textContent = `${pairs} pasang`;
        if (barTotal) barTotal.textContent = formatRupiah(total);
        if (summaryTotal) summaryTotal.textContent = formatRupiah(total);
        if (summaryLines) {
            summaryLines.replaceChildren(
                ...lines.map((line) => {
                    const p = document.createElement('p');
                    p.textContent = line;
                    return p;
                }),
            );
        }

        return { pairs, subtotal, quantities };
    };

    const showStep = (step: number) => {
        currentStep = Math.max(1, Math.min(3, step));
        steps.forEach((el) => {
            el.classList.toggle('hidden', Number(el.dataset.orderStep) !== currentStep);
        });
        if (indicator) indicator.textContent = `Langkah ${currentStep} dari 3`;
        if (progress) progress.style.width = `${Math.round((currentStep * 100) / 3)}%`;
        if (nextBtn) {
            nextBtn.classList.toggle('hidden', currentStep >= 3);
            nextBtn.classList.toggle('inline-flex', currentStep < 3);
        }
        if (submitWrap) submitWrap.classList.toggle('hidden', currentStep < 3);
        computeState();
    };

    serviceCards.forEach((card) => {
        const input = card.querySelector<HTMLInputElement>('[data-qty-input]');
        const dec = card.querySelector<HTMLButtonElement>('[data-qty-dec]');
        const inc = card.querySelector<HTMLButtonElement>('[data-qty-inc]');
        dec?.addEventListener('click', () => {
            if (!input) return;
            input.value = String(Math.max(0, (Number(input.value) || 0) - 1));
            computeState();
        });
        inc?.addEventListener('click', () => {
            if (!input) return;
            input.value = String(Math.min(20, (Number(input.value) || 0) + 1));
            computeState();
        });
        input?.addEventListener('input', computeState);
    });

    form.querySelectorAll<HTMLInputElement>('input[name="delivery"], input[name="pickup_zone_id"]').forEach((el) => {
        el.addEventListener('change', computeState);
    });
    zoneCards.forEach((card) => card.addEventListener('click', computeState));

    backBtn?.addEventListener('click', () => {
        if (currentStep > 1) {
            showStep(currentStep - 1);
        } else {
            window.location.href = '/';
        }
    });

    nextBtn?.addEventListener('click', () => {
        const { pairs } = computeState();
        if (currentStep === 1 && pairs <= 0) {
            alert('Pilih minimal satu layanan terlebih dahulu.');
            return;
        }
        showStep(currentStep + 1);
    });

    voucherBtn?.addEventListener('click', async () => {
        if (!voucherInput || !voucherFeedback) return;
        const code = voucherInput.value.trim();
        if (!code) {
            voucherFeedback.textContent = 'Masukkan kode voucher.';
            return;
        }
        const { quantities } = computeState();
        const phone = form.querySelector<HTMLInputElement>('[name="phone"]')?.value ?? '';
        const csrf = form.dataset.csrf ?? '';

        voucherFeedback.textContent = 'Mengecek voucher...';
        try {
            const res = await fetch('/pesan/voucher', {
                method: 'POST',
                headers: {
                    'content-type': 'application/json',
                    'x-csrf-token': csrf,
                },
                body: JSON.stringify({ code, quantities, phone }),
            });
            const payload = (await res.json()) as {
                ok: boolean;
                code?: string;
                discount?: number;
                subtotal?: number;
                error?: string;
            };
            if (payload.ok && typeof payload.discount === 'number') {
                appliedDiscount = payload.discount;
                appliedSubtotal = payload.subtotal ?? -1;
                voucherFeedback.textContent = `Voucher ${payload.code} aktif: potongan ${formatRupiah(payload.discount)}.`;
                voucherFeedback.className = 'type-body-sm text-foreground font-medium';
            } else {
                appliedDiscount = 0;
                appliedSubtotal = -1;
                voucherFeedback.textContent = payload.error ?? 'Voucher tidak bisa dipakai.';
                voucherFeedback.className = 'type-body-sm text-destructive';
            }
            computeState();
        } catch {
            voucherFeedback.textContent = 'Gagal mengecek voucher.';
            voucherFeedback.className = 'type-body-sm text-destructive';
        }
    });

    showStep(currentStep);
}

function initIncomingPriceToggle(): void {
    document.querySelectorAll<HTMLInputElement>('[data-price-adjust-toggle]').forEach((checkbox) => {
        const form = checkbox.closest('form');
        const fields = form?.querySelector<HTMLElement>('[data-price-adjust-fields]');
        if (!fields) return;
        const sync = () => fields.classList.toggle('hidden', !checkbox.checked);
        checkbox.addEventListener('change', sync);
        sync();
    });
}

function initOrderBulkBar(): void {
    const container = document.querySelector<HTMLElement>('[data-bulk-container]');
    if (!container) return;

    const toggleAll = container.querySelector<HTMLInputElement>('[data-bulk-toggle-all]');
    const boxes = () => Array.from(container.querySelectorAll<HTMLInputElement>('[data-bulk-checkbox]'));
    const bar = container.querySelector<HTMLElement>('[data-bulk-bar]');
    const countEl = container.querySelector<HTMLElement>('[data-bulk-count]');
    const hiddenWrap = container.querySelector<HTMLElement>('[data-bulk-hidden-ids]');
    const clearBtn = container.querySelector<HTMLButtonElement>('[data-bulk-clear]');

    const sync = () => {
        const all = boxes();
        const checked = all.filter((el) => el.checked);
        if (countEl) countEl.textContent = String(checked.length);
        bar?.classList.toggle('hidden', checked.length === 0);
        if (toggleAll) {
            toggleAll.checked = all.length > 0 && checked.length === all.length;
            toggleAll.indeterminate = checked.length > 0 && checked.length < all.length;
        }
        if (hiddenWrap) {
            hiddenWrap.replaceChildren(
                ...checked.map((el) => {
                    const input = document.createElement('input');
                    input.type = 'hidden';
                    input.name = 'order_ids[]';
                    input.value = el.value;
                    return input;
                }),
            );
        }
    };

    toggleAll?.addEventListener('change', () => {
        const next = Boolean(toggleAll.checked);
        boxes().forEach((el) => {
            el.checked = next;
        });
        sync();
    });

    container.addEventListener('change', (event) => {
        if ((event.target as HTMLElement | null)?.matches('[data-bulk-checkbox]')) {
            sync();
        }
    });

    clearBtn?.addEventListener('click', () => {
        boxes().forEach((el) => {
            el.checked = false;
        });
        sync();
    });

    sync();
}

function initStaffOrderForm(): void {
    const form = document.querySelector<HTMLFormElement>('[data-staff-order-form]');
    if (!form) return;

    const pairList = form.querySelector<HTMLElement>('[data-pair-list]');
    const addPairBtn = form.querySelector<HTMLButtonElement>('[data-add-pair]');
    const totalEl = form.querySelector<HTMLElement>('[data-staff-total]');
    const phoneInput = form.querySelector<HTMLInputElement>('[data-staff-phone]');
    const nameInput = form.querySelector<HTMLInputElement>('[data-staff-name]');
    const matchEl = form.querySelector<HTMLElement>('[data-customer-match]');
    const voucherInput = form.querySelector<HTMLInputElement>('[data-staff-voucher-input]');
    const voucherBtn = form.querySelector<HTMLButtonElement>('[data-staff-voucher-btn]');
    const voucherFeedback = form.querySelector<HTMLElement>('[data-staff-voucher-feedback]');

    const maxPairs = Math.max(1, Number(form.dataset.maxPairs ?? 30));
    const templateCard = pairList?.querySelector<HTMLElement>('[data-pair-card]')?.cloneNode(true) as
        | HTMLElement
        | undefined;

    let appliedDiscount = 0;
    let appliedSubtotal = -1;
    let lookupSeq = 0;
    let lookupTimer: ReturnType<typeof setTimeout> | null = null;

    const compute = () => {
        const cards = Array.from(form.querySelectorAll<HTMLElement>('[data-pair-card]'));
        let subtotal = 0;
        const serviceIdsPerPair: number[][] = [];

        cards.forEach((card, idx) => {
            const title = card.querySelector<HTMLElement>('[data-pair-title]');
            if (title) title.textContent = `Pasang ${idx + 1}`;

            const removeBtn = card.querySelector<HTMLButtonElement>('[data-remove-pair]');
            if (removeBtn) {
                removeBtn.classList.toggle('hidden', cards.length <= 1);
                removeBtn.classList.toggle('inline-flex', cards.length > 1);
            }

            const selectedIds: number[] = [];
            card.querySelectorAll<HTMLInputElement>('[data-pair-service]').forEach((cb) => {
                cb.name = `pairs[${idx}][service_ids][]`;
                if (cb.checked) {
                    subtotal += Number(cb.dataset.servicePrice ?? 0);
                    selectedIds.push(Number(cb.value));
                }
            });
            serviceIdsPerPair.push(selectedIds);

            const noteLabel = card.querySelector<HTMLLabelElement>('[data-note-label]');
            const note = card.querySelector<HTMLInputElement>('[data-pair-note]');
            if (note) {
                note.id = `pair-note-${idx}`;
                note.name = `pairs[${idx}][condition_note]`;
            }
            if (noteLabel) noteLabel.htmlFor = `pair-note-${idx}`;

            const photoLabel = card.querySelector<HTMLLabelElement>('[data-photo-label]');
            const photo = card.querySelector<HTMLInputElement>('[data-pair-photo]');
            if (photo) {
                photo.id = `pair-photo-${idx}`;
                photo.name = `pairs[${idx}][photo]`;
            }
            if (photoLabel) photoLabel.htmlFor = `pair-photo-${idx}`;
        });

        const discount = appliedSubtotal === subtotal ? appliedDiscount : 0;
        const total = Math.max(0, subtotal - discount);
        if (totalEl) totalEl.textContent = formatRupiah(total);

        if (addPairBtn) addPairBtn.disabled = cards.length >= maxPairs;
        return { subtotal, serviceIdsPerPair };
    };

    addPairBtn?.addEventListener('click', () => {
        if (!pairList || !templateCard) return;
        const count = pairList.querySelectorAll('[data-pair-card]').length;
        if (count >= maxPairs) return;

        const clone = templateCard.cloneNode(true) as HTMLElement;
        clone.querySelectorAll<HTMLInputElement>('[data-pair-service]').forEach((cb) => {
            cb.checked = false;
        });
        const note = clone.querySelector<HTMLInputElement>('[data-pair-note]');
        if (note) note.value = '';
        const photo = clone.querySelector<HTMLInputElement>('[data-pair-photo]');
        if (photo) photo.value = '';

        pairList.appendChild(clone);
        compute();
    });

    pairList?.addEventListener('click', (event) => {
        const removeBtn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('[data-remove-pair]');
        if (!removeBtn) return;
        const cards = pairList.querySelectorAll('[data-pair-card]');
        if (cards.length <= 1) return;
        removeBtn.closest('[data-pair-card]')?.remove();
        compute();
    });

    pairList?.addEventListener('change', (event) => {
        if ((event.target as HTMLElement | null)?.matches('[data-pair-service]')) {
            compute();
        }
    });

    phoneInput?.addEventListener('input', () => {
        if (lookupTimer) clearTimeout(lookupTimer);
        const raw = phoneInput.value.trim();
        if (raw.replace(/\D/g, '').length < 9) {
            matchEl?.classList.add('hidden');
            return;
        }
        const seq = ++lookupSeq;
        lookupTimer = setTimeout(async () => {
            try {
                const res = await fetch(`/customers/lookup?phone=${encodeURIComponent(raw)}`);
                const payload = (await res.json()) as { found: boolean; name?: string };
                if (seq !== lookupSeq) return;
                if (payload.found && payload.name) {
                    if (nameInput && !nameInput.value.trim()) {
                        nameInput.value = payload.name;
                    }
                    if (matchEl) {
                        matchEl.textContent = `Pelanggan lama ditemukan: ${payload.name}`;
                        matchEl.classList.remove('hidden');
                    }
                } else {
                    matchEl?.classList.add('hidden');
                }
            } catch {
                matchEl?.classList.add('hidden');
            }
        }, 250);
    });

    voucherBtn?.addEventListener('click', async () => {
        if (!voucherInput || !voucherFeedback) return;
        const code = voucherInput.value.trim();
        if (!code) {
            voucherFeedback.textContent = 'Masukkan kode voucher.';
            return;
        }
        const { serviceIdsPerPair } = compute();
        const csrf = form.dataset.csrf ?? '';
        const phone = phoneInput?.value ?? '';

        voucherFeedback.textContent = 'Mengecek voucher...';
        try {
            const res = await fetch('/order/voucher', {
                method: 'POST',
                headers: {
                    'content-type': 'application/json',
                    'x-csrf-token': csrf,
                },
                body: JSON.stringify({
                    code,
                    service_ids: serviceIdsPerPair,
                    phone,
                }),
            });
            const payload = (await res.json()) as {
                ok: boolean;
                code?: string;
                discount?: number;
                subtotal?: number;
                error?: string;
            };
            if (payload.ok && typeof payload.discount === 'number') {
                appliedDiscount = payload.discount;
                appliedSubtotal = payload.subtotal ?? -1;
                voucherFeedback.textContent = `Voucher ${payload.code} aktif: potongan ${formatRupiah(payload.discount)}.`;
                voucherFeedback.className = 'type-body-sm font-medium text-foreground';
            } else {
                appliedDiscount = 0;
                appliedSubtotal = -1;
                voucherFeedback.textContent = payload.error ?? 'Voucher tidak bisa dipakai.';
                voucherFeedback.className = 'type-body-sm text-destructive';
            }
            compute();
        } catch {
            voucherFeedback.textContent = 'Gagal mengecek voucher.';
            voucherFeedback.className = 'type-body-sm text-destructive';
        }
    });

    compute();
}

function initPaymentDialogs(): void {
    const rejectDialog = document.querySelector<HTMLDialogElement>('[data-reject-dialog]');
    const rejectForm = rejectDialog?.querySelector<HTMLFormElement>('[data-reject-form]');
    const rejectCode = rejectDialog?.querySelector<HTMLElement>('[data-reject-code-label]');
    const rejectInput = rejectDialog?.querySelector<HTMLTextAreaElement>('[data-reject-input]');

    const cashDialog = document.querySelector<HTMLDialogElement>('[data-cash-dialog]');
    const cashForm = cashDialog?.querySelector<HTMLFormElement>('[data-cash-form]');
    const cashCode = cashDialog?.querySelector<HTMLElement>('[data-cash-code-label]');
    const cashCustomer = cashDialog?.querySelector<HTMLElement>('[data-cash-customer-label]');
    const cashTotal = cashDialog?.querySelector<HTMLElement>('[data-cash-total-label]');

    const previewDialog = document.querySelector<HTMLDialogElement>('[data-proof-preview-dialog]');
    const previewCode = previewDialog?.querySelector<HTMLElement>('[data-preview-code]');
    const previewTotal = previewDialog?.querySelector<HTMLElement>('[data-preview-total]');
    const previewImg = previewDialog?.querySelector<HTMLImageElement>('[data-preview-img]');

    let returnFocusTo: HTMLElement | null = null;
    const wireClose = (dialog: HTMLDialogElement | null | undefined) => {
        if (!dialog) return;
        dialog.querySelectorAll<HTMLElement>('[data-dialog-close]').forEach((btn) => {
            btn.addEventListener('click', () => dialog.close());
        });
        dialog.addEventListener('click', (event) => {
            if (event.target === dialog) dialog.close();
        });
        dialog.addEventListener('close', () => {
            returnFocusTo?.focus();
            returnFocusTo = null;
        });
    };

    wireClose(rejectDialog);
    wireClose(cashDialog);
    wireClose(previewDialog);

    document.addEventListener('click', (event) => {
        const target = event.target as HTMLElement | null;

        const rejectBtn = target?.closest<HTMLButtonElement>('[data-reject-open]');
        if (rejectBtn && rejectDialog && rejectForm) {
            returnFocusTo = rejectBtn;
            rejectForm.action = rejectBtn.dataset.rejectAction ?? '';
            if (rejectCode) rejectCode.textContent = rejectBtn.dataset.rejectCode ?? '';
            if (rejectInput) rejectInput.value = '';
            rejectDialog.showModal();
            rejectInput?.focus();
            return;
        }

        const cashBtn = target?.closest<HTMLButtonElement>('[data-cash-open]');
        if (cashBtn && cashDialog && cashForm) {
            returnFocusTo = cashBtn;
            cashForm.action = cashBtn.dataset.cashAction ?? '';
            if (cashCode) cashCode.textContent = cashBtn.dataset.cashCode ?? '';
            if (cashCustomer) cashCustomer.textContent = cashBtn.dataset.cashCustomer ?? '';
            if (cashTotal) cashTotal.textContent = cashBtn.dataset.cashTotal ?? '';
            cashDialog.showModal();
            return;
        }

        const previewBtn = target?.closest<HTMLButtonElement>('[data-proof-preview-open]');
        if (previewBtn && previewDialog) {
            returnFocusTo = previewBtn;
            const code = previewBtn.dataset.proofCode ?? '';
            if (previewCode) previewCode.textContent = code;
            if (previewTotal) previewTotal.textContent = previewBtn.dataset.proofTotal ?? '';
            if (previewImg) {
                previewImg.src = previewBtn.dataset.proofSrc ?? '';
                previewImg.alt = `Bukti bayar order ${code}`;
            }
            previewDialog.showModal();
        }
    });
}

// Pro invoice preview: prices come from the server's data attributes; the server recomputes the total anyway.
function initUpgradeForm(): void {
    const form = document.querySelector<HTMLFormElement>('[data-upgrade-form]');
    const input = form?.querySelector<HTMLInputElement>('input[name="branch_count"]');
    const preview = form?.querySelector<HTMLElement>('[data-upgrade-preview]');
    const breakdown = form?.querySelector<HTMLElement>('[data-upgrade-breakdown]');
    const total = form?.querySelector<HTMLElement>('[data-upgrade-total]');
    if (!form || !input || !preview || !breakdown || !total) return;
    const min = Number(input.min);
    const max = Number(input.max);
    const steps = form.querySelectorAll<HTMLButtonElement>('[data-branch-step]');

    const render = () => {
        const period = form.querySelector<HTMLInputElement>('input[name="period"]:checked')?.value ?? 'tahunan';
        const price = Number(form.dataset[period === 'bulanan' ? 'priceBulanan' : 'priceTahunan']);
        const n = Math.trunc(Number(input.value));
        const valid = Number.isFinite(n) && n >= min && n <= max;
        preview.hidden = !valid;
        if (valid) {
            breakdown.textContent = `${formatRupiah(price)} × ${n} cabang`;
            total.textContent = formatRupiah(price * n);
        }
        steps.forEach((btn) => {
            btn.disabled = btn.dataset.branchStep === '-1' ? n <= min : n >= max;
        });
    };

    steps.forEach((btn) => {
        btn.classList.replace('hidden', 'inline-flex');
        btn.addEventListener('click', () => {
            const next = Math.trunc(Number(input.value) || min) + Number(btn.dataset.branchStep);
            input.value = String(Math.min(max, Math.max(min, next)));
            render();
        });
    });
    form.addEventListener('input', render);
    form.addEventListener('change', render);
    render();
}

function initPrintButtons(): void {
    document.addEventListener('click', (event) => {
        const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('[data-print-receipt]');
        if (!btn) return;
        window.print();
    });
}

initWizardStep1();
initWizardStep2();
initWizardStep3();
initDashboardDrawer();
initShopLightbox();
initMapEmbed();
initSectionNav();
initOnlineOrderForm();
initIncomingPriceToggle();
initOrderBulkBar();
initStaffOrderForm();
initPaymentDialogs();
initPrintButtons();
initUpgradeForm();
initProFeatures();
initLanding();
