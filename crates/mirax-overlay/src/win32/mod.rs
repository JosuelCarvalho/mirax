//! Apresentação no Windows: janela em camadas do overlay, ícone na bandeja,
//! atalhos globais e temporizador — **tudo numa única thread**, com uma
//! única fila de mensagens Win32.
//!
//! ## Organização do laço
//!
//! - Duas janelas da mesma classe: o **overlay** (`window.rs`: em camadas,
//!   transparente a cliques, nunca ativada) e uma **janela auxiliar** oculta
//!   que recebe as mensagens da bandeja, dos atalhos (`RegisterHotKey`), do
//!   temporizador (`SetTimer`, 150 ms) e do sistema ("TaskbarCreated",
//!   mudança de resolução, fim de sessão). O overlay não serve para isso:
//!   com `WS_EX_NOACTIVATE` ele não pode ir para o primeiro plano, o que o
//!   menu da bandeja exige.
//! - O `wndproc` **não toca no estado**: só traduz cada mensagem num
//!   [`Event`] e o enfileira. O laço `GetMessageW` → `DispatchMessageW`
//!   esvazia a fila depois de cada mensagem e trata os eventos com acesso
//!   exclusivo ao estado. Assim não há reentrância mesmo quando o menu da
//!   bandeja (`TrackPopupMenu`) roda o próprio laço modal e o temporizador
//!   continua disparando: os tiques ficam na fila até o menu fechar.
//! - Threads de fundo (verificação de atualizações, instalação, repasse do
//!   estado à bandeja) não mexem no núcleo da bandeja: entregam um
//!   [`Job`] a uma fila protegida por mutex e acordam o laço com
//!   `PostMessageW(WM_JOBS)` ([`JobQueue`]).
//!
//! ## Por que `windows-sys`
//!
//! Só precisamos de funções `extern` e constantes da API Win32; o crate
//! `windows-sys` é exatamente isso (sem COM, sem wrappers), compila rápido e
//! a versão 0.59 já vem no grafo de dependências (winit).

mod tray;
mod window;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::os::windows::io::IntoRawHandle;
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_DISK, FILE_TYPE_PIPE};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, SetStdHandle, STD_ERROR_HANDLE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_F9,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    PostMessageW, RegisterClassExW, RegisterWindowMessageW, SetTimer, TranslateMessage, MSG,
    WM_APP, WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::hotkeys::{self, Combo, HotkeyAction, Registration};
use crate::tick::{self, Tick};
use crate::tray::menu::Action;
use crate::tray::{start_threads, Dispatch, Job, TrayCore};
use crate::Overlay;

use tray::TrayIcon;
use window::OverlayWindow;

/// Mensagem de retorno do ícone da bandeja.
const WM_TRAY: u32 = WM_APP + 1;
/// Há [`Job`]s na fila (enviada pelas threads de fundo).
const WM_JOBS: u32 = WM_APP + 2;
const POLL_TIMER: usize = 1;
/// De quanto em quanto tempo reafirmar "sempre no topo".
const RAISE_EVERY: Duration = Duration::from_secs(1);

/// Erro de inicialização da janela.
#[derive(Debug)]
pub struct Win32Error(String);

impl Win32Error {
    fn last(what: &str) -> Self {
        // SAFETY: leitura do último erro da thread.
        let code = unsafe { GetLastError() };
        Self(format!(
            "{what} falhou: {}",
            std::io::Error::from_raw_os_error(code as i32)
        ))
    }
}

impl fmt::Display for Win32Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// O que o `wndproc` viu, para o laço tratar com acesso ao estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Tick,
    Hotkey(i32),
    TrayClick(u32),
    TaskbarCreated,
    DisplayChanged,
    Jobs,
    Quit,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// Mensagem "TaskbarCreated" (o Explorer reiniciou: recolocar o ícone).
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

fn push(event: Event) {
    EVENTS.with(|q| q.borrow_mut().push_back(event));
}

fn pop() -> Option<Event> {
    EVENTS.with(|q| q.borrow_mut().pop_front())
}

