<div align="center">
  <img src="assets/icons/altair.png" alt="Ícone do Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Uma loja de apps e gerenciador de pacotes nativo e rápido para Windows, feito em Rust e GPUI.</strong></p>
  <p>Descubra, instale, atualize, organize e faça backup de aplicativos de desktop e ferramentas globais de desenvolvimento em um só app acelerado por GPU — zero Electron, zero WebView2, zero telemetria.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Baixar a versão mais recente" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Site do Altair" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <strong>Português (BR)</strong> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## Principais recursos

- **Descoberta curada e busca multifonte** — Pacotes iniciais com rotação automática (com pausar/reproduzir e indicadores), 4 apps aleatórios em **Destaques de hoje** renovados diariamente, catálogo remoto verificado com SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), busca instantânea SQLite FTS5, indexação opcional `source2.msix` e busca ao vivo no WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases e ferramentas dev.
- **Detalhes completos e opções por app** — Escolha fonte, escopo Usuário/Máquina, arquitetura (`x64`/`arm64`), diretório, modo portátil e argumentos personalizados, ou instale em lote.
- **Lista unificada de favoritos** — Marque com `★` em **Descobrir**, **Explorar**, **Biblioteca** e **Detalhes**, instale em um clique e exporte como `.toml`.
- **Biblioteca unificada, exclusões e limpeza** — Combina inventário ARP do Registro com fontes gerenciadas, **Lista de ignorados**, **Localizador de duplicatas** e **Desinstalação limpa**.
- **Central de atualizações segura e proteções** — Padrão **Notificar**, prévia **Revisar plano de atualização**, ignora auto-atualizadores e `Microsoft.Edge`, e respeita tela cheia/jogos, rede limitada, economia de bateria e horário silencioso.
- **Fila de atividade e terminal ao vivo** — Concorrência (`1`–`5`), pausar/retomar, cancelar, tentar como administrador e terminal com rolagem inteligente.
- **Gerenciador de inicialização do Windows** — Chaves Run do Registro, pastas de Inicialização, Tarefas Agendadas e MSIX.
- **Debloater e privacidade do Windows** — 5 abas guiadas por regras TOML validadas (`assets/debloat/*.toml`), selos de segurança, snapshots, reversão `.reg` e execução via `altair-elevator.exe` com um único UAC.
- **Pontos de restauração e recuperação** — Liste, crie e exclua pontos de restauração do sistema e abra o `rstrui.exe` diretamente.
- **Backups, configurações e pacotes** — Exportação/importação em `.toml`, UniGetUI `.ubundle`, WinGet JSON e `.ps1`, além de sincronização opcional com GitHub Secret Gist.
- **Personalização, atalhos e 8 idiomas** — 6 temas + importação `.toml`, Mica/Acrylic/Solid, densidade unificada (`Compacta`/`Confortável`/`Espaçosa`), paleta de comandos (`Ctrl+K`), `Alt+Left` para voltar, **segurar `Ctrl` (ou tecla personalizada)** para exibir os atalhos na tela, lembrete educado de apoio a cada 15 dias (desativável para sempre) e 8 idiomas.
- **Segurança de privilégio mínimo** — Executa sem privilégios; apenas operações de sistema usam `altair-elevator.exe`. Scoop de usuário nunca eleva. Verificação SHA-256 fail-closed.

## Download e instalação

Baixe em [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Distribuição | Melhor para | Detalhes |
| :--- | :--- | :--- |
| **Instalador Setup** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Maioria dos usuários | Menu Iniciar, início automático opcional e CLI no `PATH`. |
| **ZIP Portátil** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Uso portátil | Inclui `altair.portable`; dados e cache em `./data` e `./cache`. |

> [!NOTE]
> Binários não têm assinatura Authenticode, portanto o Windows SmartScreen pode alertar. Verifique com `SHA256SUMS.txt`, relatório ClamAV/VirusTotal ou `gh attestation verify <arquivo> --repo dcryptoniun/AltairAppStore`.

## Fontes de pacotes compatíveis

- **Desktop e Loja:** **WinGet**, **Microsoft Store**, **Scoop** (sem admin), **Chocolatey** (UAC), **GitHub Releases**
- **Ferramentas dev globais:** **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, **pip** *(desativado por padrão)*, **vcpkg** *(desativado por padrão)*
- **Somente inventário:** **Windows Registry (ARP)**

## Interface de linha de comando (CLI)

```powershell
altair ui                                       # Abrir ou focar a GUI
altair sync                                     # Sincronizar catálogo remoto e Scoop
altair check                                    # Verificar atualizações pendentes
altair list [--updates] [--source <p>] [--json] # Listar apps ou atualizações
altair favorites [--export favorites.toml]      # Ver ou exportar favoritos
altair update --all                             # Atualizar tudo sem GUI
altair export --format toml --out apps.toml     # Exportar (toml | winget-json | ps1)
altair debloat status [--json]                  # Status do debloater e build do OS
altair debloat plan --preset safe-recommended   # Prévia sem alterações
altair debloat apply --preset safe-recommended  # Snapshot, aplicar e verificar
altair debloat undo --latest                    # Reverter último snapshot
```

Códigos de saída: `0` sucesso · `1` erro · `2` argumentos inválidos · `3` provedor indisponível · `4` falha parcial.

## Compilar do código-fonte

Requer Windows 10/11, [rustup](https://rustup.rs/), Visual Studio Build Tools (C++ e Windows SDK) e WinGet:

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## Estrutura do projeto

| Crate | Responsabilidade |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modelos, configurações, temas, Fluent i18n, bundles |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5, parser `source2.msix`, sync SHA-256 |
| [`altair-pm`](crates/altair-pm) | Provedores, inventário ARP, elevação, limpeza, proteções |
| [`altair-app`](crates/altair-app) | UI GPUI, CLI (`altair.com`), bandeja, `altair-elevator.exe` |

## Contribuição, segurança e licença

- Leia [CONTRIBUTING.md](CONTRIBUTING.md) e [SECURITY.md](SECURITY.md).
- Apoie o Altair: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Licença dupla [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).
