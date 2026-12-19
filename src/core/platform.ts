export const isTauri =
    typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const SERVER_URL_KEY = 'neotieba.serverUrl';
const SERVER_TOKEN_KEY = 'neotieba.serverToken';

const DEFAULT_PUBLIC_PAGES_HOSTS = ['tieba.vkango.top'];

function normalizeBaseUrl(url: string): string {
    return url.trim().replace(/\/+$/, '');
}

/**
 * 判断当前网页是否运行在“纯静态公网前端”域名上（此时默认没有同源后端，需要用户填写服务器地址）。
 */
export function isPublicPagesOrigin(): boolean {
    if (typeof window === 'undefined' || isTauri) return false;
    const host = window.location.hostname.toLowerCase();
    return (
        DEFAULT_PUBLIC_PAGES_HOSTS.includes(host) ||
        host.endsWith('.github.io')
    );
}

export function getServerUrl(): string {
    if (typeof window === 'undefined' || isTauri) return '';
    const stored = normalizeBaseUrl(localStorage.getItem(SERVER_URL_KEY) || '');
    if (stored) return stored;
    if (isPublicPagesOrigin()) return '';
    return normalizeBaseUrl(window.location.origin);
}

export function setServerUrl(url: string): void {
    if (typeof window === 'undefined') return;
    const normalized = normalizeBaseUrl(url);
    if (normalized) {
        localStorage.setItem(SERVER_URL_KEY, normalized);
    } else {
        localStorage.removeItem(SERVER_URL_KEY);
    }
}

export function getServerToken(): string {
    if (typeof window === 'undefined' || isTauri) return '';
    return (localStorage.getItem(SERVER_TOKEN_KEY) || '').trim();
}

export function setServerToken(token: string): void {
    if (typeof window === 'undefined') return;
    const trimmed = token.trim();
    if (trimmed) {
        localStorage.setItem(SERVER_TOKEN_KEY, trimmed);
    } else {
        localStorage.removeItem(SERVER_TOKEN_KEY);
    }
}

export function buildApiUrl(path: string, query?: Record<string, string | number | boolean | undefined>): string {
    const base = getServerUrl();
    if (!base) {
        throw new Error('尚未配置服务器地址，请在设置 → 服务器连接中填写');
    }
    const url = new URL(path.startsWith('/') ? path : `/${path}`, base);
    if (query) {
        for (const [k, v] of Object.entries(query)) {
            if (v !== undefined) url.searchParams.set(k, String(v));
        }
    }
    return url.toString();
}

function appendTokenQuery(url: string): string {
    const token = getServerToken();
    if (!token) return url;
    try {
        const parsed = new URL(url);
        parsed.searchParams.set('token', token);
        return parsed.toString();
    } catch {
        return url;
    }
}

export function resolveServerMediaUrl(remoteUrl: string): string {
    const api = buildApiUrl('/api/media', { url: remoteUrl });
    return appendTokenQuery(api);
}

export function resolveServerArchiveMediaUrl(tid: string | number, hash: string): string {
    const api = buildApiUrl(`/api/archive/${encodeURIComponent(String(tid))}/media/${encodeURIComponent(hash)}`);
    return appendTokenQuery(api);
}

export function isServerMediaUrl(value: string): boolean {
    return value.includes('/api/media?');
}

export function isServerArchiveUrl(value: string): boolean {
    return /\/api\/archive\/\d+\/media\/[0-9a-f]+/i.test(value);
}

export async function apiFetch<T = any>(
    path: string,
    init: RequestInit = {},
    query?: Record<string, string | number | boolean | undefined>
): Promise<T> {
    const url = buildApiUrl(path, query);
    const headers = new Headers(init.headers);
    if (init.body && !headers.has('Content-Type')) {
        headers.set('Content-Type', 'application/json');
    }
    const token = getServerToken();
    if (token) {
        headers.set('Authorization', `Bearer ${token}`);
    }
    const res = await fetch(url, { ...init, headers });
    const text = await res.text();
    let payload: any = null;
    if (text) {
        try {
            payload = JSON.parse(text);
        } catch {
            payload = text;
        }
    }
    if (!res.ok) {
        const msg = (payload && typeof payload === 'object' && payload.error) || `HTTP ${res.status}`;
        throw new Error(String(msg));
    }
    return payload as T;
}

export async function checkServerHealth(
    urlOverride?: string
): Promise<{ status: string; name: string; version: string; authRequired: boolean }> {
    const base = normalizeBaseUrl(urlOverride ?? getServerUrl());
    if (!base) {
        throw new Error('请输入服务器地址');
    }
    const res = await fetch(`${base}/api/health`);
    if (!res.ok) {
        throw new Error(`服务器返回 HTTP ${res.status}`);
    }
    return res.json();
}
