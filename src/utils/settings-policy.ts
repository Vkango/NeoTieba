export type MediaKind = 'avatars' | 'images' | 'videos' | 'audio';
export interface MediaBlocks { avatars: boolean; images: boolean; videos: boolean; audio: boolean }
export function normalizeMediaBlocks(value: Partial<MediaBlocks> = {}): MediaBlocks {
 return { avatars: value.avatars ?? false, images: value.images ?? true, videos: value.videos ?? false, audio: value.audio ?? false };
}
export function mediaBlocked(enabled: boolean, blocks: MediaBlocks, kind: MediaKind): boolean { return enabled && blocks[kind]; }
export function validateProxy(enabled: boolean, value: string): string | undefined {
 if (!enabled) return undefined;
 const trimmed = value.trim();
 // 本地代理软件（Clash/v2rayN 等）的混合端口是明文 HTTP/socks；https:// 会让
 // reqwest 对代理端口做 TLS 握手而必败，因此不接受该 scheme。
 try { const url = new URL(trimmed); if (!['http:', 'socks5:', 'socks5h:'].includes(url.protocol) || !url.hostname || url.pathname !== '/' && url.pathname !== '' || url.search || url.hash) throw new Error(); }
 catch { throw new Error('请输入有效代理地址（http:// 或 socks5://），例如 http://127.0.0.1:7890'); }
 return trimmed;
}
export interface Release { name: string; html_url: string; body: string | null; published_at: string; draft: boolean }
export function releaseMetadata(release: Release): { builtAt: string; commit: string } | null {
 const match = release.body?.match(/<!-- neotieba-build: (.+?) -->/);
 try { const data = JSON.parse(match?.[1] ?? 'null'); return data && Number.isFinite(Date.parse(data.builtAt)) && typeof data.commit === 'string' && data.commit ? data : null; } catch { return null; }
}
export function assessRelease(release: Release, builtAt: string, commit: string): 'new' | 'current' | 'unknown' {
 const metadata = releaseMetadata(release);
 if (!metadata || !Number.isFinite(Date.parse(builtAt)) || !commit) return 'unknown';
 if (metadata.commit === commit) return 'current';
 return Date.parse(metadata.builtAt) > Date.parse(builtAt) ? 'new' : 'current';
}

export function connectionMessage(status: number, milliseconds: number): string {
 const elapsed = `用时 ${milliseconds}ms`;
 if (status >= 200 && status < 400) return `连接正常，${elapsed}`;
 return `网络已连通，站点返回 HTTP ${status}${status === 403 ? '（拒绝访问）' : ''}，${elapsed}`;
}

// Respect Tieba's HTTP-only image endpoints; never upgrade an explicit URL.
export function normalizeMediaUrl(value: string): string {
 return value.startsWith('//') ? `http:${value}` : value;
}

// 已实测支持 https 的贴吧 CDN 域名。仅用于 webview 直连资源（如 <video src>）：
// macOS WKWebView 的 ATS 会拦明文 http 直连，media 协议下载走 Rust 端不受此限。
const HTTPS_UPGRADABLE = /(^|\.)(imgsrc\.baidu\.com|tiebac\.baidu\.com|tiebapic\.baidu\.com|gsp0\.baidu\.com|[\w-]+\.bdstatic\.com)$/;

export function upgradeToHttps(value: string): string {
 if (!value.startsWith('http://')) return value;
 try { const { hostname } = new URL(value); return HTTPS_UPGRADABLE.test(hostname) ? `https://${value.slice('http://'.length)}` : value; }
 catch { return value; }
}

// Online images load over the `media` custom scheme: the Rust handler streams
// raw bytes with Referer spoofing, app proxy support and cache headers — no
// base64 over IPC. The custom scheme's URL shape differs per webview:
// WebView2 (Windows) maps it to http://media.localhost/, while WKWebView and
// WebKitGTK keep the native media://localhost/ form (both are parsed by the
// Rust `parse_media_uri`). Local schemes (archive://, its WebView2
// http://archive.localhost/ mapping, and media:// itself) are passed through
// untouched. The encoded target goes in the path; retries may append `?r=1`
// to bust the WebView cache.
const IS_WINDOWS = typeof navigator !== 'undefined' && /windows/i.test(navigator.userAgent);
const IS_WEB_BROWSER = typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window);

function getWebServerBase(): string {
 try {
  const stored = (localStorage.getItem('neotieba.serverUrl') || '').trim().replace(/\/+$/, '');
  if (stored) return stored;
  const host = window.location.hostname.toLowerCase();
  if (host === 'tieba.vkango.top' || host.endsWith('.github.io')) return '';
  return window.location.origin.replace(/\/+$/, '');
 } catch {
  return '';
 }
}

function getWebServerToken(): string {
 try {
  return (localStorage.getItem('neotieba.serverToken') || '').trim();
 } catch {
  return '';
 }
}

export function toMediaUrl(value: string): string {
 const url = normalizeMediaUrl(value);
 if (!/^https?:\/\//.test(url) || /^https?:\/\/(archive|media)\.localhost\//.test(url) || isMediaUrl(url)) {
  return url;
 }
 if (IS_WEB_BROWSER) {
  const base = getWebServerBase();
  if (!base) return url;
  const parsed = new URL('/api/media', base);
  parsed.searchParams.set('url', url);
  const token = getWebServerToken();
  if (token) parsed.searchParams.set('token', token);
  return parsed.toString();
 }
 return `${IS_WINDOWS ? 'http://media.localhost' : 'media://localhost'}/${encodeURIComponent(url)}`;
}

/** 判断 URL 是否指向本机 media 协议（含 WebView2 映射及服务端 /api/media 代理形态）。 */
export function isMediaUrl(value: string): boolean {
 return value.startsWith('media://')
  || /^https?:\/\/media\.localhost\//.test(value)
  || value.includes('/api/media?');
}
