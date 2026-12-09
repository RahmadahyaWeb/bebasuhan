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
        const inputsWrap = row.querySelector<HTMLElement>('[data-hour-inputs]');
        const closedLabel = row.querySelector<HTMLElement>('[data-hour-closed]');
        const times = row.querySelectorAll<HTMLInputElement>('[data-hour-time]');
        if (!toggle) return;

        const sync = () => {
            times.forEach((input) => {
                input.disabled = !toggle.checked;
            });
            inputsWrap?.classList.toggle('hidden', !toggle.checked);
            closedLabel?.classList.toggle('hidden', toggle.checked);
        };

        toggle.addEventListener('change', sync);
    });

    const qrisFile = document.querySelector<HTMLInputElement>('[data-qris-file]');
    const qrisLabel = document.querySelector<HTMLElement>('[data-qris-file-name]');
    qrisFile?.addEventListener('change', () => {
        if (qrisLabel) qrisLabel.textContent = qrisFile.files?.[0]?.name || 'Pilih foto atau ambil gambar';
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

    const sampleBox = form.querySelector<HTMLElement>('[data-sample-box]');

    const updateRowFeedback = (row: HTMLElement) => {
        const priceEl = row.querySelector<HTMLInputElement>('input[name$="[price]"]');
        const rupiahEl = row.querySelector<HTMLElement>('[data-row-rupiah]');
        if (!rupiahEl || !priceEl) return;
        const digits = priceEl.value.replace(/\D/g, '');
        if (!digits) {
            rupiahEl.textContent = '';
            rupiahEl.classList.add('hidden');
            return;
        }
        rupiahEl.textContent = formatRupiah(Number(digits));
        rupiahEl.classList.remove('hidden');
    };

    const syncSampleVisibility = () => {
        if (!sampleBox) return;
        const rows = container.querySelectorAll<HTMLElement>('[data-service-row]');
        const hasContent = Array.from(rows).some((row) => {
            const nameVal = row.querySelector<HTMLInputElement>('input[name$="[name]"]')?.value.trim() ?? '';
            const priceVal = row.querySelector<HTMLInputElement>('input[name$="[price]"]')?.value.trim() ?? '';
            return nameVal !== '' || priceVal !== '';
        });
        sampleBox.classList.toggle('hidden', hasContent);
    };

    const reindex = () => {
        const rows = container.querySelectorAll<HTMLElement>('[data-service-row]');
        const canRemove = rows.length > 1;
        rows.forEach((row, index) => {
            const label = row.querySelector<HTMLElement>('[data-row-label]');
            if (label) label.textContent = `Layanan ${index + 1}`;
            const removeBtn = row.querySelector<HTMLButtonElement>('[data-remove-service]');
            if (removeBtn) {
                removeBtn.classList.toggle('hidden', !canRemove);
                removeBtn.setAttribute('aria-label', `Hapus layanan ${index + 1}`);
            }
            const nameEl = row.querySelector<HTMLInputElement>('input[name$="[name]"]');
            const priceEl = row.querySelector<HTMLInputElement>('input[name$="[price]"]');
            const daysEl = row.querySelector<HTMLInputElement>('input[name$="[est_days]"]');
            if (nameEl) {
                nameEl.name = `services[${index}][name]`;
                nameEl.setAttribute('aria-label', `Nama layanan ${index + 1}`);
            }
            if (priceEl) {
                priceEl.name = `services[${index}][price]`;
                priceEl.setAttribute('aria-label', `Harga layanan ${index + 1}`);
            }
            if (daysEl) {
                daysEl.name = `services[${index}][est_days]`;
                daysEl.setAttribute('aria-label', `Estimasi hari layanan ${index + 1}`);
            }
            updateRowFeedback(row);
        });
        syncSampleVisibility();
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

    container.addEventListener('input', (event) => {
        const target = event.target as HTMLInputElement | null;
        if (!target) return;
        if (target.matches('input[name$="[price]"], input[name$="[est_days]"]')) {
            const digits = target.value.replace(/\D/g, '');
            if (target.value !== digits) target.value = digits;
        }
        const row = target.closest<HTMLElement>('[data-service-row]');
        if (row) updateRowFeedback(row);
        syncSampleVisibility();
    });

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

    reindex();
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

            const addBtn = card.querySelector<HTMLButtonElement>('[data-qty-add]');
            const stepper = card.querySelector<HTMLElement>('[data-qty-stepper]');
            const display = card.querySelector<HTMLElement>('[data-qty-display]');
            if (display) display.textContent = String(qty);
            if (addBtn) {
                addBtn.classList.toggle('hidden', qty > 0);
                addBtn.classList.toggle('inline-flex', qty === 0);
            }
            if (stepper) {
                stepper.classList.toggle('hidden', qty === 0);
                stepper.classList.toggle('flex', qty > 0);
            }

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
        const addBtn = card.querySelector<HTMLButtonElement>('[data-qty-add]');
        const dec = card.querySelector<HTMLButtonElement>('[data-qty-dec]');
        const inc = card.querySelector<HTMLButtonElement>('[data-qty-inc]');
        addBtn?.addEventListener('click', () => {
            if (!input) return;
            input.value = '1';
            computeState();
        });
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

// Order masuk: search + delivery filter, price-change form with client checks, reject dialog (Next IncomingOrders).
function initIncomingOrders(): void {
    const root = document.querySelector<HTMLElement>('[data-incoming-orders]');
    if (!root) return;

    const rows = Array.from(root.querySelectorAll<HTMLElement>('[data-io-row]'));
    const list = root.querySelector<HTMLElement>('[data-io-list]');
    const search = root.querySelector<HTMLInputElement>('[data-io-search]');
    const clearSearch = root.querySelector<HTMLButtonElement>('[data-io-clear]');
    const chips = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-io-filter]'));
    const empty = root.querySelector<HTMLElement>('[data-io-empty]');
    const emptyTitle = root.querySelector<HTMLElement>('[data-io-empty-title]');
    let delivery = 'semua';

    const render = () => {
        const q = (search?.value ?? '').trim().toLowerCase();
        const digits = q.replace(/[\s-]/g, '');
        chips.forEach((c) => c.setAttribute('aria-pressed', String(c.dataset.ioFilter === delivery)));
        if (clearSearch) clearSearch.hidden = !search?.value;
        rows.forEach((row) => {
            const d = row.dataset;
            const phone = d.phone ?? '';
            const hit =
                !q ||
                (d.code ?? '').toLowerCase().includes(q) ||
                (d.name ?? '').toLowerCase().includes(q) ||
                (digits !== '' && (phone.includes(digits) || `0${phone.slice(2)}`.includes(digits))) ||
                (d.items ?? '').toLowerCase().includes(q);
            row.hidden = !hit || (delivery !== 'semua' && d.delivery !== delivery);
        });
        const visible = rows.filter((r) => !r.hidden).length;
        if (list) list.hidden = visible === 0;
        if (empty) empty.hidden = visible > 0;
        if (emptyTitle) {
            emptyTitle.textContent = q
                ? `Tidak ada order masuk yang cocok dengan “${search?.value.trim()}”`
                : 'Tidak ada order masuk di filter ini';
        }
    };

    search?.addEventListener('input', render);
    clearSearch?.addEventListener('click', () => {
        if (search) search.value = '';
        render();
        search?.focus();
    });
    chips.forEach((chip) =>
        chip.addEventListener('click', () => {
            delivery = chip.dataset.ioFilter ?? 'semua';
            render();
        }),
    );
    root.querySelector('[data-io-reset]')?.addEventListener('click', () => {
        if (search) search.value = '';
        delivery = 'semua';
        render();
    });

    root.querySelectorAll<HTMLFormElement>('[data-io-accept]').forEach((form) => {
        const change = form.querySelector<HTMLInputElement>('[data-io-change]');
        const panel = form.querySelector<HTMLElement>('[data-io-price]');
        const toggle = form.querySelector<HTMLButtonElement>('[data-io-toggle]');
        const submit = form.querySelector<HTMLButtonElement>('[data-io-submit]');
        const subtotal = form.querySelector<HTMLInputElement>('[data-io-subtotal]');
        const reason = form.querySelector<HTMLInputElement>('[data-io-reason]');
        const preview = form.querySelector<HTMLElement>('[data-io-preview]');
        const fees = { pickup: Number(form.dataset.pickupFee), discount: Number(form.dataset.discount) };

        const setError = (field: 'subtotal' | 'reason', message: string) => {
            const el = form.querySelector<HTMLElement>(`[data-io-err="${field}"]`);
            const input = field === 'subtotal' ? subtotal : reason;
            if (el) {
                el.textContent = message;
                el.hidden = message === '';
            }
            if (message) input?.setAttribute('aria-invalid', 'true');
            else input?.removeAttribute('aria-invalid');
        };
        const isOpen = () => change?.value === 'true';
        const updatePreview = () => {
            const raw = subtotal?.value.trim() ?? '';
            const n = Number(raw);
            const total =
                isOpen() && raw !== '' && Number.isInteger(n) && n >= 0
                    ? Math.max(0, n - fees.discount) + fees.pickup
                    : Number(form.dataset.total);
            if (preview) preview.textContent = formatRupiah(total);
        };

        toggle?.addEventListener('click', () => {
            const open = !isOpen();
            if (change) change.value = String(open);
            if (panel) panel.hidden = !open;
            toggle.textContent = open ? 'Pakai harga awal' : 'Ubah harga';
            toggle.setAttribute('aria-expanded', String(open));
            if (submit) submit.textContent = open ? 'Terima dengan harga baru' : 'Terima order';
            setError('subtotal', '');
            setError('reason', '');
            updatePreview();
        });
        subtotal?.addEventListener('input', () => {
            setError('subtotal', '');
            updatePreview();
        });
        reason?.addEventListener('input', () => setError('reason', ''));

        form.addEventListener('submit', (event) => {
            if (!isOpen()) return;
            const raw = subtotal?.value.trim() ?? '';
            const n = Number(raw);
            const text = reason?.value.trim() ?? '';
            const badSubtotal = !raw || !Number.isInteger(n) || n < 0 || n > 100_000_000;
            const badReason = text.length < 3 || text.length > 200;
            setError('subtotal', badSubtotal ? 'Isi harga baru dalam rupiah.' : '');
            setError('reason', badReason ? 'Tulis alasan perubahan harga (3–200 karakter).' : '');
            if (badSubtotal || badReason) event.preventDefault();
        });
        updatePreview();
    });

    const dialog = root.querySelector<HTMLDialogElement>('[data-io-reject-dialog]');
    const rejectForm = root.querySelector<HTMLFormElement>('[data-io-reject-form]');
    root.addEventListener('click', (event) => {
        const btn = (event.target as HTMLElement).closest<HTMLElement>('[data-io-reject]');
        if (!btn || !dialog || !rejectForm) return;
        rejectForm.action = `/order/${btn.dataset.ioReject}/tolak`;
        dialog.querySelector('[data-io-reject-code]')!.textContent = btn.dataset.code ?? '';
        rejectForm.querySelector('textarea')!.value = '';
        dialog.showModal();
    });
    dialog?.addEventListener('click', (event) => {
        if (event.target === dialog || (event.target as HTMLElement).closest('[data-dialog-close]')) dialog.close();
    });
}

const AO_STATE_KEY = 'ao-view';

// Client filter, search, sort, selection, bulk bar, row menu and detail drawer of Order aktif (Next ActiveOrders).
function initActiveOrders(): void {
    const root = document.querySelector<HTMLElement>('[data-active-orders]');
    if (!root) return;

    const list = root.querySelector<HTMLElement>('[data-ao-list]');
    const rows = Array.from(root.querySelectorAll<HTMLElement>('[data-ao-row]'));
    const search = root.querySelector<HTMLInputElement>('[data-ao-search]');
    const clearSearch = root.querySelector<HTMLButtonElement>('[data-ao-clear]');
    const sortSelect = root.querySelector<HTMLSelectElement>('[data-ao-sort]');
    const selectAll = root.querySelector<HTMLButtonElement>('[data-ao-select-all]');
    const chips = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-ao-filter]'));
    const chipScroller = root.querySelector<HTMLElement>('[data-ao-chips]');
    const chipFade = root.querySelector<HTMLElement>('[data-ao-chips-fade]');
    const empty = root.querySelector<HTMLElement>('[data-ao-empty]');
    const emptyTitle = root.querySelector<HTMLElement>('[data-ao-empty-title]');
    const resetBtn = root.querySelector<HTMLButtonElement>('[data-ao-reset]');
    const bulk = root.querySelector<HTMLFormElement>('[data-ao-bulk]');
    const bulkIds = root.querySelector<HTMLElement>('[data-ao-bulk-ids]');
    const bulkCount = root.querySelector<HTMLElement>('[data-ao-bulk-count]');
    const bulkTarget = root.querySelector<HTMLSelectElement>('[data-ao-bulk-target]');
    const cancelDialog = root.querySelector<HTMLDialogElement>('[data-ao-cancel-dialog]');
    const cancelForm = root.querySelector<HTMLFormElement>('[data-ao-cancel-form]');

    const initialFilter = chips.find((c) => c.getAttribute('aria-pressed') === 'true')?.dataset.aoFilter ?? 'semua';
    const saved = (() => {
        try {
            return JSON.parse(sessionStorage.getItem(AO_STATE_KEY) ?? 'null') as {
                filter: string;
                query: string;
                sort: string;
            } | null;
        } catch {
            return null;
        }
    })();
    let filter = initialFilter !== 'semua' || !saved ? initialFilter : saved.filter;
    if (!chips.some((c) => c.dataset.aoFilter === filter)) filter = 'semua';
    if (search && !search.value && saved?.query) search.value = saved.query;
    if (sortSelect && saved?.sort) sortSelect.value = saved.sort;
    const selected = new Set<string>();

    const matches = (row: HTMLElement, query: string): boolean => {
        const q = query.trim().toLowerCase();
        if (!q) return true;
        const d = row.dataset;
        if ((d.code ?? '').toLowerCase().includes(q) || (d.name ?? '').toLowerCase().includes(q)) return true;
        const digits = q.replace(/[\s-]/g, '');
        const phone = d.phone ?? '';
        if (digits && (phone.includes(digits) || `0${phone.slice(2)}`.includes(digits))) return true;
        return (d.items ?? '').toLowerCase().includes(q);
    };

    const visibleRows = () => rows.filter((r) => !r.hidden);

    const render = () => {
        const query = search?.value ?? '';
        sessionStorage.setItem(AO_STATE_KEY, JSON.stringify({ filter, query, sort: sortSelect?.value ?? 'terbaru' }));
        chips.forEach((c) => c.setAttribute('aria-pressed', String(c.dataset.aoFilter === filter)));
        if (clearSearch) clearSearch.hidden = query === '';

        rows.forEach((row) => {
            const inFilter =
                filter === 'semua' ||
                (filter === 'terlambat' ? row.dataset.overdue === 'true' : row.dataset.status === filter);
            row.hidden = !(inFilter && matches(row, query));
        });

        const sort = sortSelect?.value ?? 'terbaru';
        let ordered = [...rows];
        if (sort === 'terlama') ordered.reverse();
        if (sort === 'deadline') {
            ordered = ordered.sort((a, b) => {
                const ea = a.dataset.est ?? '';
                const eb = b.dataset.est ?? '';
                if (!ea && !eb) return 0;
                if (!ea) return 1;
                if (!eb) return -1;
                return ea.localeCompare(eb);
            });
        }
        list?.append(...ordered);

        const visible = visibleRows();
        if (list) list.hidden = visible.length === 0;
        if (empty) empty.hidden = visible.length > 0;
        if (emptyTitle) {
            emptyTitle.textContent = query.trim()
                ? `Tidak ada order yang cocok dengan “${query.trim()}”`
                : 'Tidak ada order di filter ini';
        }
        if (resetBtn) resetBtn.hidden = filter === 'semua' && query.trim() === '';
        syncSelection();
    };

    const syncSelection = () => {
        rows.forEach((row) => {
            const on = selected.has(row.dataset.id ?? '');
            row.toggleAttribute('data-selected', on);
            const box = row.querySelector<HTMLInputElement>('[data-ao-check]');
            if (box) box.checked = on;
        });
        const visible = visibleRows();
        const allVisible = visible.length > 0 && visible.every((r) => selected.has(r.dataset.id ?? ''));
        if (selectAll) {
            selectAll.hidden = visible.length === 0;
            selectAll.textContent = allVisible ? 'Batal pilih' : 'Pilih semua';
        }
        root.toggleAttribute('data-has-selection', selected.size > 0);
        if (bulk) bulk.hidden = selected.size === 0;
        if (bulkCount) bulkCount.textContent = String(selected.size);
        bulkIds?.replaceChildren(...[...selected].map((id) => hiddenInput('order_ids[]', id)));
    };

    // One shared stage among the picked orders suggests its next stage as the bulk target.
    const suggestTarget = () => {
        const picked = rows.filter((r) => selected.has(r.dataset.id ?? ''));
        if (picked.length === 0 || !bulkTarget) return;
        if (new Set(picked.map((r) => r.dataset.status)).size === 1 && picked[0].dataset.next) {
            bulkTarget.value = picked[0].dataset.next;
        }
    };

    search?.addEventListener('input', render);
    root.querySelector('[data-ao-toolbar]')?.addEventListener('submit', (event) => event.preventDefault());
    clearSearch?.addEventListener('click', () => {
        if (search) search.value = '';
        render();
        search?.focus();
    });
    sortSelect?.addEventListener('change', render);
    chips.forEach((chip) =>
        chip.addEventListener('click', () => {
            filter = chip.dataset.aoFilter ?? 'semua';
            render();
        }),
    );
    resetBtn?.addEventListener('click', () => {
        filter = 'semua';
        if (search) search.value = '';
        render();
    });
    selectAll?.addEventListener('click', () => {
        const visible = visibleRows().map((r) => r.dataset.id ?? '');
        const allOn = visible.every((id) => selected.has(id));
        visible.forEach((id) => (allOn ? selected.delete(id) : selected.add(id)));
        if (!allOn) suggestTarget();
        syncSelection();
    });
    root.addEventListener('change', (event) => {
        const box = (event.target as HTMLElement).closest<HTMLInputElement>('[data-ao-check]');
        if (!box) return;
        if (box.checked) selected.add(box.value);
        else selected.delete(box.value);
        suggestTarget();
        syncSelection();
    });
    root.querySelector('[data-ao-bulk-clear]')?.addEventListener('click', () => {
        selected.clear();
        syncSelection();
    });

    const openCancel = (ids: string[], label: string) => {
        if (!cancelDialog || !cancelForm) return;
        cancelDialog.querySelector('[data-ao-cancel-label]')!.textContent = label;
        const holder = cancelForm.querySelector<HTMLElement>('[data-ao-cancel-ids]');
        if (ids.length === 1) {
            cancelForm.action = `/order/${ids[0]}/status`;
            holder?.replaceChildren();
        } else {
            cancelForm.action = '/order/status-bulk';
            holder?.replaceChildren(...ids.map((id) => hiddenInput('order_ids[]', id)));
        }
        cancelDialog.showModal();
    };

    bulk?.addEventListener('submit', (event) => {
        if (bulkTarget?.value !== 'batal') return;
        event.preventDefault();
        openCancel([...selected], `${selected.size} order terpilih`);
    });

    const closeMenus = (except?: Element) => {
        root.querySelectorAll<HTMLElement>('[data-ao-menu]').forEach((menu) => {
            if (menu.parentElement === except) return;
            menu.hidden = true;
            menu.parentElement?.querySelector('[data-ao-menu-btn]')?.setAttribute('aria-expanded', 'false');
        });
    };

    root.addEventListener('click', (event) => {
        const target = event.target as HTMLElement;

        const menuBtn = target.closest<HTMLButtonElement>('[data-ao-menu-btn]');
        if (menuBtn) {
            const menuRoot = menuBtn.parentElement!;
            const menu = menuRoot.querySelector<HTMLElement>('[data-ao-menu]')!;
            closeMenus(menuRoot);
            const opening = menu.hidden;
            // Below the trigger like the Next menu, flipped up only when it would not fit.
            menu.hidden = false;
            const spaceBelow = window.innerHeight - menuBtn.getBoundingClientRect().bottom;
            menu.toggleAttribute('data-below', spaceBelow > menu.offsetHeight + 12);
            // When the button wraps to the row start, a right-anchored menu spills off the left edge.
            menu.toggleAttribute('data-start', menuBtn.getBoundingClientRect().right < menu.offsetWidth + 8);
            menu.hidden = !opening;
            menuBtn.setAttribute('aria-expanded', String(opening));
            if (opening) menu.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
            return;
        }
        if (target.closest('[role="menuitem"]')) closeMenus();

        const cancelBtn = target.closest<HTMLElement>('[data-ao-cancel]');
        if (cancelBtn) {
            openCancel([cancelBtn.dataset.aoCancel ?? ''], cancelBtn.dataset.label ?? '');
            return;
        }
    });

    document.addEventListener('click', (event) => {
        if (!(event.target as HTMLElement).closest('[data-ao-menu-root]')) closeMenus();
    });
    document.addEventListener('keydown', (event) => {
        if (event.key === 'Escape') closeMenus();
    });

    cancelDialog?.addEventListener('click', (event) => {
        if (event.target === cancelDialog || (event.target as HTMLElement).closest('[data-dialog-close]'))
            cancelDialog.close();
    });
    wireOrderDrawer(root);

    render();
    wireScrollFade(chipScroller, chipFade);
}

// Detail drawer + cash-confirm dialog shared by Order aktif and Selesai; `data-cash-from` picks the return page.
function wireOrderDrawer(root: HTMLElement): void {
    const drawer = root.querySelector<HTMLDialogElement>('[data-ao-drawer]');
    const drawerBody = root.querySelector<HTMLElement>('[data-ao-drawer-body]');
    const cashDialog = root.querySelector<HTMLDialogElement>('[data-ao-cash-dialog]');
    const cashForm = root.querySelector<HTMLFormElement>('[data-ao-cash-form]');

    root.addEventListener('click', (event) => {
        const target = event.target as HTMLElement;
        const detailBtn = target.closest<HTMLElement>('[data-ao-detail]');
        if (detailBtn && drawer && drawerBody) {
            const tpl = root.querySelector<HTMLTemplateElement>(`[data-ao-detail-tpl="${detailBtn.dataset.aoDetail}"]`);
            if (!tpl) return;
            drawerBody.replaceChildren(tpl.content.cloneNode(true));
            drawer.showModal();
            return;
        }
        if (target.closest('[data-ao-drawer-close]')) {
            drawer?.close();
            return;
        }
        const cashBtn = target.closest<HTMLElement>('[data-ao-cash]');
        if (cashBtn && cashDialog && cashForm) {
            drawer?.close();
            cashForm.action = `/pembayaran/${cashBtn.dataset.aoCash}/tunai?from=${root.dataset.cashFrom ?? 'order'}`;
            const fill = (sel: string, value?: string) => {
                const el = cashDialog.querySelector(sel);
                if (el) el.textContent = value ?? '';
            };
            fill('[data-ao-cash-code]', cashBtn.dataset.code);
            fill('[data-ao-cash-name]', cashBtn.dataset.name);
            fill('[data-ao-cash-total]', cashBtn.dataset.total);
            cashDialog.showModal();
        }
    });

    [drawer, cashDialog].forEach((dialog) => {
        dialog?.addEventListener('click', (event) => {
            if (event.target === dialog || (event.target as HTMLElement).closest('[data-dialog-close]')) dialog.close();
        });
    });
}

// Order selesai: search + final-status chips, drawer and cash confirm (Next ClosedOrders).
function initClosedOrders(): void {
    const root = document.querySelector<HTMLElement>('[data-closed-orders]');
    if (!root) return;
    const rows = Array.from(root.querySelectorAll<HTMLElement>('[data-co-row]'));
    const list = root.querySelector<HTMLElement>('[data-co-list]');
    const empty = root.querySelector<HTMLElement>('[data-co-empty]');
    const search = root.querySelector<HTMLInputElement>('[data-co-search]');
    const clearSearch = root.querySelector<HTMLButtonElement>('[data-co-clear]');
    const chips = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-co-filter]'));
    let filter = 'semua';

    const render = () => {
        const q = (search?.value ?? '').trim().toLowerCase();
        const digits = q.replace(/[\s-]/g, '');
        if (clearSearch) clearSearch.hidden = !search?.value;
        chips.forEach((c) => c.setAttribute('aria-selected', String(c.dataset.coFilter === filter)));
        rows.forEach((row) => {
            const d = row.dataset;
            const phone = d.phone ?? '';
            const hit =
                !q ||
                (d.code ?? '').toLowerCase().includes(q) ||
                (d.name ?? '').toLowerCase().includes(q) ||
                (digits !== '' && (phone.includes(digits) || `0${phone.slice(2)}`.includes(digits))) ||
                (d.items ?? '').toLowerCase().includes(q);
            row.hidden = !hit || (filter !== 'semua' && d.status !== filter);
        });
        const visible = rows.some((r) => !r.hidden);
        if (list) list.hidden = !visible;
        if (empty) empty.hidden = visible;
    };

    search?.addEventListener('input', render);
    clearSearch?.addEventListener('click', () => {
        if (search) search.value = '';
        render();
        search?.focus();
    });
    chips.forEach((chip) =>
        chip.addEventListener('click', () => {
            filter = chip.dataset.coFilter ?? 'semua';
            render();
        }),
    );
    wireOrderDrawer(root);
    wireScrollFade(root.querySelector('[data-co-chips]'), root.querySelector('[data-co-fade]'));
    render();
}

