//! Acesso mínimo ao registro do Windows (só valores de texto em
//! `HKEY_CURRENT_USER`), usado pelo início automático e pela busca da Steam.

use std::io;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn err(code: u32) -> io::Error {
    io::Error::from_raw_os_error(code as i32)
}

/// Lê um valor `REG_SZ` de `HKCU\<subkey>`; `None` se não existir.
pub(crate) fn read_user_string(subkey: &str, value: &str) -> Option<String> {
    let (subkey, value) = (wide(subkey), wide(value));
    let mut bytes = 0u32;
    // SAFETY: primeira chamada só consulta o tamanho (buffer nulo).
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    if rc != ERROR_SUCCESS || bytes < 2 {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    // SAFETY: `buf` tem `bytes` bytes; a API grava o tamanho real de volta.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// Grava um valor `REG_SZ` em `HKCU\<subkey>` (cria a chave se preciso).
pub(crate) fn write_user_string(subkey: &str, value: &str, data: &str) -> io::Result<()> {
    let (subkey, value, data) = (wide(subkey), wide(value), wide(data));
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: parâmetros válidos; `key` recebe o handle aberto.
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(err(rc));
    }
    // SAFETY: `data` é UTF-16 terminado em zero; o tamanho é em bytes.
    let rc = unsafe {
        RegSetValueExW(
            key,
            value.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        )
    };
    // SAFETY: handle aberto acima, fechado uma única vez.
    unsafe { RegCloseKey(key) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(err(rc))
    }
}

/// Apaga o valor `HKCU\<subkey>\<value>`; não é erro se já não existir.
pub(crate) fn delete_user_value(subkey: &str, value: &str) -> io::Result<()> {
    let (subkey, value) = (wide(subkey), wide(value));
    // SAFETY: strings UTF-16 terminadas em zero.
    let rc = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, subkey.as_ptr(), value.as_ptr()) };
    match rc {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        other => Err(err(other)),
    }
}
