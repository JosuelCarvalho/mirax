//! Textos da interface que mudam conforme o sistema (onde fica a bandeja,
//! como funciona o atalho, como a atualização acontece, exemplos de
//! caminho). Tudo o mais é igual no Linux e no Windows.

#[cfg(not(windows))]
mod texts {
    pub const TRAY_HINT: &str = "Fechar a janela não desliga a mira — ela continua ativa e fica \
                                 no ícone da bandeja (canto superior direito).";
    pub const AUTOSTART_LABEL: &str = "Iniciar com o sistema";
    pub const SHOW_SHORTCUT_HINT: &str = "Mostra ou esconde a mira sem encerrar o overlay.\n\
                                          Atalho: crie um no teclado do sistema com o comando \
                                          “mirax toggle” (veja a seção Overlay).";
    pub const IMAGE_PATH_HINT: &str = "/home/voce/Imagens/mira.png";
    pub const PREVIEW_PATH_HINT: &str = "/caminho/para/imagem.png";
    pub const UPDATE_AVAILABLE_HINT: &str = "Se o sistema pedir sua senha, é para instalar o \
                                             pacote. A mira reinicia sozinha no final.";
    pub const UPDATE_INSTALLING_HINT: &str = "Isso leva alguns segundos. Se aparecer um pedido \
                                              de senha, confirme para continuar.";
    pub const UPDATE_MANUAL: &str = "Esta cópia do Mirax não foi instalada pelo pacote, então \
                                     não se atualiza sozinha. Baixe a versão nova na página do \
                                     projeto.";
}

#[cfg(windows)]
mod texts {
    pub const TRAY_HINT: &str = "Fechar a janela não desliga a mira — ela continua ativa e fica \
                                 no ícone da bandeja, perto do relógio.";
    pub const AUTOSTART_LABEL: &str = "Iniciar com o Windows";
    pub const SHOW_SHORTCUT_HINT: &str =
        "Mostra ou esconde a mira sem encerrar o overlay.\nAtalho: Win+F9";
    pub const IMAGE_PATH_HINT: &str = r"C:\Users\voce\Pictures\mira.png";
    pub const PREVIEW_PATH_HINT: &str = r"C:\caminho\para\imagem.png";
    pub const UPDATE_AVAILABLE_HINT: &str =
        "O Mirax fecha durante a instalação e a mira volta sozinha no final.";
    pub const UPDATE_INSTALLING_HINT: &str = "Baixando a versão nova. Isso leva alguns segundos.";
    pub const UPDATE_MANUAL: &str = "Esta cópia do Mirax (versão portátil) não se atualiza \
                                     sozinha. Baixe a versão nova na página do projeto.";
}

pub use texts::*;
