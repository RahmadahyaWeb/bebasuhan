// Progressive enhancement for the landing pages (bebasuhan.com). Without JavaScript every section
// is visible, the menu links are reachable from the footer, and the CTAs point at sign-up.

const reducedMotion = (): boolean => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

// Ask the dashboard host whether the visitor is signed in, then swap "Masuk" for "Buka dashboard".
function initSessionHint(root: HTMLElement): void {
    const appOrigin = root.dataset.appOrigin;
    if (!appOrigin) return;

    const apply = (signedIn: boolean): void => {
        root.querySelectorAll<HTMLElement>('[data-auth]').forEach((el) => {
            el.hidden = (el.dataset.auth === 'in') !== signedIn;
        });
        root.querySelectorAll<HTMLAnchorElement>('[data-signup-cta]').forEach((a) => {
            a.dataset.outHref ??= a.getAttribute('href') ?? '';
            a.dataset.outLabel ??= a.textContent ?? '';
            a.href = signedIn ? (a.dataset.inHref ?? '') : a.dataset.outHref;
            a.textContent = signedIn ? (a.dataset.inLabel ?? '') : a.dataset.outLabel;
        });
    };

    let inflight = false;
    const refresh = (): void => {
        if (inflight) return;
        inflight = true;
        fetch(`${appOrigin}/session-hint`, { credentials: 'include', cache: 'no-store' })
            .then((res) => (res.ok ? (res.json() as Promise<{ signedIn?: unknown }>) : { signedIn: false }))
            .then((data) => apply(data.signedIn === true))
            .catch(() => undefined)
            .finally(() => {
                inflight = false;
            });
    };

    refresh();
    window.addEventListener('focus', refresh);
    document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'visible') refresh();
    });
}

function initMenu(root: HTMLElement): void {
    const dialog = root.querySelector<HTMLDialogElement>('[data-menu]');
    const open = root.querySelector<HTMLButtonElement>('[data-menu-open]');
    if (!dialog || !open) return;
    open.addEventListener('click', () => dialog.showModal());
    dialog.querySelector('[data-menu-close]')?.addEventListener('click', () => dialog.close());
    dialog.querySelectorAll('a').forEach((a) => a.addEventListener('click', () => dialog.close()));
}

// Sections rise 32px and fade in once. They render visible and only hide after load when still
// below the fold, so nothing is stuck invisible and audits of the first screen see real colors.
function initReveal(root: HTMLElement): void {
    if (!('IntersectionObserver' in window)) return;
    const hidden = ['opacity-0', 'translate-y-8', 'motion-reduce:translate-y-0'];
    const io = new IntersectionObserver(
        (entries) => {
            for (const entry of entries) {
                if (!entry.isIntersecting) continue;
                entry.target.classList.remove(...hidden);
                io.unobserve(entry.target);
            }
        },
        { rootMargin: '0px 0px -10% 0px' },
    );
    root.querySelectorAll<HTMLElement>('[data-reveal]').forEach((el) => {
        if (el.getBoundingClientRect().top < window.innerHeight) return;
        el.classList.add(
            'transition-[opacity,transform]',
            'duration-700',
            'ease-base',
            'motion-reduce:transition-opacity',
            ...hidden,
        );
        io.observe(el);
    });
}

// Each tagline word goes from muted to full color as it crosses a line at 65% of the viewport.
// Words far below the fold stay full color until the section is about to scroll in.
function initTagline(root: HTMLElement): void {
    const el = root.querySelector<HTMLElement>('[data-tagline]');
    if (!el || reducedMotion()) return;
    const words = Array.from(el.querySelectorAll<HTMLElement>('[data-word]'));
    let frame = 0;
    let armed = false;
    const update = (): void => {
        frame = 0;
        if (!armed && el.getBoundingClientRect().top > window.innerHeight * 1.25) return;
        armed = true;
        const line = window.innerHeight * 0.65;
        const active = words.filter((w) => w.getBoundingClientRect().top < line).length;
        words.forEach((w, i) => w.classList.toggle('opacity-30', active < words.length && i >= active));
    };
    const onScroll = (): void => {
        if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
}

export function initLanding(): void {
    const root = document.querySelector<HTMLElement>('[data-landing]');
    if (!root) return;
    initSessionHint(root);
    initMenu(root);
    initReveal(root);
    initTagline(root);
}