/// Texto UTF-16 terminado em zero para a API Win32.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Deixa o processo "per-monitor DPI aware (v2)": coordenadas e tamanhos em
/// pixels físicos, sem o Windows esticar (e borrar) a mira em 125%, 150%…
/// Chamar antes de criar qualquer janela. Falha (Windows antigo ou já
/// definido por manifesto) é ignorada.
pub fn enable_per_monitor_dpi() {
    // SAFETY: chamada simples, antes de qualquer janela.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Sem console (subsistema "windows"), o stderr não existe — ou é o
/// dispositivo NUL, quando o editor inicia o overlay com a saída descartada
/// — e as mensagens de diagnóstico se perderiam. Nesses casos passa a
/// gravá-las em `log` (recriado a cada início). Com stderr de verdade
/// (console, arquivo ou pipe de quem chamou), não muda nada.
pub fn redirect_stderr_if_missing(log: &Path) {
    // SAFETY: consulta/troca do handle padrão do próprio processo; o handle
    // do arquivo passa a pertencer ao processo até o fim (nunca fechado).
    unsafe {
        let current = GetStdHandle(STD_ERROR_HANDLE);
        let mut mode = 0;
        let useful = !current.is_null()
            && current as isize != -1
            && (GetConsoleMode(current, &mut mode) != 0
                || matches!(GetFileType(current), FILE_TYPE_DISK | FILE_TYPE_PIPE));
        if useful {
            return;
        }
        if let Some(dir) = log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(file) = File::create(log) {
            SetStdHandle(STD_ERROR_HANDLE, file.into_raw_handle());
        }
    }
}

/// Classe de janela compartilhada pelo overlay e pela janela auxiliar.
pub struct WindowClass {
    name: Vec<u16>,
    instance: HINSTANCE,
}

impl WindowClass {
    fn register() -> Result<Self, Win32Error> {
        let name = wide("MiraxOverlay");
        // SAFETY: GetModuleHandleW(null) = este executável; a estrutura
        // aponta para `name`, que vive tanto quanto a classe.
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassExW(&class) == 0 {
                return Err(Win32Error::last("RegisterClassExW"));
            }
            Ok(Self { name, instance })
        }
    }

    fn name(&self) -> *const u16 {
        self.name.as_ptr()
    }

    fn instance(&self) -> HINSTANCE {
        self.instance
    }
}

/// Janela oculta que recebe bandeja, atalhos, temporizador e avisos do sistema.
struct HostWindow(HWND);

impl HostWindow {
    fn create(class: &WindowClass) -> Result<Self, Win32Error> {
        let title = wide("Mirax");
        // SAFETY: classe registrada; janela nunca exibida.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.name(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                class.instance(),
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            Err(Win32Error::last("CreateWindowExW (auxiliar)"))
        } else {
            Ok(Self(hwnd))
        }
    }
}

impl Drop for HostWindow {
    fn drop(&mut self) {
        // SAFETY: janela criada por nós, destruída uma única vez.
        unsafe { DestroyWindow(self.0) };
    }
}

/// Fila de [`Job`]s das threads de fundo; acorda o laço com `WM_JOBS`.
struct JobQueue {
    /// HWND guardado como inteiro para a fila ser `Send + Sync`.
    hwnd: isize,
    jobs: Mutex<Vec<Job>>,
    closed: AtomicBool,
}

