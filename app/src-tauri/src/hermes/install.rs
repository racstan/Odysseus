//! Finding `hermes-acp`: on PATH first, then where Hermes's Windows installer puts it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Where Nous explains how to install Hermes.
pub const INSTALL_URL: &str =
    "https://hermes-agent.nousresearch.com/docs/getting-started/installation";

const NAME: &str = if cfg!(windows) {
    "hermes-acp.exe"
} else {
    "hermes-acp"
};

/// The first `hermes-acp` on `path_var`'s directories, else the Windows installer's
/// `<local data>\hermes\bin\hermes-acp.exe`.
pub fn find_hermes_acp(path_var: Option<&OsStr>, local_data_dir: Option<&Path>) -> Option<PathBuf> {
    let on_path = path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(NAME))
        .find(|p| p.is_file());
    on_path.or_else(|| {
        let installed = local_data_dir?.join("hermes").join("bin").join(NAME);
        installed.is_file().then_some(installed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn path_comes_before_the_installer_folder() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let bin = local.path().join("hermes").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(NAME), "").unwrap();
        assert_eq!(
            find_hermes_acp(None, Some(local.path())),
            Some(bin.join(NAME))
        );
        std::fs::write(second.path().join(NAME), "").unwrap();
        let path: OsString = std::env::join_paths([first.path(), second.path()]).unwrap();
        assert_eq!(
            find_hermes_acp(Some(&path), Some(local.path())),
            Some(second.path().join(NAME))
        );
        let empty: OsString = first.path().as_os_str().to_os_string();
        assert_eq!(find_hermes_acp(Some(&empty), None), None);
    }
}
