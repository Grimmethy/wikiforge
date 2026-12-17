#![allow(dead_code)]
// A temporary folder per test, removed when the test ends. No test touches anything outside it.
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNT: AtomicUsize = AtomicUsize::new(0);

pub struct Tmp(pub PathBuf);

impl Tmp {
    pub fn new() -> Tmp {
        let dir = std::env::temp_dir().join(format!("wikilink-test-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    pub fn write(&self, rel: &str, text: &str) -> PathBuf {
        let file = self.0.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