// Edge gradient on a horizontal chip row while more chips sit off to the right (Next useCanScrollRight).
function wireScrollFade(scroller: HTMLElement | null, fade: HTMLElement | null): void {
    if (!scroller || !fade) return;
    const update = () => {
        fade.hidden = scroller.scrollLeft + scroller.clientWidth >= scroller.scrollWidth - 1;
    };
    scroller.addEventListener('scroll', update, { passive: true });
    window.addEventListener('resize', update);
    update();
}

function hiddenInput(name: string, value: string): HTMLInputElement {
    const input = document.createElement('input');
    input.type = 'hidden';
    input.name = name;
    input.value = value;
    return input;
}

// Same rule as the Next app's lib/phone.ts: Indonesian mobile → 628xxxxxxxxx, else null.
function normalizeWhatsapp(input: string): string | null {
    let d = input.replace(/[^\d+]/g, '').replace(/^\+/, '');
    if (d.startsWith('0')) d = `62${d.slice(1)}`;
    else if (d.startsWith('8')) d = `62${d}`;
    return /^628\d{7,11}$/.test(d) ? d : null;
}

// Port of the Next app's lib/client-image.ts: downscale camera photos before upload.
async function shrinkImageFile(file: File): Promise<File> {
    if (!file.type.startsWith('image/') || typeof createImageBitmap !== 'function') return file;
    try {
        const bitmap = await createImageBitmap(file);
        const largest = Math.max(bitmap.width, bitmap.height);
        const scale = largest > 1280 ? 1280 / largest : 1;
        const canvas = document.createElement('canvas');
        canvas.width = Math.max(1, Math.round(bitmap.width * scale));
        canvas.height = Math.max(1, Math.round(bitmap.height * scale));
        const ctx = canvas.getContext('2d');
        if (!ctx) {
            bitmap.close();
            return file;
        }
        ctx.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
        bitmap.close();
        const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.8));
        if (!blob || blob.size >= file.size) return file;
        const baseName = file.name.replace(/\.[^.]+$/, '') || 'photo';
        return new File([blob], `${baseName}.jpg`, { type: 'image/jpeg', lastModified: file.lastModified });
    } catch {
        return file;
    }
}

