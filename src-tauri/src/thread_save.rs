use crate::thread_archive::archive_paths;
pub use neotieba_core::thread_save::{ProgressSink, SaveJobs, SaveOptions};
use std::sync::Arc;
use tauri::{command, AppHandle, Emitter, Runtime, State};

#[command]
pub async fn thread_save_start<R: Runtime>(
    app: AppHandle<R>,
    jobs: State<'_, SaveJobs>,
    tid: String,
    options: Option<SaveOptions>,
    bduss: Option<String>,
    stoken: Option<String>,
    proxy_url: Option<String>,
) -> Result<(), String> {
    let paths = archive_paths(&app)?;
    let sink: ProgressSink = Arc::new(move |progress| {
        let _ = app.emit("thread-save-progress", progress);
    });
    neotieba_core::thread_save::start_save(
        paths,
        &jobs,
        sink,
        tid,
        options,
        bduss,
        stoken,
        proxy_url,
    )
}

#[command]
pub fn thread_save_cancel(jobs: State<'_, SaveJobs>, tid: String) -> Result<(), String> {
    jobs.cancel(&tid)
}

#[command]
pub fn thread_save_status(jobs: State<'_, SaveJobs>, tid: String) -> Result<bool, String> {
    Ok(jobs.is_running(&tid))
}
