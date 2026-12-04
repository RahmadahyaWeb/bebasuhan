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

initWizardStep1();
initWizardStep2();
initWizardStep3();