function initStaffOrderForm(): void {
    const form = document.querySelector<HTMLFormElement>('[data-staff-order-form]');
    const list = form?.querySelector<HTMLElement>('[data-pair-list]');
    const template = form?.querySelector<HTMLTemplateElement>('[data-pair-template]');
    if (!form || !list || !template) return;

    const q = <T extends HTMLElement>(selector: string) => form.querySelector<T>(selector);
    const phoneInput = q<HTMLInputElement>('[data-staff-phone]');
    const nameInput = q<HTMLInputElement>('[data-staff-name]');
    const noteInput = q<HTMLInputElement>('[data-staff-note]');
    const lookupPending = q('[data-lookup-pending]');
    const lookupMatch = q('[data-lookup-match]');
    const lookupName = q('[data-lookup-name]');
    const addBtn = q<HTMLButtonElement>('[data-add-pair]');
    const resetBtn = q<HTMLButtonElement>('[data-reset-pairs]');
    const countEl = q('[data-pair-count]');
    const pairsErr = q('#pairs-err');
    const summaryEl = q('[data-staff-summary]');
    const totalEl = q('[data-staff-total]');
    const submitBtn = q<HTMLButtonElement>('[data-staff-submit]');
    const voucherInput = q<HTMLInputElement>('[data-voucher-input]');
    const voucherApply = q<HTMLButtonElement>('[data-voucher-apply]');
    const voucherMsg = q('[data-voucher-msg]');
    const voucherCode = q<HTMLInputElement>('[data-voucher-code]');
    const maxPairs = Math.max(1, Number(form.dataset.maxPairs ?? 30));

    let applied: { code: string; discount: number; subtotal: number } | null = null;
    let voucherError = voucherMsg?.textContent?.trim() ?? '';
    let shrinking = 0;
    let lookupSeq = 0;
    let lookupTimer: ReturnType<typeof setTimeout> | null = null;

    const cards = () => Array.from(list.querySelectorAll<HTMLElement>('[data-pair-card]'));
    const pressedChips = (card: HTMLElement) =>
        Array.from(card.querySelectorAll<HTMLElement>('[data-service-chip][aria-pressed="true"]'));

    const setError = (input: HTMLInputElement | null, errEl: HTMLElement | null, message: string) => {
        if (errEl) {
            errEl.textContent = message;
            errEl.hidden = !message;
        }
        if (!input) return;
        if (message) {
            input.setAttribute('aria-invalid', 'true');
            if (errEl?.id) input.setAttribute('aria-describedby', errEl.id);
        } else {
            input.removeAttribute('aria-invalid');
            input.removeAttribute('aria-describedby');
        }
    };
    const phoneErr = q('#staff-phone-err');
    const nameErr = q('#staff-name-err');
    const noteErr = q('#staff-note-err');

    const render = () => {
        const all = cards();
        let subtotal = 0;
        all.forEach((card, idx) => {
            const n = idx + 1;
            const price = pressedChips(card).reduce((sum, chip) => sum + Number(chip.dataset.servicePrice ?? 0), 0);
            subtotal += price;

            const title = card.querySelector<HTMLElement>('[data-pair-title]');
            if (title) title.textContent = `Pasang ${n}`;
            const priceEl = card.querySelector<HTMLElement>('[data-pair-price]');
            if (priceEl) {
                priceEl.textContent = formatRupiah(price);
                priceEl.hidden = price === 0;
            }
            const remove = card.querySelector<HTMLButtonElement>('[data-remove-pair]');
            if (remove) {
                remove.hidden = all.length <= 1;
                remove.setAttribute('aria-label', `Hapus pasang ${n}`);
            }
            card.querySelector('[data-pair-services]')?.setAttribute('aria-label', `Layanan pasang ${n}`);
            const note = card.querySelector<HTMLInputElement>('[data-pair-note]');
            if (note) {
                note.id = `pair-note-${idx}`;
                note.name = `pairs[${idx}][condition_note]`;
                note.setAttribute('aria-label', `Catatan kondisi pasang ${n}`);
            }
            const photo = card.querySelector<HTMLInputElement>('[data-pair-photo]');
            if (photo) photo.name = `pairs[${idx}][photo]`;
            card.querySelector('[data-photo-preview]')?.setAttribute('alt', `Foto sebelum pasang ${n}`);
            card.querySelector('[data-photo-clear]')?.setAttribute('aria-label', `Hapus foto pasang ${n}`);
        });

        if (countEl) countEl.textContent = String(all.length);
        if (resetBtn) resetBtn.hidden = all.length <= 1;
        if (addBtn) addBtn.hidden = all.length >= maxPairs;

        const voucher = applied && applied.subtotal === subtotal ? applied : null;
        const total = Math.max(0, subtotal - (voucher?.discount ?? 0));
        if (summaryEl) summaryEl.textContent = `${all.length} pasang${voucher ? ' · voucher' : ''} · langsung diterima`;
        if (totalEl) totalEl.textContent = formatRupiah(total);
        if (voucherCode) voucherCode.value = voucher?.code ?? '';
        if (voucherMsg) {
            voucherMsg.textContent = voucher
                ? `Voucher ${voucher.code}: potongan ${formatRupiah(voucher.discount)}.`
                : applied
                  ? 'Layanan berubah. Ketuk Pakai lagi untuk cek ulang.'
                  : voucherError;
            voucherMsg.classList.toggle('text-foreground', Boolean(voucher));
            voucherMsg.classList.toggle('text-destructive', !voucher);
        }
        if (submitBtn) submitBtn.disabled = shrinking > 0;
    };

    const clearPhoto = (card: HTMLElement) => {
        const input = card.querySelector<HTMLInputElement>('[data-pair-photo]');
        const img = card.querySelector<HTMLImageElement>('[data-photo-preview]');
        const wrap = card.querySelector<HTMLElement>('[data-photo-wrap]');
        const label = card.querySelector<HTMLElement>('[data-photo-label]');
        if (input) input.value = '';
        if (img?.src.startsWith('blob:')) URL.revokeObjectURL(img.src);
        img?.removeAttribute('src');
        if (wrap) wrap.hidden = true;
        if (label) label.textContent = 'Foto sebelum';
    };

    const addPair = () => {
        if (cards().length >= maxPairs) return;
        const card = template.content.firstElementChild?.cloneNode(true);
        if (card) list.appendChild(card);
        render();
    };

    list.addEventListener('click', (event) => {
        const target = event.target as HTMLElement | null;
        const card = target?.closest<HTMLElement>('[data-pair-card]');
        if (!target || !card) return;
        const chip = target.closest<HTMLElement>('[data-service-chip]');
        if (chip) {
            chip.setAttribute('aria-pressed', chip.getAttribute('aria-pressed') === 'true' ? 'false' : 'true');
            setError(null, pairsErr, '');
            render();
        } else if (target.closest('[data-remove-pair]')) {
            if (cards().length <= 1) return;
            clearPhoto(card);
            card.remove();
            render();
        } else if (target.closest('[data-photo-clear]')) {
            clearPhoto(card);
        }
    });

    list.addEventListener('change', async (event) => {
        const input = event.target as HTMLInputElement | null;
        const card = input?.closest<HTMLElement>('[data-pair-card]');
        const file = input?.matches('[data-pair-photo]') ? input.files?.[0] : undefined;
        if (!input || !card || !file) return;
        const label = card.querySelector<HTMLElement>('[data-photo-label]');
        setError(null, pairsErr, '');
        shrinking += 1;
        if (label) label.textContent = 'Memperkecil…';
        render();

        const shrunk = await shrinkImageFile(file);
        if (shrunk !== file) {
            const transfer = new DataTransfer();
            transfer.items.add(shrunk);
            input.files = transfer.files;
        }
        const img = card.querySelector<HTMLImageElement>('[data-photo-preview]');
        if (img) {
            if (img.src.startsWith('blob:')) URL.revokeObjectURL(img.src);
            img.src = URL.createObjectURL(shrunk);
        }
        const wrap = card.querySelector<HTMLElement>('[data-photo-wrap]');
        if (wrap) wrap.hidden = false;
        if (label) label.textContent = 'Ganti foto sebelum';
        shrinking -= 1;
        render();
    });

    addBtn?.addEventListener('click', addPair);

    resetBtn?.addEventListener('click', () => {
        for (const card of cards()) {
            clearPhoto(card);
            card.remove();
        }
        for (const input of [phoneInput, nameInput, noteInput, voucherInput]) if (input) input.value = '';
        for (const [input, errEl] of [
            [phoneInput, phoneErr],
            [nameInput, nameErr],
            [noteInput, noteErr],
        ] as const)
            setError(input, errEl, '');
        setError(null, pairsErr, '');
        applied = null;
        voucherError = '';
        if (voucherApply) voucherApply.disabled = true;
        if (lookupPending) lookupPending.hidden = true;
        if (lookupMatch) lookupMatch.hidden = true;
        addPair();
    });

    phoneInput?.addEventListener('input', () => {
        setError(phoneInput, phoneErr, '');
        if (lookupTimer) clearTimeout(lookupTimer);
        const seq = ++lookupSeq;
        const normalized = normalizeWhatsapp(phoneInput.value);
        if (!normalized) {
            if (lookupMatch) lookupMatch.hidden = true;
            if (lookupPending) lookupPending.hidden = true;
            return;
        }
        if (lookupPending) lookupPending.hidden = false;
        if (lookupMatch) lookupMatch.hidden = true;
        lookupTimer = setTimeout(async () => {
            try {
                const res = await fetch(`/customers/lookup?phone=${encodeURIComponent(normalized)}`);
                const payload = (await res.json()) as { found: boolean; name?: string };
                if (seq !== lookupSeq) return;
                const found = payload.found && payload.name ? payload.name : null;
                if (found && nameInput) {
                    nameInput.value = found;
                    setError(nameInput, nameErr, '');
                }
                if (lookupName) lookupName.textContent = found ?? '';
                if (lookupMatch) lookupMatch.hidden = !found;
            } catch {
                if (seq === lookupSeq && lookupMatch) lookupMatch.hidden = true;
            } finally {
                if (seq === lookupSeq && lookupPending) lookupPending.hidden = true;
            }
        }, 300);
    });
    nameInput?.addEventListener('input', () => setError(nameInput, nameErr, ''));
    noteInput?.addEventListener('input', () => setError(noteInput, noteErr, ''));

    const applyVoucher = async () => {
        const code = voucherInput?.value.trim() ?? '';
        if (!code || !voucherApply) return;
        voucherApply.disabled = true;
        voucherApply.textContent = 'Mengecek…';
        voucherError = '';
        applied = null;
        render();
        try {
            const res = await fetch('/order/voucher', {
                method: 'POST',
                headers: { 'content-type': 'application/json', 'x-csrf-token': form.dataset.csrf ?? '' },
                body: JSON.stringify({
                    code,
                    service_ids: cards().map((card) =>
                        pressedChips(card).map((chip) => Number(chip.dataset.serviceId)),
                    ),
                    phone: phoneInput?.value ?? '',
                }),
            });
            const payload = (await res.json()) as {
                ok: boolean;
                code?: string;
                discount?: number;
                subtotal?: number;
                error?: string;
            };
            if (payload.ok) {
                applied = {
                    code: payload.code ?? code,
                    discount: payload.discount ?? 0,
                    subtotal: payload.subtotal ?? 0,
                };
            } else {
                voucherError = payload.error ?? 'Voucher tidak bisa dipakai.';
            }
        } catch {
            voucherError = 'Gagal mengecek voucher. Coba lagi.';
        }
        voucherApply.textContent = 'Pakai';
        voucherApply.disabled = !voucherInput?.value.trim();
        render();
    };
    voucherInput?.addEventListener('input', () => {
        applied = null;
        voucherError = '';
        if (voucherApply) voucherApply.disabled = !voucherInput.value.trim();
        render();
    });
    voucherInput?.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter') return;
        event.preventDefault();
        void applyVoucher();
    });
    voucherApply?.addEventListener('click', () => void applyVoucher());

    const focusFirstInvalid = () => {
        const first = [phoneErr, nameErr, pairsErr, noteErr].find((el) => el && !el.hidden);
        if (!first) return;
        const target =
            first === pairsErr ? first : (first.closest('label')?.querySelector<HTMLElement>('input') ?? first);
        target.scrollIntoView({ block: 'center' });
        target.focus({ preventScroll: true });
    };

    form.addEventListener('submit', (event) => {
        const all = cards();
        const name = nameInput?.value.trim() ?? '';
        const emptyPair = all.findIndex((card) => pressedChips(card).length === 0);
        const tooMany = all.some((card) => pressedChips(card).length > 10);
        setError(
            phoneInput,
            phoneErr,
            normalizeWhatsapp(phoneInput?.value ?? '')
                ? ''
                : 'Isi nomor WA pelanggan yang valid, misal 0812 3456 7890.',
        );
        setError(
            nameInput,
            nameErr,
            name.length < 2 || name.length > 100 ? 'Isi nama pelanggan (2–100 karakter).' : '',
        );
        setError(
            null,
            pairsErr,
            emptyPair >= 0
                ? `Pilih minimal satu layanan untuk pasang ${emptyPair + 1}.`
                : tooMany
                  ? 'Maksimal 10 layanan per pasang.'
                  : '',
        );
        setError(
            noteInput,
            noteErr,
            (noteInput?.value.trim().length ?? 0) > 500 ? 'Catatan maksimal 500 karakter.' : '',
        );
        if ([phoneErr, nameErr, pairsErr, noteErr].some((el) => el && !el.hidden) || shrinking > 0) {
            event.preventDefault();
            focusFirstInvalid();
            return;
        }

        form.querySelectorAll('[data-service-input]').forEach((el) => el.remove());
        all.forEach((card, idx) => {
            for (const chip of pressedChips(card)) {
                const input = hiddenInput(`pairs[${idx}][service_ids][]`, chip.dataset.serviceId ?? '');
                input.dataset.serviceInput = '';
                card.appendChild(input);
            }
        });
        if (submitBtn) {
            submitBtn.disabled = true;
            submitBtn.textContent = 'Menyimpan…';
        }
    });

    render();
    focusFirstInvalid();
}

