use std::sync::{Arc, Mutex};

use gpui_kit::Window;

#[derive(Clone, Debug, Default)]
pub struct TrayLabels {
    pub show_window: String,
    pub rescan_songs: String,
    pub exit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    RescanSongs,
    Exit,
}

pub struct TrayController {
    commands: async_channel::Receiver<TrayCommand>,
    labels: Arc<Mutex<TrayLabels>>,
    hwnd: isize,
}

impl TrayController {
    pub fn spawn(labels: TrayLabels) -> Result<Self, String> {
        #[cfg(windows)]
        {
            windows::spawn(labels)
        }
        #[cfg(not(windows))]
        {
            let _ = labels;
            Err("system tray is only available on Windows".to_owned())
        }
    }

    pub fn receiver(&self) -> async_channel::Receiver<TrayCommand> {
        self.commands.clone()
    }

    pub fn set_labels(&self, labels: TrayLabels) {
        if let Ok(mut current) = self.labels.lock() {
            *current = labels;
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        #[cfg(windows)]
        windows::close(self.hwnd);
    }
}

pub fn native_window_handle(window: &Window) -> Option<isize> {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        match <Window as HasWindowHandle>::window_handle(window)
            .ok()?
            .as_raw()
        {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

pub fn hide_window(hwnd: isize) {
    #[cfg(windows)]
    windows::set_visible(hwnd, false);
}

pub fn show_window(hwnd: isize) {
    #[cfg(windows)]
    windows::set_visible(hwnd, true);
}

#[cfg(windows)]
mod windows {
    use std::{ffi::c_void, ptr, sync::Arc, sync::Mutex, sync::mpsc, time::Duration};

    use async_channel::{Sender, unbounded};

    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
                DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW,
                GetWindowLongPtrW, HWND_MESSAGE, IDI_APPLICATION, IsIconic, LoadIconW,
                MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
                RegisterWindowMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
                SetWindowLongPtrW, ShowWindowAsync, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
                TrackPopupMenu, TranslateMessage, UnregisterClassW, WM_APP, WM_CLOSE,
                WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
            },
        },
    };

    use super::{TrayCommand, TrayController, TrayLabels};

    const TRAY_MESSAGE: u32 = WM_APP + 1;
    const TRAY_ICON_ID: u32 = 1;
    const TRAY_ICON_RESOURCE: usize = 1;
    const MENU_SHOW: usize = 1;
    const MENU_RESCAN: usize = 2;
    const MENU_EXIT: usize = 3;

    struct TrayContext {
        commands: Sender<TrayCommand>,
        labels: Arc<Mutex<TrayLabels>>,
        notify: NOTIFYICONDATAW,
        taskbar_created: u32,
    }

