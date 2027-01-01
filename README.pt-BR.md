<div align="center">
  <img src="assets/icons/altair.png" alt="Ícone do Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Uma loja de aplicativos e gerenciador de pacotes rápido e nativo para Windows, feito em Rust e GPUI.</strong></p>
  <p>Descubra, instale, atualize, organize e faça backup de aplicativos de desktop e ferramentas globais de desenvolvimento em um só app acelerado por GPU — zero Electron, zero WebView2, zero telemetria.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Baixar a versão mais recente" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Site do Altair" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="Status da CI" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Total de downloads" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="Estrelas no GitHub" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 e 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Feito com Rust e GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="Licença MIT e Apache 2.0" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Listado no Rustyard" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <strong>Português (BR)</strong> ·
    <a href="README.zh-CN.md">简体中文</a> ·
    <a href="README.zh-TW.md">繁體中文</a> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## Capturas de tela

<p align="center">
  <img src="screenshots/home.png" alt="Tela inicial Descobrir do Altair com apps Windows selecionados e pacotes iniciais" width="880" />
</p>

| Navegar e pesquisar | Pacotes iniciais |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Navegar por aplicativos e pesquisar fontes de pacotes com filtros" width="430" /> | <img src="screenshots/starter-packs.png" alt="Pacotes iniciais selecionados e bundles TOML personalizados" width="430" /> |

| Biblioteca instalada | Central de atualizações |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Biblioteca de aplicativos instalados com ações e menus" width="430" /> | <img src="screenshots/updates.png" alt="Central de atualizações com diferenças de versão, selos de segurança e saúde das fontes" width="430" /> |

| Aplicativos na inicialização | Configurações e personalização |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Gerenciador de inicialização do Windows" width="430" /> | <img src="screenshots/settings.png" alt="Configurações, provedores, temas e controles de backup do Altair" width="430" /> |

## Principais recursos

