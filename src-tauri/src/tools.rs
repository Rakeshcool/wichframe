use std::env;
use std::path::{Path, PathBuf};

pub fn ffmpeg() -> PathBuf {
    resolve("ffmpeg")
}

pub fn ffprobe() -> PathBuf {
    resolve("ffprobe")
}

fn resolve(name: &str) -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|current| current.parent().map(Path::to_path_buf))
        .and_then(|directory| bundled(&directory, name))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn bundled(directory: &Path, name: &str) -> Option<PathBuf> {
    let candidate = directory.join(format!("{name}{}", env::consts::EXE_SUFFIX));

    candidate.is_file().then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_a_bundled_tool_next_to_the_app() {
        let root = env::temp_dir().join(format!("wichframe-tools-{}", std::process::id()));
        let executable = root.join(format!("ffmpeg{}", env::consts::EXE_SUFFIX));

        fs::create_dir_all(&root).expect("temporary tool directory should be created");
        fs::write(&executable, b"").expect("temporary tool should be written");

        assert_eq!(bundled(&root, "ffmpeg"), Some(executable));
        assert_eq!(bundled(&root, "ffprobe"), None);

        fs::remove_dir_all(root).ok();
    }
}