    impl Drop for TrayContext {
        fn drop(&mut self) {
            if !self.notify.hWnd.is_null() {
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &self.notify);
                }
            }
        }
    }

    pub(super) fn spawn(labels: TrayLabels) -> Result<TrayController, String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (command_tx, command_rx) = unbounded();
        let labels = Arc::new(Mutex::new(labels));
        let thread_labels = Arc::clone(&labels);
        std::thread::Builder::new()
            .name("zeedle-tray".into())
            .spawn(move || {
                if let Err(error) = run_tray_thread(thread_labels, command_tx, ready_tx) {
                    log::error!("system tray stopped: {error}");
                }
            })
            .map_err(|error| format!("failed to start system tray thread: {error}"))?;

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(hwnd)) => Ok(TrayController {
                commands: command_rx,
                labels,
                hwnd,
            }),
            Ok(Err(error)) => Err(error),
            Err(error) => Err(format!("system tray did not become ready: {error}")),
        }
    }

    pub(super) fn close(hwnd: isize) {
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    pub(super) fn set_visible(hwnd: isize, visible: bool) {
        if hwnd == 0 {
            return;
        }
        let hwnd = hwnd as HWND;
        unsafe {
            if visible {
                let command = if IsIconic(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                };
                ShowWindowAsync(hwnd, command);
                SetForegroundWindow(hwnd);
            } else {
                ShowWindowAsync(hwnd, SW_HIDE);
            }
        }
    }

    fn run_tray_thread(
        labels: Arc<Mutex<TrayLabels>>,
        commands: Sender<TrayCommand>,
        ready: mpsc::Sender<Result<isize, String>>,
    ) -> Result<(), String> {
        let class_name = wide("ZeedleTrayWindow");
        let window_name = wide("Zeedle");
        let taskbar_message = wide("TaskbarCreated");
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        if instance.is_null() {
            let error = "failed to get the application module handle".to_owned();
            let _ = ready.send(Err(error.clone()));
            return Err(error);
        }

        let icon = unsafe {
            let icon = LoadIconW(instance, TRAY_ICON_RESOURCE as *const u16);
            if icon.is_null() {
                LoadIconW(ptr::null_mut(), IDI_APPLICATION)
            } else {
                icon
            }
        };
        let window_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(tray_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: icon,
            hCursor: ptr::null_mut(),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        if unsafe { RegisterClassW(&window_class) } == 0 {
            let error = "failed to register the system tray window class".to_owned();
            let _ = ready.send(Err(error.clone()));
            return Err(error);
        }

        let taskbar_created = unsafe { RegisterWindowMessageW(taskbar_message.as_ptr()) };
        let mut notify = NOTIFYICONDATAW {
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: icon,
            ..NOTIFYICONDATAW::default()
        };
        copy_wide(&mut notify.szTip, "Zeedle");

        let context = Box::new(TrayContext {
            commands,
            labels,
            notify,
            taskbar_created,
        });
        let context_ptr = Box::into_raw(context);
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                instance,
                context_ptr.cast::<c_void>(),
            )
        };
        if hwnd.is_null() {
            unsafe {
                drop(Box::from_raw(context_ptr));
            }
            unsafe {
                UnregisterClassW(class_name.as_ptr(), instance);
            }
            let error = "failed to create the system tray window".to_owned();
            let _ = ready.send(Err(error.clone()));
            return Err(error);
        }

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, context_ptr as isize);
            (*context_ptr).notify.hWnd = hwnd;
        }
        if unsafe { Shell_NotifyIconW(NIM_ADD, &(*context_ptr).notify) } == 0 {
            unsafe {
                DestroyWindow(hwnd);
                drop(Box::from_raw(context_ptr));
                UnregisterClassW(class_name.as_ptr(), instance);
            }
            let error = "failed to add the system tray icon".to_owned();
            let _ = ready.send(Err(error.clone()));
            return Err(error);
        }
        log::info!("system tray icon ready (hwnd={})", hwnd as isize);
        let _ = ready.send(Ok(hwnd as isize));

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
            if result <= 0 {
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        unsafe {
            drop(Box::from_raw(context_ptr));
            UnregisterClassW(class_name.as_ptr(), instance);
        }
        Ok(())
    }

    unsafe extern "system" fn tray_wndproc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let context = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut TrayContext;
        if context.is_null() {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        let context = unsafe { &mut *context };

        match message {
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            TRAY_MESSAGE => {
                match lparam as u32 {
                    WM_LBUTTONUP => {
                        let _ = context.commands.try_send(TrayCommand::ShowWindow);
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd, context),
                    _ => {}
                }
                0
            }
            message if message == context.taskbar_created && message != 0 => {
                unsafe {
                    Shell_NotifyIconW(NIM_ADD, &context.notify);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    fn show_menu(hwnd: HWND, context: &TrayContext) {
        let labels = context
            .labels
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let show = wide(&labels.show_window);
        let rescan = wide(&labels.rescan_songs);
        let exit = wide(&labels.exit);
        drop(labels);

        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        unsafe {
            AppendMenuW(menu, MF_STRING, MENU_SHOW, show.as_ptr());
            AppendMenuW(menu, MF_STRING, MENU_RESCAN, rescan.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(menu, MF_STRING, MENU_EXIT, exit.as_ptr());
        }

        let mut point = POINT::default();
        unsafe {
            GetCursorPos(&mut point);
            SetForegroundWindow(hwnd);
        }
        let command = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                hwnd,
                ptr::null(),
            )
        } as usize;
        unsafe {
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }

        match command {
            MENU_SHOW => {
                let _ = context.commands.try_send(TrayCommand::ShowWindow);
            }
            MENU_RESCAN => {
                let _ = context.commands.try_send(TrayCommand::RescanSongs);
            }
            MENU_EXIT => {
                let _ = context.commands.try_send(TrayCommand::Exit);
            }
            _ => {}
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_wide(destination: &mut [u16], text: &str) {
        destination.fill(0);
        for (slot, character) in destination.iter_mut().zip(text.encode_utf16()) {
            *slot = character;
        }
    }
}