// Next AfterPhotoManager: outline picker button over a hidden file input, with an inline "pick a photo first" error.
function initAfterPhotoForms(): void {
    document.querySelectorAll<HTMLFormElement>('[data-after-photo-form]').forEach((form) => {
        const input = form.querySelector<HTMLInputElement>('[data-after-photo-input]');
        const pick = form.querySelector<HTMLButtonElement>('[data-after-photo-pick]');
        const pickLabel = form.querySelector<HTMLElement>('[data-after-photo-pick-label]');
        const nameEl = form.querySelector<HTMLElement>('[data-after-photo-name]');
        const errEl = form.querySelector<HTMLElement>('[data-after-photo-err]');
        const submit = form.querySelector<HTMLButtonElement>('[data-after-photo-submit]');
        if (!input || !pick) return;

        const setError = (message: string) => {
            if (errEl) {
                errEl.textContent = message;
                errEl.hidden = !message;
            }
            if (message) {
                pick.setAttribute('aria-invalid', 'true');
                if (errEl?.id) pick.setAttribute('aria-describedby', errEl.id);
            } else {
                pick.removeAttribute('aria-invalid');
                pick.removeAttribute('aria-describedby');
            }
        };

        pick.addEventListener('click', () => input.click());
        input.addEventListener('change', () => {
            const name = input.files?.[0]?.name ?? null;
            if (pickLabel) pickLabel.textContent = name ? 'Ganti foto' : 'Pilih / ambil foto';
            if (nameEl) nameEl.textContent = name ?? 'JPG, PNG, atau WebP, maks 5 MB';
            if (name) setError('');
        });
        form.addEventListener('submit', (event) => {
            if (!input.files?.length) {
                event.preventDefault();
                setError('Pilih foto sesudah terlebih dahulu.');
                pick.focus();
                return;
            }
            setError('');
            const label = submit?.querySelector('span');
            if (submit) submit.disabled = true;
            if (label) label.textContent = 'Mengunggah...';
        });
    });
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
    const output = form?.querySelector<HTMLOutputElement>('[data-branch-output]');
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
        if (output) output.textContent = Number.isFinite(n) ? String(n) : String(min);
        preview.hidden = !valid;
        if (valid) {
            breakdown.textContent = `${formatRupiah(price)} × ${n} cabang`;
            total.textContent = formatRupiah(price * n);
        }
        steps.forEach((btn) => {
            btn.disabled = btn.dataset.branchStep === '-1' ? n <= min : n >= max;
        });
    };

    if (output) {
        input.type = 'hidden';
        output.classList.remove('hidden');
    }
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

