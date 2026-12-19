pub use neotieba_core::thread_archive::{sniff_mime, validate_tid, ArchivePaths, ArchiveSummary};
use tauri::{command, AppHandle, Manager, Runtime};

pub fn archive_paths<R: Runtime>(app: &AppHandle<R>) -> Result<ArchivePaths, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve config dir: {e}"))?;
    Ok(ArchivePaths {
        data_dir,
        config_dir,
    })
}

pub fn read_member_by_tid<R: Runtime>(
    app: &AppHandle<R>,
    tid: &str,
    name: &str,
) -> Result<Option<Vec<u8>>, String> {
    neotieba_core::thread_archive::read_member_by_tid(&archive_paths(app)?, tid, name)
}

#[command]
pub fn archive_set_dir<R: Runtime>(app: AppHandle<R>, path: String) -> Result<String, String> {
    neotieba_core::thread_archive::archive_set_dir(&archive_paths(&app)?, path)
}

#[command]
pub fn archive_get_dir<R: Runtime>(app: AppHandle<R>) -> Result<String, String> {
    neotieba_core::thread_archive::archive_get_dir(&archive_paths(&app)?)
}

#[command]
pub fn archive_import<R: Runtime>(
    app: AppHandle<R>,
    paths: Vec<String>,
) -> Result<Vec<ArchiveSummary>, String> {
    neotieba_core::thread_archive::archive_import(&archive_paths(&app)?, paths)
}

#[command]
pub fn archive_read_meta<R: Runtime>(
    app: AppHandle<R>,
    tid: String,
) -> Result<Option<ArchiveSummary>, String> {
    neotieba_core::thread_archive::archive_read_meta(&archive_paths(&app)?, &tid)
}

#[command]
pub fn archive_read_page<R: Runtime>(
    app: AppHandle<R>,
    tid: String,
    page: u32,
    only_author: bool,
) -> Result<String, String> {
    neotieba_core::thread_archive::archive_read_page(&archive_paths(&app)?, &tid, page, only_author)
}

#[command]
pub fn archive_read_floor<R: Runtime>(
    app: AppHandle<R>,
    tid: String,
    pid: String,
    pn: u32,
) -> Result<String, String> {
    neotieba_core::thread_archive::archive_read_floor(&archive_paths(&app)?, &tid, &pid, pn)
}

#[command]
pub fn archive_list<R: Runtime>(app: AppHandle<R>) -> Result<Vec<ArchiveSummary>, String> {
    neotieba_core::thread_archive::archive_list(&archive_paths(&app)?)
}

#[command]
pub fn archive_delete<R: Runtime>(app: AppHandle<R>, tid: String) -> Result<(), String> {
    neotieba_core::thread_archive::archive_delete(&archive_paths(&app)?, &tid)
}

#[command]
pub fn archive_media_lookup<R: Runtime>(
    app: AppHandle<R>,
    tid: String,
    url: String,
) -> Result<Vec<u8>, String> {
    neotieba_core::thread_archive::archive_media_lookup(&archive_paths(&app)?, &tid, &url)
}
