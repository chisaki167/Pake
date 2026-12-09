#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let shared_profile = format!("{}\\SharedWebView2Profile", local_app_data);
            unsafe {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", shared_profile);
            }
        }

        unsafe {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--process-per-site --enable-gpu-rasterization --enable-zero-copy --ignore-gpu-blocklist --js-flags=\"--max-old-space-size=512\" --disable-extensions --disable-background-networking",
            );
        }
        start_ram_cleaner();
    }

    #[cfg(target_os = "linux")]
    {
        unsafe {
            // Giảm bộ nhớ đệm và ép thu hồi RAM sớm cho nhân WebKitGTK trên Linux
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "0");
            std::env::set_var("JSC_useDFGJIT", "1");
            std::env::set_var("MALLOC_TRIM_THRESHOLD_", "65536");
        }
    }

    app_lib::run()
}

#[cfg(target_os = "windows")]
fn start_ram_cleaner() {
    std::thread::spawn(|| {
        #[repr(C)]
        struct ProcessEntry32W {
            dw_size: u32,
            cnt_usage: u32,
            th32_process_id: u32,
            th32_default_heap_id: usize,
            th32_module_id: u32,
            cnt_threads: u32,
            th32_parent_process_id: u32,
            pc_pri_class_base: i32,
            dw_flags: u32,
            sz_exe_file: [u16; 260],
        }

        unsafe extern "system" {
            fn GetCurrentProcess() -> isize;
            fn GetCurrentProcessId() -> u32;
            fn K32EmptyWorkingSet(hProcess: isize) -> i32;
            fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
            fn Process32FirstW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
            fn Process32NextW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
            fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> isize;
            fn CloseHandle(hObject: isize) -> i32;
        }

        let target: Vec<u16> = "msedgewebview2.exe".encode_utf16().collect();

        loop {
            std::thread::sleep(std::time::Duration::from_secs(180));
            unsafe {
                let my_pid = GetCurrentProcessId();
                K32EmptyWorkingSet(GetCurrentProcess());

                let snap = CreateToolhelp32Snapshot(0x00000002, 0);
                if snap != -1 && snap != 0 {
                    let mut entry: ProcessEntry32W = std::mem::zeroed();
                    entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                    if Process32FirstW(snap, &mut entry) != 0 {
                        loop {
                            let is_webview = entry.sz_exe_file.starts_with(&target)
                                && entry.sz_exe_file[target.len()] == 0;
                            if entry.th32_parent_process_id == my_pid || is_webview {
                                let h_proc =
                                    OpenProcess(0x0400 | 0x0100, 0, entry.th32_process_id);
                                if h_proc != 0 {
                                    K32EmptyWorkingSet(h_proc);
                                    CloseHandle(h_proc);
                                }
                            }
                            if Process32NextW(snap, &mut entry) == 0 {
                                break;
                            }
                        }
                    }
                    CloseHandle(snap);
                }
            }
        }
    });
}
