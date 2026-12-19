import { readTextFile, writeTextFile, BaseDirectory, exists } from '@tauri-apps/plugin-fs';
import { isTauri } from '@/core/platform';

const WEB_STORAGE_PREFIX = 'neotieba.file.';

function resolveFileName(relativePath: string): string {
    return relativePath.split(/[\\/]/).pop() || 'data.json';
}

export async function read_file(relativePath: string): Promise<string> {
    const fileName = resolveFileName(relativePath);
    if (!isTauri) {
        try {
            return localStorage.getItem(WEB_STORAGE_PREFIX + fileName) || '';
        } catch {
            return '';
        }
    }
    try {
        const baseDir = BaseDirectory.AppLocalData;
        const fileExists = await exists(fileName, { baseDir });
        if (!fileExists) {
            return '';
        }
        return await readTextFile(fileName, { baseDir });
    } catch (error) {
        console.error('Error reading file:', error);
        return '';
    }
}

export async function write_file(relativePath: string, content: string): Promise<void> {
    const fileName = resolveFileName(relativePath);
    if (!isTauri) {
        localStorage.setItem(WEB_STORAGE_PREFIX + fileName, content);
        return;
    }
    try {
        const baseDir = BaseDirectory.AppLocalData;
        await writeTextFile(fileName, content, { baseDir });
    } catch (error) {
        console.error('Error writing file:', error);
        throw error;
    }
}
