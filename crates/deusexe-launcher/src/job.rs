use crate::*;

pub(crate) enum JobMsg {
    Progress(f32),
    Done(Result<String, String>),
}

/// A background install; the UI only reads its latest progress.
pub(crate) struct Job {
    pub(crate) rx: Receiver<JobMsg>,
    pub(crate) label: String,
    pub(crate) progress: Option<f32>,
}

impl App {
    /// Runs `work` on a thread. Only one job runs at a time, so two installs
    /// can never write into the game folder together.
    pub(crate) fn start_job(
        &mut self,
        label: impl Into<String>,
        work: impl FnOnce(&std::sync::mpsc::Sender<JobMsg>) -> Result<String, String> + Send + 'static,
    ) {
        if self.job.is_some() {
            self.error = Some("Another install is still running.".into());
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = work(&tx);
            let _ = tx.send(JobMsg::Done(result));
        });
        self.job = Some(Job {
            rx,
            label: label.into(),
            progress: None,
        });
    }

    pub(crate) fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        // Drain everything queued since the last frame: progress arrives far
        // faster than frames, and `Done` must not wait behind it.
        loop {
            match job.rx.try_recv() {
                Ok(JobMsg::Progress(value)) => job.progress = Some(value.clamp(0.0, 1.0)),
                Ok(JobMsg::Done(Ok(message))) => {
                    self.notice = Some(message);
                    self.error = None;
                    self.mp_scan = None;
                    self.refresh_mods();
                    self.refresh_engines();
                    self.restart_after_update(true);
                    return;
                }
                Ok(JobMsg::Done(Err(error))) => {
                    self.error = Some(error);
                    self.notice = None;
                    self.restart_after_update(false);
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.job = Some(job);
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("Installer stopped unexpectedly.".into());
                    return;
                }
            }
        }
    }
}
