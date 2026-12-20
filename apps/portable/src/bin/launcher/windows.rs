use std::ptr::{copy_nonoverlapping, null, null_mut};

use windows_sys::Win32::{
    Foundation::CloseHandle,
    Globalization::{lstrcmpiW, lstrlenW},
    System::{
        Environment::{GetCommandLineW, SetCurrentDirectoryW, SetEnvironmentVariableW},
        LibraryLoader::GetModuleFileNameW,
        Threading::{CREATE_NO_WINDOW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW},
    },
    UI::Shell::{
        PATHCCH_ALLOW_LONG_PATHS, PATHCCH_MAX_CCH, PathCchAppendEx, PathCchRemoveFileSpec,
        PathFindFileNameW,
    },
};
use windows_sys::core::w;

// Use the CRT entry point directly so both GUI shortcuts stay small.
#[unsafe(no_mangle)]
pub extern "C" fn main() -> i32 {
    const CAPACITY: usize = PATHCCH_MAX_CCH as usize;
    let mut path_buf = [0u16; CAPACITY];
    let path = path_buf.as_mut_ptr();
    let mut command_buf = [0u16; CAPACITY];
    let command = command_buf.as_mut_ptr();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();

    // This single-threaded launcher exits immediately after CreateProcessW.
    // Both buffers stay live and NUL-terminated throughout the Win32 calls.
    unsafe {
        let len = GetModuleFileNameW(null_mut(), path, PATHCCH_MAX_CCH);
        if len == 0
            || len >= PATHCCH_MAX_CCH
            || SetEnvironmentVariableW(w!("NTE_GACHA_EXPORTER_LAUNCHER"), path) == 0
        {
            return 1;
        }

        // Existing updaters require both the root and app/ desktop entry points.
        let nested = lstrcmpiW(
            PathFindFileNameW(path),
            w!("nte-gacha-exporter-desktop.exe"),
        ) == 0;
        if PathCchRemoveFileSpec(path, CAPACITY) != 0
            || (nested && PathCchRemoveFileSpec(path, CAPACITY) != 0)
            || SetCurrentDirectoryW(path) == 0
            || SetEnvironmentVariableW(w!("NTE_GACHA_EXPORTER_PORTABLE_ROOT"), path) == 0
            || SetEnvironmentVariableW(w!("NTE_GACHA_EXPORTER_ROOT"), path) == 0
            || PathCchAppendEx(
                path,
                CAPACITY,
                w!("nte-gacha-exporter-cli.exe"),
                PATHCCH_ALLOW_LONG_PATHS,
            ) != 0
        {
            return 1;
        }

        // Pass the original launcher command line intact, including quoted admin payload paths.
        let prefix = w!("nte-gacha-exporter-cli.exe --desktop ");
        let original = GetCommandLineW();
        let prefix_len = lstrlenW(prefix) as usize;
        let original_len = lstrlenW(original) as usize + 1;
        if prefix_len + original_len >= CAPACITY {
            return 1;
        }
        copy_nonoverlapping(prefix, command, prefix_len);
        copy_nonoverlapping(original, command.add(prefix_len), original_len);
        if CreateProcessW(
            path,
            command,
            null(),
            null(),
            0,
            CREATE_NO_WINDOW,
            null(),
            null(),
            &startup,
            &mut process,
        ) == 0
        {
            return 1;
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    0
}
