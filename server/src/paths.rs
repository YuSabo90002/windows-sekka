// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the dictionaries are by default

use std::path::PathBuf;

/// The file name of the master dictionary next to the server's exe
const MASTER_DICT_FILE: &str = "master-dict.db";

/// The default master dictionary: `master-dict.db` in the folder of the
/// running exe
///
/// `None` when the exe's path cannot be read.
pub fn default_master_dict() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(MASTER_DICT_FILE))
}

/// The default user dictionary: `%APPDATA%\Sekka\user-dict.db`
///
/// `None` when `APPDATA` is not set (it always is for a Windows user).
pub fn default_user_dict() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(user_dict_under(PathBuf::from(appdata)))
}

/// The user dictionary under an application data folder
fn user_dict_under(appdata: PathBuf) -> PathBuf {
    appdata.join("Sekka").join("user-dict.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_dict_sits_next_to_the_exe() {
        let path = default_master_dict().unwrap();
        assert_eq!(path.file_name().unwrap(), MASTER_DICT_FILE);
        let exe = std::env::current_exe().unwrap();
        assert_eq!(path.parent(), exe.parent());
    }

    #[test]
    fn user_dict_is_in_a_sekka_folder_of_appdata() {
        let path = user_dict_under(PathBuf::from("appdata"));
        assert_eq!(
            path,
            PathBuf::from("appdata").join("Sekka").join("user-dict.db")
        );
    }
}