- **Descoberta curada e busca multifonte** — Explore coleções, categorias, pacotes iniciais com rotação automática (pausar/reproduzir e indicadores), 4 apps **Destaques de hoje** renovados diariamente, catálogo remoto verificado por SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), busca instantânea SQLite FTS5, indexação opcional do `source2.msix` do WinGet e busca ao vivo em WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases e registros de ferramentas dev.
- **Detalhes ricos e opções por app** — Veja descrições, ícones, capturas, notas de lançamento, versões e editor. Escolha fonte, escopo Usuário/Máquina, arquitetura (`x64`/`arm64`), pasta de instalação, modo portátil e argumentos personalizados, ou instale vários apps em lote.
- **Lista unificada de favoritos** — Marque apps com `★` em **Descobrir**, **Navegar**, **Biblioteca** e **Detalhes** independentemente de versões fixadas, veja a estante recolhível **Seus favoritos** em Descobrir, filtre por **Favoritos primeiro**, instale favoritos ausentes em um clique e exporte em um bundle `.toml` reutilizável.
- **Biblioteca unificada, detecção em múltiplos discos e limpeza** — Combina o inventário ARP do Registro do Windows com fontes gerenciadas, **fontes externas de releases** (**GitLab**, **Gitea / Forgejo / Codeberg**, rastreamento somente via navegador do **itch.io** e **Dolphin Emulator** com downloads diretos para Windows e atualizações `.zip` que preservam dados), **autodetecção em múltiplos discos** (todos os discos fixos + USB/removíveis opcionais, raízes Scoop em vários discos, `PortableApps`, executáveis `.exe` portáteis soltos e recibos `altair-portable.json` com status por raiz e detecção de sobreposição), **pastas de varredura personalizadas** e **pastas de apps fixadas** (seletor nativo, profundidade por pasta, filtros de disco, exclusões, selos de origem/confiança com ocultação segura para pastas heurísticas), **verificação de localização pós-atualização** e **backups pré-atualização por manifesto**, uma ação principal por linha mais menus extras e de contexto, aba **Favoritos**, **Lista de ignorados** (separada de apps fixados), **Localizador de duplicados** (preserva `%AppData%` compartilhado) e inspeção de resíduos na **Desinstalação limpa**.
- **Central de atualizações segura, preservação de local e proteções inteligentes** — Por padrão **Apenas notificar** (**Atualização automática silenciosa** opcional), **preserva locais de instalação personalizados nas atualizações** via WinGet (`--location`), upgrades limpos, elevados com UAC e portáteis do GitHub no local (padrões configuráveis de preservação de dados, snapshots de segurança, travamento de local e raiz padrão global), prévia de lotes em **Revisar plano de atualização** (versões, fonte, escopo, pasta preservada/travada, UAC, apps em execução, mudança de instalador), ignora auto-atualizadores e `Microsoft.Edge` por padrão, e respeita proteções de Jogos/Tela cheia, Rede limitada, Economia de bateria e Horário silencioso.
- **Fila de atividades e terminal ao vivo** — Atualizações ativas saem de **Atualizações** para a **Fila de atividades**, agrupadas em *Ativas e na fila*, *Requer atenção* e *Concluídas* com **Cancelar tudo**, **Cancelar** individual, concorrência (`1`–`5`), pausa/retomada, tentar novamente/admin/upgrade limpo, reinício seguro para auto-atualização e gaveta de terminal com rolagem automática inteligente.
- **Saúde das fontes, bancada de hooks e busca em configurações** — Atualiza buckets do Scoop automaticamente em verificações online, inclui resumo recolhível de saúde e **Caminhos avançados de execução**, nova tentativa por provedor, reparo de fontes WinGet, sincronização de pins WinGet, caminhos personalizados de ferramentas, **Busca em configurações** em tempo real e **Bancada de hooks PowerShell** (chips de variáveis de ambiente, escopos de operação, interrupção rápida em erro, tempo limite e prévia em dry-run).
- **Gerenciador de inicialização do Windows** — Inspecione, alterne, fixe e remova chaves Run do Registro (incluindo `WOW6432Node`), pastas de inicialização, tarefas agendadas de logon/boot e tarefas MSIX, limpando alvos ausentes.
- **Rastreador real de espaço ocupado por app** — Diretamente na **Biblioteca**, mede o uso real em disco de cada app dividido em **Binários**, **Dados do usuário** e **Cache e Temp** (sem contagem dupla via subtração pai-filho), com resolvedor compartilhado `app_paths` (WinGet/Win32, Scoop ignorando junctions `current`, Chocolatey, GitHub Portable e AppX/MSIX) e pool em segundo plano Win32 `FindFirstFileExW` não bloqueante (`THREAD_MODE_BACKGROUND_BEGIN`, proteção de reparse/cloud-placeholder e relatório parcial para `WindowsApps`). Cacheia tamanhos em SQLite (`app_footprint_cache`, TTL 24h + fallback `~EstimatedSize`), adiciona **Barra de resumo** (`apps · total · cache limpável` + **Reescanear tamanhos** + **Abrir limpador**), ordenação `Tamanho ↓`/`Tamanho ↑`/`Cache ↓`, filtro **Cache grande** (`> 250 MB` ou `> 30%`), alertas âmbar e gaveta **Detalhamento de armazenamento** com barra empilhada de 3 segmentos, selos de confiança, caminhos excluídos *"Possivelmente relacionados"*, **Abrir no Explorador**, **Limpar cache** (gera recibo) e **Desinstalação profunda**.
- **Limpador de armazenamento e manutenção** — Tela lateral **Limpador de armazenamento**, manual e com prévia prévia: **Nível 1 (Pacotes e loja):** cache/logs do Altair, temp do WinGet, caches do Scoop/Chocolatey e sobras órfãs; **Nível 2 (Lixo seguro do Windows):** Temp de usuário (`>24h`), Temp do sistema (`UAC`), despejos de falha e WER (`UAC parcial`), miniaturas e shaders GPU, Windows Update e Otimização de entrega (pausa/reinício de `wuauserv` sob `UAC`) e Lixeira; **Nível 3 (Caches opcionais avançados e dev):** caches HTTP/GPU de navegadores (sem cookies/logins, pulados se em execução), caches dev (`cargo`, `npm`, `pnpm`, `yarn`, `pip`, `NuGet`, `Gradle`) e caches de mídia (`Discord`, `Slack`, `VS Code`, `Spotify`, `Steam`). Cada categoria traz descrições claras, selos de confiança/elevação (`Recomendado`, `Seguro limpar`, `Revisar primeiro`, `Opcional`, `Admin / UAC`, `UAC parcial`, `Em execução`), prévia expansível com caixas individuais, arquivos bloqueados ignorados, revalidação de lista protegida em `altair-elevator.exe`, exclusões explícitas (sem limpador de registro, `Prefetch`, otimizador de RAM, cookies ou `Downloads`) e **Histórico e recibos** JSON locais.
- **Debloater e otimizador de privacidade do Windows** — Tela dedicada **Debloater** (5 abas: *Visão geral e presets*, *Apps bloatware*, *Privacidade e IA*, *Sistema e UI*, *Snapshots e reversão*) guiada por regras TOML declarativas validadas (`assets/debloat/*.toml`). Inclui busca ao vivo, selos de segurança de 3 níveis (`Seguro`/`Moderado`/`Avançado`), classificação AppX em 3 vias com reinstalação Store/WinGet clicável (inclusive de snapshots), bloqueios imutáveis, detecção de build Win10/11 e MDM, detecção de desvio pós-atualização, prévia de diff antes de aplicar, verificação pós-aplicação e resumo, snapshots JSON fail-closed + arquivos `.reg` UTF-16LE clicáveis (registro, serviços, tarefas agendadas, recursos opcionais + sequência de ponto de restauração), execução `altair-elevator.exe` com uma única UAC, **Importar / Exportar perfil** `.toml` e reversão em 1 clique.
- **Pontos de restauração e gerenciador de recuperação** — Tela **Recuperação** e ação na paleta de comandos para listar, criar e excluir pontos de restauração do sistema Windows (`srclient.dll` + `Get-ComputerRestorePoint` via `altair-elevator.exe`), abrir o assistente oficial (`rstrui.exe`) e Proteção do sistema (`SystemPropertiesProtection.exe`), e ir direto aos backups de quarentena ou auditoria de órfãos em `Program Files`.
- **Backups, sincronização de configurações e pacotes** — Exporte/importe apps instalados (`.toml`, UniGetUI `.ubundle`/`.json`, WinGet JSON, PowerShell `.ps1`), agende backups locais com sincronização opcional em GitHub Secret Gist e **faça backup, exporte ou importe as configurações do app** (`.toml`, backup automático antes de importar e excluindo tokens do Gerenciador de Credenciais).
- **Personalização nativa e localização** — 14 temas integrados (incl. **Glass**, **Milk**, **Chai**, **Coffee**, **Retro**, **CRT**, **Cyberpunk** e **Hacker**) mais importação/exportação `.toml`; presets bloqueiam destaque e fundo recomendados enquanto edições criam um tema **Custom** local (**Salvar nos temas**, **Exportar .toml**, **Redefinir**); fundos Mica/Acrylic/Solid, sincronização de cor do Windows, escala 90%–115%, densidade unificada `Compacta`/`Confortável`/`Espaçosa` em **Biblioteca**, **Atualizações**, **Fila** e **Inicialização**, barra lateral agrupada (**Loja**, **Gerenciar**, **Sistema**, **App**), paleta de comandos (`Ctrl+K`), atalhos reconfiguráveis (incl. `Alt+Esquerda` voltar), overlay de atalhos ao segurar `Ctrl`, seção multirrepositório **Colaboradores da comunidade** em **Sobre** (patentes, carimbos e selos de mantenedores no app, catálogo e site), lembrete opcional de apoio solo-dev (a cada 15 dias, ocultável permanentemente), Movimento Reduzido e 12 idiomas (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`).
- **Elevação de privilégio mínimo e segurança local** — Opera sem privilégios como usuário padrão; apenas operações de máquina passam pelo utilitário permitido `altair-elevator.exe` via UAC. Instalações Scoop por usuário nunca pedem elevação. A verificação SHA-256 falha de forma fechada (fail-closed) em atualizações do catálogo e do próprio app (rejeitando arquivos inválidos), e os tokens ficam no Gerenciador de Credenciais do Windows.

## Download e instalação

Baixe a versão mais recente em [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Distribuição | Ideal para | Detalhes |
| :--- | :--- | :--- |
| **Instalador** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Maioria dos usuários | Integração com o Menu Iniciar, inicialização e registro CLI no `PATH` opcionais, desinstalação padrão. |
| **ZIP portátil** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Uso portátil / isolado | Inclui o marcador `altair.portable`; mantém config, catálogo e cache em `./data` e `./cache`. |

> [!NOTE]
> Os binários de release não são assinados com Authenticode; o Windows SmartScreen pode alertar em novas versões. Verifique a integridade com `SHA256SUMS.txt` (`Get-FileHash <arquivo> -Algorithm SHA256`), o relatório ClamAV/VirusTotal na página do release ou `gh attestation verify <arquivo> --repo dcryptoniun/AltairAppStore`.

## Fontes de pacotes compatíveis

| Categoria | Fontes |
| :--- | :--- |
| **Desktop & Loja** | **WinGet**, **Microsoft Store** (`msstore`, sem frameworks), **Scoop** (sem elevação), **Chocolatey** (UAC), **GitHub Releases** (instalador/portátil e acompanhamento de apps não gerenciados) |
| **Ferramentas globais de dev** | **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery** (`CurrentUser`), **Bun**, **pip** *(desativado por padrão)*, **vcpkg** *(desativado por padrão)* |
| **Somente inventário** | **Registro do Windows (ARP)** exibe apps de desktop existentes ao lado dos provedores gerenciados |

Os provedores de ferramentas dev gerenciam apenas toolchains **globais** e nunca alteram virtualenvs ou lockfiles locais de projetos.

## Interface de linha de comando (CLI)

A CLI do Windows (`altair.com` / `altair.exe`) suporta scripts e verificações agendadas em segundo plano (adicione ao `PATH` pelo instalador ou em **Configurações → Atalhos**):

```powershell
altair ui                                       # Abrir ou focar a interface gráfica
altair --version                                # Exibir a versão do Altair
altair doctor [--json]                          # Inspecionar caminhos, elevação, catálogo e provedores
altair sync                                     # Sincronizar catálogo remoto e buckets do Scoop
altair check [--source <p>] [--json]            # Verificar atualizações pendentes nas fontes ativas
altair list [--updates] [--source <p>] [--json] # Inventário local unificado ou atualizações pendentes
altair search <query> [--source <p>] [--limit <n>] [--json] # Pesquisar no catálogo local (offline)
altair clean scan [--age-hours <n>] [--json]    # Prévia somente leitura de lixo e caches recuperáveis
altair clean receipts [--limit <n>] [--json]    # Ver recibos locais salvos do limpador
altair favorites [--json] [--export f.toml] [--force] # Ver ou exportar favoritos unificados
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # Verificar hosts externos
altair update --all                             # Executar todas as atualizações sem GUI
altair update --id Git.Git                      # Atualizar um pacote WinGet específico
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # Exportar (toml | winget-json | ps1)
altair debloat status [--json]                  # Pontuação de limpeza, build do SO e contagem de bloat
altair debloat presets                          # Listar presets de debloat selecionados
altair debloat plan --preset safe-recommended   # Prévia diff em dry-run (ou --profile file.toml)
altair debloat apply --preset safe-recommended  # Snapshot, aplicar e verificar (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # Validar/pré-visualizar (ou aplicar) perfil salvo
altair debloat undo --latest                    # Reverter o último snapshot (UAC única)
altair debloat export profile.toml              # Exportar perfil de ajustes aplicados
```

Códigos de saída: `0` sucesso / atualizado · `1` falha · `2` argumentos/ID inválidos · `3` provedor indisponível · `4` falha parcial no lote.  
Flags de janela: `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`).

## Selos para desenvolvedores

Se o seu app estiver em [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), incorpore um selo **Listed on Altair** ou **Install with Altair** no README, documentação ou site. Use o gerador interativo em **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** para copiar snippets Markdown, HTML, reStructuredText, AsciiDoc ou BBCode em 7 cores (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`).

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky.svg" alt="Listed on Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-indigo.svg" alt="Listed on Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-emerald.svg" alt="Listed on Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-slate.svg" alt="Listed on Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-violet.svg" alt="Listed on Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-amber.svg" alt="Listed on Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-rose.svg" alt="Listed on Altair (rose)" height="20" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky.svg" alt="Install with Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo.svg" alt="Install with Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald.svg" alt="Install with Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-slate.svg" alt="Install with Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-violet.svg" alt="Install with Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-amber.svg" alt="Install with Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-rose.svg" alt="Install with Altair (rose)" height="20" /></a>
</p>

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky-md.svg" alt="Install with Altair (medium, sky)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-md.svg" alt="Install with Altair (medium, indigo)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald-md.svg" alt="Install with Altair (medium, emerald)" height="36" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky-lg.svg" alt="Listed on Altair App Store (large, sky)" height="54" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-lg.svg" alt="Install with Altair App Store (large, indigo)" height="54" /></a>
</p>