function initPhotoInputs(): void {
    document.querySelectorAll<HTMLElement>('[data-photo-input]').forEach((root) => {
        const file = root.querySelector<HTMLInputElement>('[data-photo-file]');
        const preview = root.querySelector<HTMLImageElement>('[data-photo-preview]');
        const label = root.querySelector<HTMLElement>('[data-photo-label]');
        const removeWrap = root.querySelector<HTMLElement>('[data-photo-remove-wrap]');
        const removeCheck = root.querySelector<HTMLInputElement>('[data-photo-remove]');
        if (!file || !preview || !label) return;
        const initialSrc = preview.getAttribute('src') || '';
        let objectUrl: string | null = null;

        const sync = () => {
            const f = file.files?.[0];
            if (objectUrl) {
                URL.revokeObjectURL(objectUrl);
                objectUrl = null;
            }
            if (f) {
                objectUrl = URL.createObjectURL(f);
                preview.src = objectUrl;
                preview.hidden = false;
                if (removeCheck) removeCheck.checked = false;
                if (removeWrap) removeWrap.hidden = true;
                label.textContent = 'Ganti foto';
                return;
            }
            if (removeWrap) removeWrap.hidden = !initialSrc;
            const removed = Boolean(removeCheck?.checked);
            if (initialSrc && !removed) {
                preview.src = initialSrc;
                preview.hidden = false;
                label.textContent = 'Ganti foto';
            } else {
                preview.removeAttribute('src');
                preview.hidden = true;
                label.textContent = 'Pilih foto';
            }
        };

        file.addEventListener('change', sync);
        removeCheck?.addEventListener('change', sync);
    });
}

