import CryptoJS from 'crypto-js';
import { invoke } from '@tauri-apps/api/core';

const USER_FILE_NAME = 'data/user_rec.json';
const ENCRYPTION_KEY = 'neotieba-internal-secure-key-v1';   // TODO: 更安全的密钥管理方案

export interface User {
    userId: string;
    username: string;
    bduss: string;
    stoken: string;
    current: boolean;
    user_name?: string;
    avatar?: string;
}

// 简单的加密封装
function encrypt(text: string): string {
    return CryptoJS.AES.encrypt(text, ENCRYPTION_KEY).toString();
}

// 简单的解密封装
function decrypt(ciphertext: string): string {
    const bytes = CryptoJS.AES.decrypt(ciphertext, ENCRYPTION_KEY);
    return bytes.toString(CryptoJS.enc.Utf8);
}

export function decodeNickname(value: unknown): string {
    const text = String(value ?? '');
    if (!/%[0-9a-f]{2}/i.test(text)) {
        return text;
    }
    try {
        return decodeURIComponent(text.replace(/\+/g, ' '));
    } catch {
        return text;
    }
}

function normalizeUserList(value: unknown): User[] {
    if (!Array.isArray(value)) return [];
    return value.map((item) => ({
        ...item,
        user_name: decodeNickname(item.user_name || item.username),
    }));
}

export async function getUserList(): Promise<User[]> {
    try {
        try {
            const content = await invoke<string>('read_file', { relativePath: USER_FILE_NAME });
            if (!content) return [];

            try {
                const decrypted = decrypt(content);
                if (!decrypted) {
                    const parsed = JSON.parse(content);
                    return normalizeUserList(parsed);
                }
                const parsed = JSON.parse(decrypted);
                return normalizeUserList(parsed);
            } catch (e) {
                try {
                    const parsed = JSON.parse(content);
                    return normalizeUserList(parsed);
                } catch (jsonErr) {
                    console.error('Failed to parse user list:', jsonErr);
                    return [];
                }
            }
        } catch (invokeError: any) {
            // 处理文件不存在的情况
            const errorMsg = String(invokeError);
            if (errorMsg.includes('cannot find') || errorMsg.includes('No such file') || errorMsg.includes('os error 3')) {
                console.log('User file does not exist yet, returning empty list.');
                return [];
            }
            // 其他错误重新抛出
            throw invokeError;
        }
    } catch (e: any) {
        console.error('Error reading user list:', e);
        return [];
    }
}

async function saveUserList(user_list: User[]): Promise<void> {
    if (!Array.isArray(user_list)) {
        throw new Error('Invalid user list: expected an array');
    }
    try {
        const jsonStr = JSON.stringify(user_list, null, 2);
        const encrypted = encrypt(jsonStr);
        await invoke('write_file', { relativePath: USER_FILE_NAME, content: encrypted });
    } catch (e) {
        console.error('Failed to save user list:', e);
        throw e;
    }
}

export async function addUser(user: User): Promise<boolean> {
    let user_list = await getUserList();
    user_list = Array.isArray(user_list) ? user_list : [];
    const shouldBeCurrent = user.current === true || user_list.length === 0;
    const nextUser: User = {
        ...user,
        current: shouldBeCurrent
    };

    if (shouldBeCurrent) {
        user_list = user_list.map(item => ({ ...item, current: false }));
    }

    const index = user_list.findIndex(item => item.username === user.username);
    if (index !== -1) {
        user_list[index] = nextUser;
        await saveUserList(user_list);
        return true;
    } else {
        user_list.push(nextUser);
        await saveUserList(user_list);
        return false;
    }
}

export async function removeUser(user: User): Promise<void> {
    const user_list = (await getUserList()).filter(item => item.userId !== user.userId);
    await saveUserList(user_list);
}

export async function getCurrentUserCookies(): Promise<string> {
    const user = await getCurrentUser();
    return `BDUSS=${user.bduss}; STOKEN=${user.stoken};`;
}

export async function getCurrentUserBduss(): Promise<string> {
    const user = await getCurrentUser();
    return user.bduss;
}

export async function getCurrentUserOrNull(): Promise<User | null> {
    const user_list = await getUserList();
    return user_list.find(item => item.current === true) ?? null;
}

export async function getCurrentUser(): Promise<User> {
    const currentUser = await getCurrentUserOrNull();

    if (!currentUser) {
        throw new Error('没有用户登录');
    }

    return currentUser;
}

export async function setCurrentUser(username: string): Promise<void> {
    const user_list = await getUserList();
    let found = false;

    user_list.forEach(item => {
        if (item.username === username) {
            item.current = true;
            found = true;
        } else {
            item.current = false;
        }
    });

    if (!found) {
        throw new Error(`用户 ${username} 不存在`);
    }

    await saveUserList(user_list);
}

export async function switchUser(user: User): Promise<void> {
    const user_list = await getUserList();

    user_list.forEach(item => {
        item.current = item.username === user.username;
    });

    await saveUserList(user_list);
}
