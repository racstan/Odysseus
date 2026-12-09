//! Finding `hermes-acp` and `hermes`: on PATH first, then where Hermes's Windows installer puts them.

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

const CLI_NAME: &str = if cfg!(windows) {
    "hermes.exe"
} else {
    "hermes"
};

/// The first `program` on `path_var`'s directories, else the Windows installer's
/// `<local data>\hermes\bin\<program>`.
fn find_in(
    program: &str,
    path_var: Option<&OsStr>,
    local_data_dir: Option<&Path>,
) -> Option<PathBuf> {
    let on_path = path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(program))
        .find(|p| p.is_file());
    on_path.or_else(|| {
        let installed = local_data_dir?.join("hermes").join("bin").join(program);
        installed.is_file().then_some(installed)
    })
}

/// `hermes-acp`, the agent the shell talks to.
pub fn find_hermes_acp(path_var: Option<&OsStr>, local_data_dir: Option<&Path>) -> Option<PathBuf> {
    find_in(NAME, path_var, local_data_dir)
}

/// `hermes`, the command line the admin bridge (`admin`) runs; it sits beside `hermes-acp`.
pub fn find_hermes(path_var: Option<&OsStr>, local_data_dir: Option<&Path>) -> Option<PathBuf> {
    find_in(CLI_NAME, path_var, local_data_dir)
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
        assert_eq!(find_hermes(Some(&empty), Some(local.path())), None);
        std::fs::write(bin.join(CLI_NAME), "").unwrap();
        assert_eq!(
            find_hermes(None, Some(local.path())),
            Some(bin.join(CLI_NAME))
        );
    }
}