function initPrintButtons(): void {
    document.addEventListener('click', (event) => {
        const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('[data-print-receipt]');
        if (!btn) return;
        window.print();
    });
}

function initNavGroups(): void {
    document.querySelectorAll<HTMLButtonElement>('[data-nav-group]').forEach((btn) => {
        btn.addEventListener('click', () => {
            const list = document.getElementById(btn.getAttribute('aria-controls') ?? '');
            const open = btn.getAttribute('aria-expanded') !== 'true';
            btn.setAttribute('aria-expanded', String(open));
            if (list) list.hidden = !open;
        });
    });
}

// <details> popovers stay open until toggled; close them like a menu would.
function initPopovers(): void {
    const closeAll = (except?: Node) =>
        document.querySelectorAll<HTMLDetailsElement>('details[data-popover][open]').forEach((d) => {
            if (!except || !d.contains(except)) d.open = false;
        });
    document.addEventListener('click', (event) => closeAll(event.target as Node));
    document.addEventListener('keydown', (event) => {
        if (event.key !== 'Escape') return;
        const open = document.querySelector<HTMLDetailsElement>('details[data-popover][open]');
        if (!open) return;
        open.open = false;
        open.querySelector('summary')?.focus();
    });
}

type ToastVariant = 'success' | 'error' | 'info';

