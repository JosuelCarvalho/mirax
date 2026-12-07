//! Embute no `mirax-overlay.exe` o ícone do Mirax e as informações de versão
//! (Propriedades › Detalhes; o Gerenciador de Tarefas mostra a
//! "Descrição do arquivo"). Só ao compilar **no** Windows para Windows: o
//! `winresource` precisa do `rc.exe` do Windows SDK (alvo MSVC). Na
//! compilação cruzada a partir do Linux os .exe saem sem ícone — o pacote
//! oficial é gerado no Windows (.github/workflows/windows.yml).
//!
//! Observação: `[target.'cfg(windows)'.build-dependencies]` é avaliado
//! para a máquina que compila, por isso o `#[cfg(windows)]` abaixo.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/brand/mirax.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/brand/mirax.ico")
            .set("ProductName", "Mirax")
            .set("FileDescription", "Mirax (mira sobreposta)")
            .set("CompanyName", "JosuelCarvalho")
            .set(
                "LegalCopyright",
                "© 2026 JosuelCarvalho — PolyForm Noncommercial 1.0.0",
            )
            .set("OriginalFilename", "mirax-overlay.exe")
            .set("InternalName", "mirax-overlay");
        if let Err(e) = res.compile() {
            panic!("não foi possível embutir o ícone e a versão no .exe: {e}");
        }
    }
}