```markdown
<!-- Large button badge (54px) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo-lg.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Medium button badge (36px) -->
[![Listed on Altair](https://altair.gerstudio.com/badges/listed-sky-md.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Listed on Altair (default sky blue, compact 20px) -->
[![Listed on Altair](https://altair.gerstudio.com/badge.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Install with Altair (pick any color: sky | indigo | emerald | slate | violet | amber | rose) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)
```

- O link com `?launch=1` permanece HTTPS seguro no GitHub/GitLab/PyPI, tenta abrir seu app diretamente no Altair (`altair://app/<slug>` na v0.6.3+) e volta suavemente para a página web se o Altair não estiver instalado.
- URLs estáticas de SVG: `/badge.svg` (sky compacto padrão, `102×20`), `/badges/listed-<color>.svg` (`102×20`), `/badges/install-<color>.svg` (`114×20`), `/badges/listed-<color>-md.svg` (`152×36`), `/badges/install-<color>-md.svg` (`164×36`), `/badges/listed-<color>-lg.svg` (`220×54`) e `/badges/install-<color>-lg.svg` (`236×54`).
- PRs externos de submissão de apps em [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) também recebem automaticamente um snippet opcional recolhível de selo para o README após o merge.
- Ainda não está listado? [Envie um PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) ou [sugira seu app](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) em [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).