function armToast(el: HTMLElement): void {
    el.querySelector('[data-toast-close]')?.addEventListener('click', () => el.remove());
    if (el.dataset.variant !== 'error' && !('sticky' in el.dataset)) window.setTimeout(() => el.remove(), 4200);
}

// Same timing as the Next toaster: success/info close after 4.2s, errors and toasts with WA links stay; at most 3.
export function showToast(variant: ToastVariant, title: string): void {
    const viewport = document.querySelector<HTMLElement>('[data-toast-viewport]');
    const template = document.querySelector<HTMLTemplateElement>(`[data-toast-template="${variant}"]`);
    const el = template?.content.firstElementChild?.cloneNode(true) as HTMLElement | undefined;
    if (!viewport || !el) return;
    const titleEl = el.querySelector('p');
    if (titleEl) titleEl.textContent = title;
    viewport.prepend(el);
    while (viewport.children.length > 3) viewport.lastElementChild?.remove();
    armToast(el);
}

function initToasts(): void {
    document.querySelectorAll<HTMLElement>('[data-toast-viewport] [data-app-toast]').forEach(armToast);
}

initNavGroups();
initPopovers();
initToasts();
initWizardStep1();
initWizardStep2();
initWizardStep3();
initDashboardDrawer();
initShopLightbox();
initMapEmbed();
initSectionNav();
initOnlineOrderForm();
initIncomingOrders();
initActiveOrders();
initClosedOrders();
initStaffOrderForm();
initAfterPhotoForms();
initPaymentDialogs();
initPhotoInputs();
initPrintButtons();
initUpgradeForm();
initProFeatures();
initLanding();
