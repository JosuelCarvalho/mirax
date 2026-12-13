//! Bindings do protocolo `cosmic-toplevel-info-unstable-v1` (COSMIC), gerados
//! em tempo de compilação a partir de `protocols/*.xml`. Estende o
//! `ext-foreign-toplevel-list-v1` com o estado das janelas (inclusive
//! "ativada" = em foco), que o protocolo `ext` sozinho não informa.

#![allow(dead_code, non_camel_case_types, unused_unsafe, unused_variables)]
#![allow(non_upper_case_globals, non_snake_case, unused_imports)]
#![allow(missing_docs, clippy::all)]

use smithay_client_toolkit::reexports::protocols::ext::foreign_toplevel_list::v1::client as ext_list;
use wayland_client;

use wayland_client::protocol::*;

pub mod __interfaces {
    use super::ext_list::__interfaces::*;
    use super::wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("protocols/cosmic-toplevel-info-unstable-v1.xml");
}
use self::__interfaces::*;
use ext_list::*;

wayland_scanner::generate_client_code!("protocols/cosmic-toplevel-info-unstable-v1.xml");