impl JobQueue {
    fn take(&self) -> Vec<Job> {
        std::mem::take(&mut *self.jobs.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Dispatch for JobQueue {
    fn dispatch(&self, job: Job) -> bool {
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(job);
        // SAFETY: PostMessageW pode ser chamado de qualquer thread.
        unsafe { PostMessageW(self.hwnd as HWND, WM_JOBS, 0, 0) != 0 }
    }
}

/// Atalhos registrados (desfeitos ao sair).
struct Hotkeys {
    hwnd: HWND,
    ids: Vec<i32>,
}

impl Hotkeys {
    fn register(hwnd: HWND) -> Self {
        let mut ids = Vec::new();
        for action in HotkeyAction::ALL {
            let result = hotkeys::register(action, |combo| {
                // SAFETY: janela válida; id único por ação.
                unsafe { RegisterHotKey(hwnd, action.id(), modifiers(combo), VK_F9 as u32) != 0 }
            });
            match result {
                Registration::Preferred(c) => {
                    eprintln!(
                        "mirax-overlay: atalho {} = {}",
                        c.label(),
                        action.description()
                    );
                    ids.push(action.id());
                }
                Registration::Fallback(c) => {
                    let [preferred, _] = action.candidates();
                    eprintln!(
                        "mirax-overlay: {} já está em uso por outro programa; usando {} para {}",
                        preferred.label(),
                        c.label(),
                        action.description()
                    );
                    ids.push(action.id());
                }
                Registration::Unavailable => eprintln!(
                    "mirax-overlay: aviso: nenhum atalho disponível para {}",
                    action.description()
                ),
            }
        }
        Self { hwnd, ids }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        for &id in &self.ids {
            // SAFETY: atalhos registrados nesta janela.
            unsafe { UnregisterHotKey(self.hwnd, id) };
        }
    }
}

fn modifiers(c: Combo) -> u32 {
    let mut m = MOD_NOREPEAT;
    if c.win {
        m |= MOD_WIN;
    }
    if c.ctrl {
        m |= MOD_CONTROL;
    }
    if c.alt {
        m |= MOD_ALT;
    }
    if c.shift {
        m |= MOD_SHIFT;
    }
    m
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wparam == POLL_TIMER => push(Event::Tick),
        WM_HOTKEY => push(Event::Hotkey(wparam as i32)),
        // Formato clássico (sem NOTIFYICON_VERSION_4): lParam = mensagem do mouse.
        WM_TRAY => push(Event::TrayClick(lparam as u32 & 0xFFFF)),
        WM_JOBS => push(Event::Jobs),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => push(Event::DisplayChanged),
        WM_QUERYENDSESSION => return 1,
        // Fim de sessão ou Gerenciador de Reinicialização (instalador): sair limpo.
        WM_ENDSESSION => {
            if wparam != 0 {
                push(Event::Quit);
            }
            return 0;
        }
        WM_CLOSE => {
            push(Event::Quit);
            return 0;
        }
        m if m != 0 && m == TASKBAR_CREATED.with(Cell::get) => push(Event::TaskbarCreated),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Roda o overlay até "Sair", remoção do arquivo de PID ou fim de sessão.
pub fn run(overlay: Overlay, poll: Duration) -> Result<(), Win32Error> {
    let Overlay {
        mut controller,
        tray: services,
        flags,
        pid_file,
    } = overlay;

    let class = WindowClass::register()?;
    let host = HostWindow::create(&class)?;
    let mut window = OverlayWindow::create(&class)?;
    let taskbar_created = wide("TaskbarCreated");
    // SAFETY: string terminada em zero.
    TASKBAR_CREATED.with(|c| c.set(unsafe { RegisterWindowMessageW(taskbar_created.as_ptr()) }));

    let jobs = Arc::new(JobQueue {
        hwnd: host.0 as isize,
        jobs: Mutex::new(Vec::new()),
        closed: AtomicBool::new(false),
    });
    let mut core = TrayCore::new(services, controller.state().clone(), flags.clone());
    let dispatcher: Arc<dyn Dispatch> = jobs.clone();
    core.set_dispatcher(dispatcher.clone());
    match start_threads(core.check_updates(), dispatcher) {
        Ok(notifier) => controller.observe(Box::new(notifier)),
        Err(e) => eprintln!("mirax-overlay: aviso: bandeja sem atualizações automáticas ({e})"),
    }
    let mut icon = TrayIcon::new(host.0, &core);
    let _hotkeys = Hotkeys::register(host.0);

    window.present(controller.frame());
    // SAFETY: janela auxiliar válida; o temporizador morre com ela.
    if unsafe { SetTimer(host.0, POLL_TIMER, poll.as_millis() as u32, None) } == 0 {
        return Err(Win32Error::last("SetTimer"));
    }

    let mut last_raise = Instant::now();
    let mut period = poll;
    // SAFETY: MSG é POD.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    'outer: loop {
        // SAFETY: laço de mensagens padrão da thread.
        let got = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
        if got == 0 || got == -1 {
            break; // WM_QUIT ou erro
        }
        // SAFETY: mensagem recebida acima.
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        while let Some(event) = pop() {
            match event {
                Event::Tick => {
                    if last_raise.elapsed() >= RAISE_EVERY {
                        window.raise();
                        last_raise = Instant::now();
                    }
                    match tick::next(&mut controller, &pid_file, &flags.quit) {
                        Tick::Idle => {}
                        Tick::Redraw(frame) => window.present(frame),
                        Tick::Quit => break 'outer,
                    }
                    // Pulso ativo: quadros mais frequentes; senão, só o
                    // intervalo normal de verificação.
                    let wanted = controller.next_delay(poll);
                    if wanted != period {
                        // SAFETY: mesmo temporizador criado acima (o id é reaproveitado).
                        if unsafe { SetTimer(host.0, POLL_TIMER, wanted.as_millis() as u32, None) }
                            != 0
                        {
                            period = wanted;
                        }
                    }
                }
                Event::Hotkey(id) => {
                    match HotkeyAction::from_id(id) {
                        Some(HotkeyAction::ToggleCrosshair) => {
                            core.toggle_visibility();
                            // Aplica já, sem esperar o próximo tique.
                            push(Event::Tick);
                        }
                        Some(HotkeyAction::OpenEditor) => core.perform(Action::OpenEditor),
                        None => {}
                    }
                    icon.sync(&core);
                }
                Event::TrayClick(mouse) => {
                    match mouse {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => core.perform(Action::OpenEditor),
                        WM_MBUTTONUP => {
                            let visible = core.visible();
                            core.perform(Action::SetVisible(!visible));
                            push(Event::Tick);
                        }
                        WM_RBUTTONUP => {
                            // Presets podem ter sido criados no editor desde a última vez.
                            core.reload_presets();
                            if let Some(action) = icon.show_menu(&core.menu()) {
                                core.perform(action);
                                push(Event::Tick);
                            }
                        }
                        _ => {}
                    }
                    icon.sync(&core);
                }
                Event::TaskbarCreated => icon.readd(&core),
                Event::DisplayChanged => window.reposition(),
                Event::Jobs => {
                    for job in jobs.take() {
                        job(&mut core);
                    }
                    icon.sync(&core);
                    // Uma instalação pode ter pedido para sair.
                    push(Event::Tick);
                }
                Event::Quit => break 'outer,
            }
        }
    }

    jobs.closed.store(true, Ordering::SeqCst);
    drop(jobs.take());
    // SAFETY: temporizador criado acima.
    unsafe { KillTimer(host.0, POLL_TIMER) };
    drop(icon);
    drop(window);
    Ok(())
}
