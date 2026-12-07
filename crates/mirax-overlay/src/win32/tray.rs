//! Backend Windows da bandeja: `Shell_NotifyIconW` + menu `TrackPopupMenu`,
//! na mesma thread (e na janela auxiliar) do laço do overlay.
//!
//! Implementação mínima própria em vez do crate `tray-icon`: ele cria a
//! própria janela oculta e entrega eventos por canais, o que exigiria uma
//! segunda ponte com o nosso laço; aqui tudo — overlay, bandeja, atalhos e
//! temporizador — passa pela mesma fila de mensagens, sem dependências novas.
//!
//! - clique esquerdo (ou duplo): abrir o editor;
//! - clique do meio: mostrar/esconder a mira;
//! - clique direito: o menu de [`crate::tray::menu::build`].

use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, LoadIconW, LoadImageW, PostMessageW, SetForegroundWindow, TrackPopupMenu,
    HICON, HMENU, ICONINFO, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WM_NULL,
};

use super::{wide, WM_TRAY};
use crate::tray::icon::crosshair_icon_bgra;
use crate::tray::menu::{escape_win32_mnemonic, Action, Entry};
use crate::tray::{TrayCore, TITLE};

/// Identificador do ícone dentro da nossa janela.
const ICON_UID: u32 = 1;
/// Recurso do ícone do app embutido no .exe (build.rs / winresource).
const APP_ICON_RESOURCE: usize = 1;

/// Ícone na área de notificação.
pub struct TrayIcon {
    hwnd: HWND,
    icon: HICON,
    /// O ícone é nosso (criado a partir da mira) e precisa de DestroyIcon.
    owned: bool,
    /// Conteúdo exibido (para só atualizar quando mudar).
    shown: Option<(Vec<u8>, String)>,
    added: bool,
}

impl TrayIcon {
    /// Cria o ícone. Falhar aqui não é fatal: o overlay segue sem bandeja
    /// (e tenta de novo quando o Explorer reiniciar).
    pub fn new(hwnd: HWND, core: &TrayCore) -> Self {
        let mut tray = Self {
            hwnd,
            icon: ptr::null_mut(),
            owned: false,
            shown: None,
            added: false,
        };
        tray.sync(core);
        tray
    }

    /// Recoloca o ícone (o Explorer reiniciou: mensagem "TaskbarCreated").
    pub fn readd(&mut self, core: &TrayCore) {
        self.added = false;
        self.shown = None;
        self.sync(core);
    }

    /// Atualiza ícone e dica se algo mudou.
    pub fn sync(&mut self, core: &TrayCore) {
        let size = small_icon_size();
        let (image, faded) = core.icon_source();
        let pixels = crosshair_icon_bgra(image, size, faded);
        let tip = format!("{TITLE} — {}", core.tooltip());
        if self.added && self.shown.as_ref() == Some(&(pixels.clone(), tip.clone())) {
            return;
        }

        let (icon, owned) = match icon_from_bgra(&pixels, size) {
            Some(icon) => (icon, true),
            None => app_icon(size),
        };
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        copy_wide(&mut data.szTip, &tip);
        let op = if self.added { NIM_MODIFY } else { NIM_ADD };
        // SAFETY: estrutura preenchida com cbSize correto.
        let ok = unsafe { Shell_NotifyIconW(op, &data) } != 0;
        if ok {
            self.added = true;
            self.release_icon();
            self.icon = icon;
            self.owned = owned;
            self.shown = Some((pixels, tip));
        } else {
            if owned {
                // SAFETY: ícone criado acima e não entregue ao sistema.
                unsafe { DestroyIcon(icon) };
            }
            if !self.added {
                eprintln!(
                    "mirax-overlay: aviso: ícone na bandeja indisponível; o overlay continua sem ele"
                );
            }
        }
    }

    /// Mostra o menu no cursor e devolve a ação escolhida (se houver).
    pub fn show_menu(&self, entries: &[Entry]) -> Option<Action> {
        let mut actions = Vec::new();
        let menu = build_menu(entries, &mut actions)?;
        let mut cursor = POINT { x: 0, y: 0 };
        // SAFETY: menu válido; a janela auxiliar precisa estar em primeiro
        // plano para o menu fechar ao clicar fora (comportamento documentado
        // do TrackPopupMenu), e o WM_NULL depois evita que ele reabra.
        let chosen = unsafe {
            GetCursorPos(&mut cursor);
            SetForegroundWindow(self.hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                cursor.x,
                cursor.y,
                0,
                self.hwnd,
                ptr::null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            id
        };
        // Ids começam em 1 (0 = menu fechado sem escolha).
        usize::try_from(chosen)
            .ok()
            .and_then(|id| id.checked_sub(1))
            .and_then(|i| actions.get(i).cloned())
    }

    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: NOTIFYICONDATAW é POD; zerado é um valor válido.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = ICON_UID;
        data
    }

