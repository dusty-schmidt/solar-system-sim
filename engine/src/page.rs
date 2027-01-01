//! The files of the page. The compiler puts a copy of them into the program, so the program is all that anyone needs to download.
//! While you change the page, start the engine with --page=../page: then it reads them from that folder, and a reload shows the change.
use std::path::{Component, Path};

macro_rules! copies {
    ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../../page/", $name)))),*] };
}

const FILES: &[(&str, &[u8])] = copies! {
    "index.html" "phone.css" "style.css" "version.js"
    "js/camera.js" "js/clock.js" "js/colors.js" "js/detail.js" "js/engine.js" "js/gallery.js" "js/gas.js" "js/labels.js" "js/main.js" "js/makeup.js" "js/motion.js" "js/phone.js" "js/planets.js" "js/readouts.js" "js/renderer.js" "js/settings.js"
    "js/star.js" "js/surfaces.js" "js/whirl.js"
};

/// The kind of a file, as browsers want it, and its content.
pub fn read(folder: Option<&Path>, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let name = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    let kind = match Path::new(name).extension()?.to_str()? {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        _ => return None,
    };
    let content = match folder {
        Some(folder) => read_from(folder, Path::new(name))?,
        None => FILES.iter().find(|(file, _)| *file == name)?.1.to_vec(),
    };
    Some((kind, content))
}

/// Only files inside the folder: a path with `..` in it could lead anywhere.
fn read_from(folder: &Path, path: &Path) -> Option<Vec<u8>> {
    let inside = path.components().all(|part| matches!(part, Component::Normal(_)));
    if inside { std::fs::read(folder.join(path)).ok() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_outside_the_page_are_not_sent() {
        let folder = Some(Path::new(env!("CARGO_MANIFEST_DIR")));
        assert!(read(folder, "/../page/index.html").is_none());
        assert!(read(folder, "//etc/passwd.js").is_none());
        assert!(read(folder, "/Cargo.toml").is_none());
    }

    #[test]
    fn the_program_holds_every_file_of_the_page() {
        let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../page");
        let count = |folder: &Path| std::fs::read_dir(folder).unwrap().filter(|e| e.as_ref().unwrap().path().is_file()).count();
        assert_eq!(FILES.len(), count(&page) + count(&page.join("js")), "add new files to the list in page.rs");
        assert!(read(None, "/").is_some_and(|(kind, content)| kind.starts_with("text/html") && !content.is_empty()));
    }
}
