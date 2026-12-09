// Developer switch that never matters to a normal run:
//   ODYSSEUS_DATA_DIR=<dir>           use this data dir instead of <data>/odysseus.
use std::path::{Path, PathBuf};

/// The data dir under the OS data dir: `odysseus`, or ODYSSEUS_DATA_DIR. One place, so settings
/// and the Hermes home agree.
pub fn data_dir(os_data_dir: &Path) -> PathBuf {
    resolve_data_dir(
        os_data_dir,
        std::env::var_os("ODYSSEUS_DATA_DIR").map(PathBuf::from),
    )
}

fn resolve_data_dir(os_data_dir: &Path, over: Option<PathBuf>) -> PathBuf {
    match over.filter(|p| !p.as_os_str().is_empty()) {
        Some(dir) => dir,
        None => os_data_dir.join("odysseus"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_dir_can_be_overridden() {
        let os = Path::new("data");
        assert_eq!(resolve_data_dir(os, None), os.join("odysseus"));
        assert_eq!(resolve_data_dir(os, Some("x".into())), PathBuf::from("x"));
        assert_eq!(resolve_data_dir(os, Some("".into())), os.join("odysseus"));
    }
}
