const CUSTOM_CSS_STYLE_ID = 'user-custom-css';

/** Applies user-provided CSS after the bundled application styles. */
export function applyCustomCss(css: string): void {
    let style = document.getElementById(CUSTOM_CSS_STYLE_ID) as HTMLStyleElement | null;
    if (!style) {
        style = document.createElement('style');
        style.id = CUSTOM_CSS_STYLE_ID;
        document.head.append(style);
    }
    style.textContent = css;
}

export function removeCustomCss(): void {
    document.getElementById(CUSTOM_CSS_STYLE_ID)?.remove();
}
