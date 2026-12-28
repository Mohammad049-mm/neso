use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct FileItem {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum SortCriteria {
    Manual,
    Name,
    Size,
}

pub struct ProjectState {
    pub playing_process: Option<std::process::Child>,
    pub playing_path: Option<PathBuf>,
    pub files: Vec<FileItem>,
    pub sort_by: SortCriteria,
    pub ascending: bool,
}

impl ProjectState {
    pub fn add_files(&mut self, new_files: Vec<FileItem>) {
        for file in new_files {
            if !self.files.iter().any(|existing| existing.path == file.path) {
                self.files.push(file);
            }
        }
        self.apply_sort();
    }

    pub fn set_sort(&mut self, criteria: SortCriteria, ascending: bool) {
        self.sort_by = criteria;
        self.ascending = ascending;
        self.apply_sort();
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        if from < self.files.len() && to < self.files.len() && from != to {
            self.sort_by = SortCriteria::Manual;
            let item = self.files.remove(from);
            self.files.insert(to, item);
        }
    }

    pub fn apply_sort(&mut self) {
        let asc = self.ascending;
        match self.sort_by {
            SortCriteria::Manual => {}
            SortCriteria::Name => {
                self.files.sort_by(|a, b| {
                    let cmp = a.name.to_lowercase().cmp(&b.name.to_lowercase());
                    if asc { cmp } else { cmp.reverse() }
                });
            }
            SortCriteria::Size => {
                self.files.sort_by(|a, b| {
                    let cmp = a.size_bytes.cmp(&b.size_bytes);
                    if asc { cmp } else { cmp.reverse() }
                });
            }
        }
    }



    /// Exportiert die Playlist mit relativen filenamen (ideal für gebrannte MP3-CDs & Autoradios)
    pub fn export_m3u(&self, target_path: &std::path::Path) -> std::io::Result<()> {
        let mut content = String::from("#EXTM3U\n");
        for item in &self.files {
            content.push_str(&format!("#EXTINF:-1,{}\n", item.name));
            content.push_str(&format!("{}\n", item.name));
        }
        std::fs::write(target_path, content)
    }

    pub fn save_m3u(&self, target_path: &std::path::Path) -> std::io::Result<()> {
        let mut content = String::from("#EXTM3U\n");
        for item in &self.files {
            content.push_str(&format!("#EXTINF:-1,{}\n", item.name));
            content.push_str(&format!("{}\n", item.path.to_string_lossy()));
        }
        std::fs::write(target_path, content)
    }

    pub fn load_m3u(&mut self, source_path: &std::path::Path) -> std::io::Result<usize> {
        let content = std::fs::read_to_string(source_path)?;
        let mut loaded = Vec::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let path = PathBuf::from(trimmed);
            if path.exists() {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                loaded.push(FileItem { name, path, size_bytes });
            }
        }
        let count = loaded.len();
        self.add_files(loaded);
        Ok(count)
    }


    pub fn stop_audio(&mut self) {
        if let Some(mut child) = self.playing_process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::process::Command::new("pkill").args(["-f", "ffplay -nodisp"]).status();
        let _ = std::process::Command::new("pkill").args(["-f", "ffplay -nodisp"]).status();
        self.playing_path = None;
    }

    pub fn toggle_play(&mut self, path: &std::path::Path) -> bool {
        let already_playing = self.playing_path.as_deref() == Some(path);
        self.stop_audio();
        if already_playing {
            return false;
        }
        // Versucht ffplay, mpv oder cvlc im Hintergrund ohne Fenster zu starten
        let candidates: [(&str, &[&str]); 3] = [
            ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
            ("mpv", &["--no-video", "--really-quiet"]),
            ("cvlc", &["--play-and-exit", "--quiet"]),
        ];
        for (cmd, args) in candidates {
            if let Ok(child) = std::process::Command::new(cmd)
                .args(args)
                .arg(path)
                .spawn()
            {
                self.playing_process = Some(child);
                self.playing_path = Some(path.to_path_buf());
                return true;
            }
        }
        false
    }

    pub fn total_size_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size_bytes).sum()
    }

}
