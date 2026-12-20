use crate::pdf::*;
use eframe::egui::*;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
};

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub struct Tile {
    pub id: u64,
    pub revision: u64,
    pub page: usize,
    pub w: usize,
    pub h: usize,
    pub mode: u8,
    pub thumb: bool,
    // Left, top and full page dimensions in raster pixels.
    pub region: Option<[usize; 4]>,
}
impl Tile {
    pub fn needs_regions(&self, eco: bool) -> bool {
        self.region.is_none()
            && !self.thumb
            && self.mode < crate::printing::PRINT
            && self.w * self.h > if eco { 780_000 } else { 1_500_000 }
    }
}
pub enum Job {
    Open(PathBuf, String, bool),
    Close,
    Render(Tile),
    Change(Edit, bool),
    Save(PathBuf, bool),
    Links(u64, usize),
    Select(usize, Pos2, Pos2),
    Run(usize, Pos2),
    Find(String, u64),
    Notes(Option<PathBuf>, u64),
    Extract(Vec<usize>, PathBuf, bool),
    Print(isize, crate::printing::Request),
}
pub enum Done {
    Bad(Tile, String),
    Open(PathBuf, Meta, bool),
    Password(PathBuf),
    Page(Tile, ColorImage),
    Changed(Meta),
    Saved(PathBuf),
    Links(u64, usize, Vec<PageLink>),
    Selection(usize, String, Vec<Rect>),
    Run(usize, i32, String),
    Found(u64, Vec<(usize, String)>),
    Notes(u64, Vec<Mark>),
    Printed(R<bool>),
    Message(String),
    Nothing,
}
pub struct Worker {
    tx: Sender<(u64, Job)>,
    pub rx: Receiver<(u64, R<Done>)>,
    cancel: Arc<AtomicU64>,
}
impl Worker {
    pub fn new(ctx: Context) -> Self {
        let (tx, jobs) = mpsc::channel();
        let (out, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicU64::new(0));
        let seq = cancel.clone();
        std::thread::spawn(move || {
            let _lib = Library::new();
            let mut docs = HashMap::new();
            while let Ok((id, job)) = jobs.recv() {
                let result = run(&mut docs, id, job, &seq);
                if out.send((id, result)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { tx, rx, cancel }
    }
    pub fn send(&self, id: u64, j: Job) {
        let _ = self.tx.send((id, j));
    }
    pub fn generation(&self) -> u64 {
        self.cancel.fetch_add(1, Ordering::Relaxed) + 1
    }
}
fn run(db: &mut HashMap<u64, Document>, id: u64, job: Job, cancel: &AtomicU64) -> R<Done> {
    let d = match job {
        Job::Open(p, pw, recovered) => {
            let opened = if recovered {
                Document::load(p.clone(), crate::platform::recover(&p)?, "")
            } else {
                Document::open(p.clone(), &pw)
            };
            let doc = match opened {
                Err(m) if m == "Password required" => return Ok(Done::Password(p)),
                r => r?,
            };
            let mut meta = doc.meta();
            meta.dirty = recovered;
            db.insert(id, doc);
            return Ok(Done::Open(p, meta, recovered));
        }
        Job::Close => {
            if let Some(d) = db.remove(&id) {
                crate::platform::clear(&d.path)
            }
            return Ok(Done::Nothing);
        }
        _ => db.get_mut(&id).ok_or("Document closed")?,
    };
    Ok(match job {
        Job::Render(k) => match d.render_region(k.page, k.w, k.h, k.mode, k.region) {
            Ok(img) => Done::Page(k, img),
            Err(e) => Done::Bad(k, e),
        },
        Job::Change(e, eco) => {
            d.edit_with_budget(e, eco)?;
            let meta = d.meta();
            if meta.dirty {
                if let Err(err) = crate::platform::snapshot(&d.path, d.data()) {
                    #[cfg(target_os = "linux")]
                    crate::platform::warn_recovery();
                    eprintln!("Recovery error: {err}")
                }
            } else {
                crate::platform::clear(&d.path)
            }
            Done::Changed(meta)
        }
        Job::Save(p, b) => {
            let old = d.path.clone();
            d.save(p.clone(), b)?;
            crate::platform::clear(&old);
            Done::Saved(p)
        }
        Job::Links(rev, page) => Done::Links(rev, page, d.links(page).unwrap_or_default()),
        Job::Select(page, a, b) => {
            let (s, r) = d.select(page, Some((a, b)))?;
            Done::Selection(page, s, r)
        }
        Job::Run(page, pos) => {
            let (i, s) = d.run_at(page, pos)?;
            Done::Run(page, i, s)
        }
        Job::Find(q, seq) => {
            let mut v = vec![];
            let q = q.to_lowercase();
            for i in 0..d.count() {
                if cancel.load(Ordering::Relaxed) != seq {
                    return Ok(Done::Nothing);
                }
                let (text, _) = d.select(i, None)?;
                if let Some(line) = text.lines().find(|l| l.to_lowercase().contains(&q)) {
                    v.push((i, line.trim().chars().take(120).collect()))
                }
            }
            Done::Found(seq, v)
        }
        Job::Notes(target, seq) => {
            let mut v = vec![];
            for i in 0..d.count() {
                if target.is_none() && cancel.load(Ordering::Relaxed) != seq {
                    return Ok(Done::Nothing);
                }
                v.extend(d.marks(i)?);
            }
            if let Some(path) = target {
                let mut out = String::new();
                for m in &v {
                    out.push_str(&format!(
                        "## Page {}\n\n{}\n\n{}\n\n",
                        m.page + 1,
                        m.text,
                        m.note
                    ))
                }
                atomic(&path, out.as_bytes(), false)?;
                Done::Message("Notes exported".into())
            } else {
                Done::Notes(seq, v)
            }
        }
        Job::Extract(pages, path, split) => {
            if split {
                for p in pages {
                    let dest = path.join(format!("Page {}.pdf", p + 1));
                    if dest.exists() {
                        return Err("A destination page exists. Choose an empty folder.".into());
                    }
                    atomic(&dest, &d.extract(&[p])?, false)?
                }
            } else {
                atomic(&path, &d.extract(&pages)?, true)?
            }
            Done::Message("Pages exported".into())
        }
        Job::Print(hwnd, request) => Done::Printed(crate::platform::print(d, hwnd, &request)),
        _ => unreachable!(),
    })
}