## Compilar do código-fonte

Requer Windows 10/11, [rustup](https://rustup.rs/) (fixado via [`rust-toolchain.toml`](rust-toolchain.toml)), Visual Studio Build Tools (workload C++ + Windows SDK) e WinGet.

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# Compilar instalador (requer Inno Setup): .\packaging\windows\build-installer.ps1
```

## Estrutura do projeto

| Crate | Responsabilidade |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modelos de domínio, configurações (backup/exportação/importação `.toml`), temas, Fluent i18n, bundles |
| [`altair-catalog`](crates/altair-catalog) | Banco SQLite + FTS5, parser `source2.msix`, sincronização SHA-256 do catálogo |
| [`altair-pm`](crates/altair-pm) | Provedores, inventário do registro, helper de elevação, limpeza, proteções, backups |
| [`altair-app`](crates/altair-app) | Interface desktop GPUI, estado, CLI (`altair.com`), bandeja, `altair-elevator.exe` |

## Contribuição, segurança e licença

- Leia [CONTRIBUTING.md](CONTRIBUTING.md) para diretrizes de setup/PR e [SECURITY.md](SECURITY.md) para arquitetura e relato privado de vulnerabilidades.
- Envie apps selecionados em [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), ou contribua com traduções em [`assets/locales/`](assets/locales/) e temas em [`assets/themes/`](assets/themes/).
- Apoie o Altair: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Licença dupla sob [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Histórico de estrelas do Altair App Store no GitHub" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>
