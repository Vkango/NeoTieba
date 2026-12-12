import { createApp, reactive } from "vue";
import { createPinia } from "pinia";
import piniaPluginPersistedstate from "pinia-plugin-persistedstate";
import App from "@/App.vue";
import { errorService, formatReport } from "@/core/error-service";
import { error as logError } from '@tauri-apps/plugin-log';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import pluginManager from '@/plugin/plugin-manager';
import { clipboardService } from "@/services/clipboard-service";
import { useSettingsStore } from '@/stores/settings';
// 图标字体随应用打包（原因见 global.css 的 .material-symbols-outlined）。
// 需在 global.css 之前导入：那里声明的 font-family 依赖此处的 @font-face。
import '@fontsource/material-symbols-outlined/400.css';
import "@/styles/global.css";
import { applyTheme, getStoredTheme } from "@/styles/theme";

applyTheme(getStoredTheme());

// Native macOS traffic lights occupy the upper-left titlebar area.
// Mark the document so the app chrome can reserve that space without
// changing the layout on other platforms.
const isMacOS = /Macintosh|Mac OS X/i.test(navigator.userAgent) || /Mac/i.test(navigator.platform);
document.documentElement.classList.toggle('macos', isMacOS);

const isTauri = '__TAURI_INTERNALS__' in window;
if (isTauri) {
    const appWindow = getCurrentWindow();
    appWindow.onFocusChanged(async ({ payload: focused }) => {
        if (focused) {
            try {
                const text = await readText();
                if (text) {
                    clipboardService.handle(text);
                }
            } catch (error) {
                // console.error("Failed to read clipboard:", error);
            }
        }
    });
}

const pinia = createPinia();
pinia.use(piniaPluginPersistedstate);

// Persist every captured error into the shared log file (same file as Rust logs).
errorService.addHandler(async (report) => {
    if (!('__TAURI_INTERNALS__' in window)) return;
    try {
        await logError(formatReport(report));
    } catch (e) {
        console.error('Failed to write error log:', e);
    }
});

// Catch errors outside Vue rendering: async callbacks and rejected promises.
// ResizeObserver 的“loop completed with undelivered notifications”是浏览器在同一帧内
// 观察目标尺寸被回调再次改动时的提示，下一帧会补发通知，不是真实错误，不进错误报告。
const isResizeObserverLoopNotice = (message: unknown): boolean =>
    typeof message === 'string' && message.startsWith('ResizeObserver loop');
window.addEventListener('error', (event) => {
    if (isResizeObserverLoopNotice(event.message)) return;
    errorService.handleError(event.error ?? event.message, undefined, 'window');
});
window.addEventListener('unhandledrejection', (event) => {
    errorService.handleError(event.reason, undefined, 'unhandledrejection');
});

const app = createApp(App);

// 使用Pinia
app.use(pinia);

app.config.errorHandler = (err, _instance, info) => {
    errorService.handleError(err, info, 'vue');
    console.error(err);
};

const IsDrawerOpen = reactive({ state: false });
app.config.globalProperties.$IsDrawerOpen = IsDrawerOpen;
app.config.globalProperties.$pluginManager = pluginManager;
// Decorum 1.1.1 starts observing childList changes in DOMContentLoaded,
// but does not create controls until it sees a mutation. Mount Vue in the
// next task after all DOMContentLoaded listeners have run, so the initial
// render (including the titlebar Teleport) reliably triggers that observer.
function scheduleMount(): void {
    // The splash is in index.html, so it is visible before Vue and the wallpaper load.
    const splash = document.getElementById('startup-screen');
    const maxSplashWait = new Promise<void>((resolve) => window.setTimeout(resolve, 15_000));
    let splashDismissed = false;
    const removeSplash = () => {
        document.documentElement.classList.remove('is-starting');
        splash?.remove();
    };
    const dismissSplash = () => {
        if (splashDismissed || !splash?.isConnected) return;
        splashDismissed = true;
        splash.classList.add('is-leaving');
        splash.addEventListener('transitionend', removeSplash, { once: true });
        window.setTimeout(removeSplash, 700);
    };
    setTimeout(() => {
        // Trigger decorum's DOM observer now so native window controls appear
        // above the splash even though Vue stays unmounted during the intro.
        const titlebar = document.getElementById('decorum-titlebar');
        if (titlebar && !titlebar.querySelector('.decorum-tb-btn')) {
            const trigger = document.createElement('span');
            trigger.hidden = true;
            titlebar.append(trigger);
            trigger.remove();
        }
        void (async () => {
            const introAnimations = [
                ...(splash?.querySelector('.startup-content')?.getAnimations() ?? []),
                ...(splash?.querySelector('.startup-logo')?.getAnimations() ?? []),
            ];
            await Promise.all(introAnimations.map((animation) => animation.finished.catch(() => undefined)));

            const settings = useSettingsStore();
            // Begin Vue, CSS, and wallpaper loading only after the logo arrives.
            app.mount("#app");
            try {
                await Promise.all([
                    settings.initializeCustomCss().catch((error) => console.error('Failed to load custom CSS:', error)),
                    settings.loadWallpaperUrl().catch((error) => console.error('Failed to load wallpaper:', error)),
                ]);
            } catch (error) {
                console.error('Failed to prepare app settings:', error);
            } finally {
                // Wait for Vue's initial paint, then inspect the actual rendered
                // wallpaper image. CSS backgrounds do not expose load events.
                requestAnimationFrame(() => requestAnimationFrame(() => {
                    void Promise.race([
                        (async () => {
                            const container = document.getElementById('container');
                            const background = container && getComputedStyle(container).backgroundImage;
                            const match = background?.match(/^url\(["']?(.*?)["']?\)$/);
                            if (match) {
                                const image = new Image();
                                image.src = match[1];
                                try { await image.decode(); } catch { /* Broken or unsupported wallpaper: show the app anyway. */ }
                            }
                        })(),
                        maxSplashWait,
                    ]).finally(dismissSplash);
                }));
            }
        })();
    }, 0);
}

if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", scheduleMount, { once: true });
} else {
    scheduleMount();
}