    fn release_icon(&mut self) {
        if self.owned && !self.icon.is_null() {
            // SAFETY: ícone criado por nós e já substituído na bandeja.
            unsafe { DestroyIcon(self.icon) };
        }
        self.icon = ptr::null_mut();
        self.owned = false;
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let data = self.data();
            // SAFETY: remove o ícone que adicionamos.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
        }
        self.release_icon();
    }
}

/// Monta o HMENU (com submenus) e a tabela id → ação.
fn build_menu(entries: &[Entry], actions: &mut Vec<Action>) -> Option<HMENU> {
    // SAFETY: menus criados aqui são destruídos pelo chamador (DestroyMenu
    // destrói também os submenus anexados).
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for entry in entries {
            match entry {
                Entry::Item { label, action } => {
                    actions.push(action.clone());
                    append(menu, MF_STRING, actions.len(), label);
                }
                Entry::Check {
                    label,
                    checked,
                    action,
                } => {
                    actions.push(action.clone());
                    let flags = if *checked {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    append(menu, flags, actions.len(), label);
                }
                Entry::Disabled { label } => append(menu, MF_STRING | MF_GRAYED, 0, label),
                Entry::Submenu { label, entries } => {
                    if let Some(sub) = build_menu(entries, actions) {
                        append(menu, MF_POPUP, sub as usize, label);
                    }
                }
                Entry::Separator => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                }
            }
        }
        Some(menu)
    }
}

/// # Safety
/// `menu` deve ser um HMENU válido.
unsafe fn append(menu: HMENU, flags: u32, id: usize, label: &str) {
    let text = wide(&escape_win32_mnemonic(label));
    AppendMenuW(menu, flags, id, text.as_ptr());
}

/// Lado do ícone pequeno do sistema (16 px a 100%, 20/24 px em escalas maiores).
fn small_icon_size() -> u32 {
    // SAFETY: consulta simples de métrica.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    if size > 0 {
        size as u32
    } else {
        16
    }
}

/// HICON de 32 bits a partir de pixels B,G,R,A (alfa não pré-multiplicado).
/// `None` se a mira não tem nenhum pixel visível.
fn icon_from_bgra(pixels: &[u8], size: u32) -> Option<HICON> {
    if !pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 0) {
        return None;
    }
    let side = size as i32;
    // SAFETY: DIB de 32 bits do tamanho exato dos pixels; os bitmaps são
    // copiados por CreateIconIndirect e liberados em seguida.
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut core::ffi::c_void = ptr::null_mut();
        let color = CreateDIBSection(
            ptr::null_mut(),
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        );
        if color.is_null() || bits.is_null() {
            return None;
        }
        let len = (size * size * 4) as usize;
        ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), len.min(pixels.len()));
        // Máscara monocromática zerada: com cor de 32 bits, vale o alfa.
        let stride = (size as usize).div_ceil(16) * 2;
        let mask_bits = vec![0u8; stride * size as usize];
        let mask = CreateBitmap(side, side, 1, 1, mask_bits.as_ptr().cast());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        if !mask.is_null() {
            DeleteObject(mask);
        }
        (!icon.is_null()).then_some(icon)
    }
}

/// Ícone do Mirax embutido no .exe; sem ele, o ícone genérico do Windows.
/// Devolve também se o ícone precisa de `DestroyIcon` (o de `LoadImageW`
/// sem `LR_SHARED` precisa; o compartilhado de `LoadIconW`, não).
fn app_icon(size: u32) -> (HICON, bool) {
    // SAFETY: recurso do próprio módulo (MAKEINTRESOURCE(1)).
    unsafe {
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
        let icon = LoadImageW(
            module,
            APP_ICON_RESOURCE as *const u16,
            IMAGE_ICON,
            size as i32,
            size as i32,
            LR_DEFAULTCOLOR,
        );
        if icon.is_null() {
            (LoadIconW(ptr::null_mut(), IDI_APPLICATION), false)
        } else {
            (icon, true)
        }
    }
}

/// Copia `text` para um campo UTF-16 de tamanho fixo (truncando e terminando em zero).
fn copy_wide(dst: &mut [u16], text: &str) {
    let max = dst.len().saturating_sub(1);
    let mut n = 0;
    for (slot, unit) in dst.iter_mut().zip(text.encode_utf16().take(max)) {
        *slot = unit;
        n += 1;
    }
    if let Some(end) = dst.get_mut(n) {
        *end = 0;
    }
}
