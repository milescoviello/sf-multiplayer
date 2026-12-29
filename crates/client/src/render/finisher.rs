use std::panic::resume_unwind;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{Builder, JoinHandle};

use super::Gpu;
use super::uploads::{Recording, Uploads};

struct Picture {
    recording: Recording,
    frame: Option<wgpu::SurfaceTexture>,
}

pub struct Finisher {
    pictures: Option<Sender<Picture>>,
    finished: Receiver<Uploads>,
    thread: Option<JoinHandle<()>>,
    unfinished: usize,
    spare: Vec<Uploads>,
}

fn finish(gpu: &Gpu, pictures: &Receiver<Picture>, finished: &Sender<Uploads>) {
    for Picture { recording, frame } in pictures {
        let uploads = recording.submit(gpu);
        if let Some(frame) = frame {
            gpu.queue.present(frame);
        }
        if finished.send(uploads).is_err() {
            return;
        }
    }
}

impl Finisher {
    pub fn new(gpu: &Gpu) -> std::io::Result<Self> {
        let ((pictures, to_finish), (done, finished), gpu) = (channel(), channel(), gpu.clone());
        let thread = Builder::new().name("finisher".into()).spawn(move || finish(&gpu, &to_finish, &done))?;
        Ok(Self { pictures: Some(pictures), finished, thread: Some(thread), unfinished: 0, spare: vec![] })
    }

    pub fn begin(&mut self, gpu: &Gpu) -> Recording {
        while let Ok(uploads) = self.finished.try_recv() {
            self.take_back(uploads);
        }
        Recording::new(gpu, self.spare.pop().unwrap_or_default())
    }

    pub fn finish(&mut self, recording: Recording, frame: Option<wgpu::SurfaceTexture>) {
        self.unfinished += 1;
        if self.pictures.as_ref().is_none_or(|pictures| pictures.send(Picture { recording, frame }).is_err()) {
            self.fail();
        }
    }

    pub fn wait(&mut self) {
        while self.unfinished > 0 {
            match self.finished.recv() {
                Ok(uploads) => self.take_back(uploads),
                Err(_) => self.fail(),
            }
        }
    }

    fn take_back(&mut self, uploads: Uploads) {
        self.unfinished -= 1;
        self.spare.push(uploads);
    }

    fn fail(&mut self) {
        self.unfinished = 0;
        if let Some(Err(panic)) = self.thread.take().map(JoinHandle::join) {
            resume_unwind(panic);
        }
    }
}

impl Drop for Finisher {
    fn drop(&mut self) {
        self.pictures = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
