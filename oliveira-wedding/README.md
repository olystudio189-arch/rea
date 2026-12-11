# Oliveira Wedding (nome provisório)
App Windows de culling de fotos de casamento (Sony ARW) com exportação de estrelas/rótulos para Lightroom Classic via XMP.

Pasta independente do resto do repositório. Stack: Tauri 2 (Rust + React). Passo 1: leitor de ARW + grade de miniaturas.

- `core/`: Rust. Lista ARW, lê EXIF e extrai o JPEG embutido (crate `rawler`, Rust puro; palpite no lugar do LibRaw, ver notas).
- `src-tauri/`: shell Tauri e comandos `scan_folder` e `thumbnail`.
- `ui/`: React, grade com carregamento sob demanda e setas do teclado.

Rodar no Windows: instalar Rust, Node e WebView2; depois `cd ui && npm i` e, na raiz, `cargo install tauri-cli` e `cargo tauri dev` dentro de `src-tauri`.
Ainda não testado com ARW reais.
