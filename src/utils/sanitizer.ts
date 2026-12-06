import DOMPurify from 'dompurify';

const CONTROL_CHARS = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F\u0080-\u009F]/g;

// DOMPurify 的默认 URI 白名单只放行 http(s)/data 等标准 scheme。本项目经 v-html
// 注入的图片/语音 src 可能是 media://（在线图协议）或 archive://（本地归档），
// 不在默认白名单里会被连 src 属性一起剥掉（表现为 img 无 src、Network 里没有
// 请求，且不触发 error 使联网回退失效）。在默认正则基础上追加这两个 scheme。
const ALLOWED_URI_REGEXP = /^(?:(?:(?:f|ht)tps?|media|archive|mailto|tel|callto|sms|cid|xmpp|matrix):|[^a-z]|[a-z+.\-]+(?:[^a-z+.\-:]|$))/i;

export function sanitize(content: string): string {
    if (!content) return '';
    try {
        const cleaned = content.replace(CONTROL_CHARS, '');
        return DOMPurify.sanitize(cleaned, {
            ADD_TAGS: ['img', 'a', 'span', 'div', 'br', 'p', 'b', 'i', 'strong', 'em', 'font', 'video', 'audio'],
            ALLOWED_URI_REGEXP,
            ADD_ATTR: ['src', 'data-full-src', 'data-remote-src', 'data-amr-src', 'href', 'style', 'class', 'target', 'color', 'size', 'width', 'height', 'controls', 'poster', 'referrerpolicy',
                'loading',
                'decoding', 'preload', 'uid'
            ],
        });
    } catch (error) {
        console.error('Sanitize failed, falling back to plain text:', error);
        return content
            .replace(CONTROL_CHARS, '')
            .replace(/&/g, '&amp;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;');
    }
}
