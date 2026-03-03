use std::time::Instant;

pub struct ScopedTimer<'a> {
    label: &'a str,
    start: Option<Instant>,
}

impl<'a> ScopedTimer<'a> {
    pub fn new(label: &'a str) -> Self {
        let start = if cfg!(feature = "vm-profile") {
            Some(Instant::now())
        } else {
            None
        };
        Self { label, start }
    }
}

impl Drop for ScopedTimer<'_> {
    fn drop(&mut self) {
        if let Some(start) = self.start.take() {
            let ms = start.elapsed().as_secs_f64() * 1_000.0;
            eprintln!("PROFILE|component={}|ms={:.3}", self.label, ms);
        }
    }
}
