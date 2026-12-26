# Altair App Store — Tradução Português do Brasil (pt-BR)

## Navigation & Shell
nav-section-store = Loja
nav-section-manage = Gerenciar
nav-section-system = Sistema
nav-section-app = Aplicativo
nav-discover = Descobrir
nav-browse = Explorar
nav-packs = Pacotes Iniciais
nav-library = Biblioteca
nav-updates = Atualizações
nav-queue = Fila de Atividades
nav-startup = Apps na Inicialização
nav-logs = Registros de Atividade
nav-settings = Configurações
nav-support = Suporte
nav-about = Sobre

## TitleBar & Common Actions
tb-search-placeholder = Buscar apps, ferramentas ou IDs WinGet...
tb-commands = Comandos ({ $shortcut })
tb-sponsor = Apoiar
tb-star-github = Favoritar no GitHub
tb-whats-new = Novidades
tb-check-updates = Buscar atualizações
action-get = Baixar
action-install = Instalar
action-update = Atualizar
action-installed = Instalado
action-uninstall = Desinstalar
action-details = Detalhes
action-launch = Abrir
action-cancel = Cancelar
action-retry = Tentar novamente
action-retry-admin = Tentar como Admin
action-pin = Fixar
action-unpin = Desafixar
action-ignore = Ignorar
action-unignore = Parar de ignorar
action-refresh = Atualizar
action-save = Salvar
action-clear = Limpar
action-select-all = Selecionar tudo
action-select-visible = Selecionar visíveis
action-install-selected = Instalar selecionados ({ $count })
action-update-selected = Atualizar selecionados ({ $count })
action-ignore-selected = Ignorar selecionados ({ $count })
action-add-to-pack = Salvar no pacote

## Discover & Browse
discover-stats = { $curated } apps selecionados • { $installed } instalados neste PC
discover-updates-pill = { $count } atualização(ões) pronta(s)
browse-title-all = Todos os aplicativos
browse-summary = { $matched } apps encontrados ({ $curated } selecionados • { $total } indexados)
browse-rescan = Reanalisar
browse-sync-index = Sincronizar WinGet

## Updates
updates-all-up-to-date = Todos os seus apps estão atualizados
updates-available-heading = { $count } atualização(ões) disponível(is)
updates-subtitle = Respeita versões fixadas, pacotes ignorados, versões puladas e apps que se atualizam sozinhos.
updates-check-now = Verificar agora
updates-checking = Verificando...
updates-update-all = Atualizar tudo ({ $count })

## Settings
settings-title = Configurações
settings-subtitle = Ajuste aparência, regras de atualização, padrões de instalação, idioma e atalhos.
settings-tab-general = Geral & Bandeja
settings-tab-appearance = Aparência
settings-tab-updates = Atualizações & Proteções
settings-tab-packages = Pacotes & Hooks
settings-tab-logs = Registros & Fila
settings-tab-backup = Backup
settings-tab-ignore = Lista de Ignorados
settings-tab-shortcuts = Atalhos
settings-language-section = Idioma & Localização
settings-language-label = Idioma de exibição
settings-language-auto = Automático do sistema ({ $resolved })
settings-language-hint = Usa traduções Fluent (.ftl) com inglês como reserva automática. Coloque arquivos .ftl próprios em %LocalAppData% para testar na hora.
settings-language-open-folder = Abrir pasta de idiomas
settings-language-reload = Recarregar traduções


## Biblioteca
library-title = Apps Instalados
library-summary = { $shown } exibidos ({ $total } detectados no Windows)
library-rescan = Atualizar Inventário
library-rescanning = Atualizando...
library-export-bundle = Exportar Pacote
library-show-all = Mostrar Todos ({ $count })
library-collapse = Recolher para 150
library-cleanup-title = Limpeza Pós-Desinstalação — { $count } pasta(s) restante(s) de { $app } ({ $mb } MB no total)

## Fila de Atividades
queue-title = Fila de Atividades e Logs
queue-subtitle = Operações em tempo real, terminal fixo embaixo e limpeza automática da fila.
queue-empty = A fila está vazia. Instale ou atualize qualquer app para acompanhar o progresso e o terminal aqui.
queue-clear-completed = Limpar Concluídos
queue-copy-diag = Copiar Diagnóstico
queue-terminal-title = TERMINAL EM TEMPO REAL

## Inicialização
startup-title = Apps na Inicialização do Windows
startup-rescan = Reanalisar Inicialização

## Registros de Auditoria
logs-title = Registros de Atividade e Histórico
logs-export = Exportar Log
logs-clear = Limpar Histórico
logs-empty = Nenhum evento de atividade corresponde ao filtro escolhido.

## Pacotes, Suporte e Novidades
packs-title = Pacotes Iniciais e Coleções Próprias
packs-subtitle = Monte seus próprios pacotes de apps, salve arquivos .toml ou importe e instale tudo com um clique.
support-title = Ajuda, Bugs e Sugestões
support-subtitle = Encontrou um erro ou tem uma ideia para o Altair? Abra um chamado no GitHub — lemos todos os relatos.
changelog-title = Atualização do Altair e Novidades

## Sobre
about-subtitle = Loja de aplicativos para Windows de código aberto feita em Rust puro com GPUI por
about-free-forever = Todos os recursos principais continuam gratuitos para sempre — sem assinaturas e zero telemetria.
about-tile-build = Compilação e ambiente
about-tile-license = Licença e privacidade
about-tile-catalog = Catálogo e segurança
about-tile-help = Ajuda e feedback
about-changelog-heading = Histórico de versões e novidades
about-libs-heading = Bibliotecas e SDKs de terceiros
about-libs-subtitle = Crates Rust de código aberto, APIs nativas do Windows e ferramentas que alimentam o Altair App Store.
about-expand = Mostrar
about-collapse = Recolher

## Configurações completas
settings-stored-at = Salvo em { $path }
settings-stored-portable = Salvo em { $path } (Modo Portátil)
settings-profile-debug = Perfil: Debug isolado
settings-profile-release = Perfil: Release
settings-help-translate = Ajudar a traduzir
settings-startup-section = Inicialização, bandeja e notificações
settings-autostart = Iniciar o Altair automaticamente ao entrar no Windows
settings-startup-mode = Modo de inicialização
settings-start-window = Abrir janela ao iniciar
settings-start-tray = Iniciar minimizado na bandeja
settings-close-tray = Minimizar para a bandeja do sistema ao fechar a janela
settings-tray-dots = Mostrar pontos de status no ícone da bandeja
settings-enable-desktop-notifications = Ativar notificações na área de trabalho
settings-enable-inapp-notifications = Ativar notificações no app
settings-toast-placement = Posição das notificações
settings-toast-duration = Duração do aviso
settings-banner-timer = Tempo do banner superior
settings-manual-only = Somente manual
settings-startup-registered = Inicialização no Windows: Ativa
settings-startup-not-registered = Inicialização no Windows: Não registrada
settings-priv-admin = Privilégios: Administrador (UIPI ativo)
settings-priv-user = Privilégios: Usuário padrão
settings-relaunch-admin = Reiniciar como Admin
settings-test-notification = Testar notificação
settings-hide-tray = Ocultar na bandeja
settings-quit-altair = Sair do Altair
settings-storefront-section = Exibição do catálogo e loja
settings-show-installed-discover = Mostrar apps já instalados em Descobrir
settings-show-installed-browse = Mostrar apps já instalados em Explorar
settings-skip-self-updaters = Ignorar apps com atualização própria (Discord, VS Code, Chrome)
settings-check-edge-updates = Verificar atualizações do Microsoft Edge via WinGet (não recomendado no Edge nativo)
settings-appearance-section = Aparência, cores e animações
settings-themes-label = Temas integrados e .toml personalizados
settings-import-theme = Importar tema .toml
settings-backdrop-label = Fundo da janela
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Acrílico
settings-backdrop-solid = Sólido
settings-density-label = Densidade dos cartões
settings-density-compact = Compacto
settings-density-comfortable = Confortável
settings-density-spacious = Espaçoso
settings-search-width-label = Barra de busca
settings-font-scale-label = Escala da fonte
settings-accent-label = Cor de destaque
settings-accent-default = Padrão do tema
settings-accent-apply = Aplicar Hex
settings-reduced-motion = Movimento reduzido (desativar transições)
settings-os-motion = Respeitar as configurações de animação do Windows
settings-sync-win-accent = Sincronizar cor de destaque com o Windows
settings-fetch-icons = Baixar e guardar ícones reais automaticamente
settings-fetch-shots = Baixar capturas automaticamente ao abrir Detalhes
settings-updates-section = Atualizações automáticas, agenda e proteções
settings-auto-update-detect = Atualizar apps automaticamente assim que novas versões forem detectadas
settings-update-policy-label = Política de atualização
settings-policy-manual = Somente manual
settings-policy-notify = Avisar quando houver
settings-policy-silent = Automática silenciosa
settings-check-schedule-label = Frequência
settings-bg-scheduler = Ativar verificações em segundo plano pelo Agendador de Tarefas do Windows
settings-self-update-label = Auto-atualização do Altair
settings-btn-check-altair = Verificar atualização do Altair
settings-guard-gaming = Pausar atualizações durante jogos ou tela cheia
settings-guard-metered = Pausar em redes Wi-Fi ou móveis limitadas
settings-guard-battery = Pausar na economia de bateria (<30%)
settings-guard-quiet = Horário silencioso ({ $start }–{ $end })
settings-quiet-window-label = Janela silenciosa
settings-auto-elevate = Elevar pacotes que exigem Admin em um único aviso UAC
settings-recheck-now = Verificar agora
settings-ignored-section = Atualizações ignoradas e versões puladas
settings-providers-deps-section = Provedores, Fontes e Dependências do Sistema
settings-providers-deps-subtitle = Ative fontes de pacotes, acompanhe a saúde ao vivo, abra pastas de ferramentas e gerencie WinGet, PowerShell, Scoop, Chocolatey e Git.
settings-btn-rescan-inventory = Atualizar inventário
settings-btn-repair-winget = Reparar WinGet
settings-btn-repairing = Reparando...
settings-btn-sync-pins = Sincronizar pins WinGet
settings-btn-syncing = Sincronizando...
settings-btn-check-deps = Checar dependências
settings-btn-checking = Checando...
settings-source-github = GitHub Releases diretas (Notas de versão e software livre)
settings-install-defaults-section = Padrões de instalação e armazenamento
settings-network-catalog-section = Rede e fontes do catálogo
settings-hooks-workbench-section = Hooks do PowerShell e execução
settings-scope-label = Escopo padrão
settings-scope-user = Usuário (sem UAC quando possível)
settings-scope-machine = Máquina (Todos os usuários)
settings-arch-label = Arquitetura
settings-arch-auto = Auto
settings-prefer-scoop = Preferir portátil (Scoop) quando disponível
settings-no-desktop-lnk = Não adicionar atalhos na Área de Trabalho após instalar
settings-no-startmenu-lnk = Não adicionar atalhos no Menu Iniciar após instalar
settings-interactive-installs = Executar instaladores em modo interativo por padrão
settings-skip-hash = Pular verificação SHA-256 para pacotes diretos ou personalizados
settings-clean-uninstall = Buscar sobras de pastas após desinstalar um aplicativo
settings-parallel-queue-label = Fila paralela
settings-btn-clear-cache = Limpar cache
settings-cache-limit-label = Limite do cache
settings-proxy-label = URL de proxy HTTP
settings-btn-apply-proxy = Aplicar proxy
settings-catalog-url-label = URL do catálogo
settings-btn-check-catalog = Checar atualização do catálogo
settings-prefer-pwsh7 = Preferir PowerShell 7 (pwsh.exe) em tarefas elevadas e hooks
settings-auto-sync-catalog = Sincronizar catálogo remoto (altair-catalog) ao iniciar
settings-enable-hooks = Ativar hooks PowerShell pré e pós-instalação
settings-btn-save-hooks = Salvar hooks
settings-queue-section = Terminal da fila e limpeza automática
settings-always-show-terminal = Sempre mostrar a saída do terminal na Fila de Atividades
settings-queue-autoremove-desc = Remove tarefas antigas já concluídas da fila após o intervalo definido, preservando os registros de atividade.
settings-auto-remove-label = Remover após
settings-removal-scope-label = O que remover
settings-btn-clear-queue-now = Limpar concluídas agora
settings-audit-section = Registros Persistentes de Atividade
settings-audit-summary = Armazenando { $count } evento(s) em { $path } (alterações, instalações, atualizações, remoções e erros).
settings-btn-open-logs-page = Abrir Registros de Atividade
settings-btn-export-audit = Exportar atividade
settings-btn-clear-audit = Limpar histórico de atividade
settings-shortcuts-section = Atalhos de teclado
settings-shortcuts-hint = Clique em 'Rebind' e pressione uma combinação (ex: Ctrl+B). Nativos: Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L alternam telas, Esc volta, F5 atualiza.
settings-shortcut-sidebar = Mostrar / ocultar barra lateral
settings-shortcut-refresh = Atualizar inventário e checar versões
settings-shortcut-palette = Abrir paleta de comandos
settings-shortcut-search = Focar barra de pesquisa
settings-btn-reset-shortcuts = Restaurar atalhos padrão
settings-cli-section = Guia de CLI e automação
settings-btn-add-path = Adicionar ao PATH do Windows
settings-btn-remove-path = Remover do PATH
settings-btn-copy = Copiar

logs-subtitle = { $count } evento(s) registrado(s) — histórico de instalações, atualizações e ajustes (separado do terminal da Fila e logs de diagnóstico).
support-activity-logs-title = Registros de Atividade
support-activity-logs-desc = Histórico persistente de instalações, atualizações, desinstalações, ajustes e erros (armazenado à parte da saída do terminal da Fila e diagnósticos de falha).
support-activity-logs-open = Abrir Registros de Atividade
about-tile-help-sub = Suporte, Atividade e Diagnósticos
settings-btn-open-folder = Abrir pasta
settings-audit-retention-label = Limpar registros após
support-faq-title = Perguntas Frequentes (FAQ)
support-faq-subtitle = Respostas rápidas sobre SmartScreen, elevação UAC, rastreamento via GitHub Releases, apps não gerenciados e desinstalação limpa.
about-repos-heading = Repositórios Relacionados
about-repos-subtitle = Site oficial e repositório de catálogo comunitário que integram a Altair App Store.
about-repo-website-title = Site da Altair
about-repo-website-desc = Portal oficial em Astro com downloads, guia de CLI e histórico de versões (altair.gerstudio.com).
about-repo-catalog-title = Catálogo Comunitário
about-repo-catalog-desc = Manifestos curados para Windows, Pacotes Iniciais e feeds SQLite verificados via SHA-256.
about-repo-open-btn = Abrir Repositório

browse-sort-popular = Ordem: Populares
browse-sort-az = Ordem: A–Z
browse-sort-updated = Ordem: Recentes
browse-cat-all = Todas
browse-flt-foss = Código Aberto
browse-flt-portable = Portátil
browse-flt-noadmin = Sem Admin
browse-flt-verified = Verificado
browse-flt-notelemetry = Sem Telemetria
browse-flt-selfupdate = Autoatualização
browse-flt-raw = Todas as fontes (WinGet)
browse-status-default = Status: Padrão
browse-status-not-installed = Status: Não instalados
browse-status-installed = Status: Instalados
browse-src-curated = Fonte: Melhor opção
browse-src-all = Fonte: Todas
browse-reset-filters = Limpar filtros
browse-select-visible = Selecionar visíveis

## Fontes de pacotes, Ferramentas Dev e GitHub PAT
settings-sources-section = Fontes de pacotes ativas e autenticação GitHub
settings-sources-subtitle = Ative ou desative fontes de desktop e ferramentas globais, e acompanhe a saúde das varreduras.
settings-dev-tools-heading = Provedores globais de ferramentas de dev
settings-dev-tools-scope-note = Apenas escopo global — o Altair nunca lê nem altera virtualenvs locais, node_modules ou .config/dotnet-tools.json. Sem UAC de administrador por padrão.
settings-github-pat-heading = Autenticação na API do GitHub (Opcional, recomendado)
settings-github-pat-info = Verificações sem token compartilham 60 requisições/h por IP. Adicionar um PAT somente leitura para repositórios públicos (opcional e altamente recomendado — criptografado no Gerenciador de Credenciais do Windows) amplia para 5.000/h.


## Empty States & Contextual Feedback
empty-filtered-title = Nada corresponde a estes filtros.
empty-clear-filters-cta = Limpar filtros
empty-clear-search-cta = Limpar busca
empty-provider-unavailable-title = Esta fonte está indisponível no momento.
empty-offline-title = Você está offline.
empty-offline-desc = Você está offline. Reconectaremos quando a rede voltar.
empty-scan-failed-title = Não foi possível concluir esta verificação.
empty-scan-failed-desc = Uma ou mais fontes habilitadas falharam. Expanda Saúde das fontes acima ou tente verificar novamente.
empty-scan-failed-cta = Tentar novamente

loading-initial-title = Preparando tudo...
loading-initial-desc = Carregando seus aplicativos e informações de pacotes.
loading-sources-title = Verificando suas fontes de software
loading-sources-desc = Procurando atualizações disponíveis nos provedores habilitados.
loading-catalog-title = Atualizando o catálogo
loading-catalog-desc = Atualizando informações dos aplicativos e índices de pesquisa.
loading-startup-desc = Verificando Registro do Windows, pastas de Inicialização, Tarefas Agendadas e apps empacotados.

empty-queue-status = FILA OCIOSA
empty-queue-idle-title = Tudo tranquilo na fila de instalação.
empty-queue-idle-desc = Nenhuma tarefa ativa no momento. Quando você instalar ou atualizar um app, verá o progresso e a saída de comandos aqui.
empty-queue-idle-cta = Explorar aplicativos
empty-queue-filtered-title = Nenhuma tarefa corresponde a esta visualização.
empty-queue-filtered-desc = Nenhuma tarefa corresponde ao filtro de status ativo.
empty-queue-filtered-cta = Mostrar todas as tarefas

empty-updates-clean-title = Tudo atualizado por aqui.
empty-updates-clean-desc = Seus aplicativos instalados estão em dia. Avisaremos quando houver atualizações disponíveis.
empty-updates-clean-cta = Verificar atualizações
empty-updates-filtered-desc = Limpe o filtro de provedor ou ecossistema para ver todas as atualizações disponíveis.
empty-updates-filtered-cta = Mostrar todos os provedores
empty-updates-queued-title = Todas as atualizações pendentes estão na Fila de Atividade
empty-updates-queued-desc = O progresso de downloads e instalações ativos é exibido na Fila de Atividade.
empty-updates-queued-cta = Abrir Fila de Atividade
empty-updates-suppressed-title = Nenhuma atualização ativa no momento
empty-updates-suppressed-desc = { $count } aplicativo(s) ignorado(s) ou versão(ões) pulada(s) estão ocultos nesta lista.
empty-updates-suppressed-cta = Gerenciar exclusões ({ $count })

empty-library-title = Sua coleção começa aqui.
empty-library-desc = Os aplicativos instalados aparecerão aqui assim que o Altair verificar seu sistema.
empty-library-cta = Verificar apps instalados
empty-library-filtered-desc = Tente limpar os filtros da Biblioteca ou ajustar sua pesquisa.
empty-duplicates-title = Nenhuma instalação duplicada encontrada.
empty-duplicates-filtered-desc = Nenhum grupo de duplicados corresponde ao filtro atual.
empty-duplicates-desc = Runtimes lado a lado (VC++ Redistributable, .NET SDKs, Python) e canais Insiders/Canary são excluídos automaticamente.

empty-discover-title = Ótimos aplicativos estão esperando por você.
empty-discover-desc = Explore ferramentas úteis, descubra novidades e monte sua configuração ideal.
empty-discover-cta = Navegar pelos apps

empty-browse-title = Sem resultados para essa busca.
empty-browse-desc = Tente outro nome, ID de pacote ou termo de pesquisa. Você também pode limpar alguns filtros.
empty-browse-filtered-desc = Nenhum aplicativo corresponde aos filtros de categoria ou atributos ativos.

empty-startup-title = Uma inicialização tranquila do Windows.
empty-startup-desc = Nenhuma entrada de inicialização foi detectada neste sistema.
empty-startup-filtered-desc = Nenhuma entrada de inicialização encontrada para esta visualização.
empty-startup-cta = Verificar inicialização novamente

empty-ignore-overview-title = Nenhum app deixado para trás.
empty-ignore-overview-desc = Aplicativos e versões ignoradas que você excluir das atualizações aparecerão aqui.
empty-ignore-apps-title = Nenhum aplicativo ignorado no momento.
empty-ignore-apps-filtered-title = Nenhum app ignorado corresponde à sua pesquisa.
empty-ignore-apps-desc = Abra o menu (…) em qualquer item de Biblioteca ou Atualizações e escolha "Ignorar atualizações".
empty-ignore-skipped-title = Nenhuma versão pulada.
empty-ignore-skipped-filtered-title = Nenhuma versão pulada corresponde à sua pesquisa.
empty-ignore-skipped-desc = Em Atualizações, abra o menu (…) de uma atualização pendente e escolha "Pular esta versão".
empty-ignore-search-desc = Limpe ou ajuste o campo de busca acima para visualizar todas as exclusões.

empty-logs-title = Nada para relatar ainda.
empty-logs-desc = Instalações, atualizações, desinstalações e alterações de configurações serão registradas aqui.
empty-logs-filtered-desc = Nenhum evento do histórico corresponde aos filtros ativos.

empty-backup-title = Seu primeiro backup está pronto para ser criado.
empty-backup-desc = Salve a qualquer momento uma cópia local .toml ou .ubundle dos seus apps e preferências.
empty-backup-cta = Fazer backup agora
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Cancelar
uninst-confirm-start = Iniciar desinstalação
uninst-confirm-dry-run = Executar simulação
uninst-confirm-force = Verificar e forçar remoção
uninst-opt-restore-point = Criar ponto de restauração do Windows
uninst-opt-silent-fallback = Desinstalar silenciosamente (modo interativo se falhar)
uninst-opt-close-running = Fechar processos em execução automaticamente
uninst-opt-scan-leftovers = Verificar sobras após a desinstalação
uninst-opt-dry-run = Apenas simular (nenhum arquivo será excluído)
uninst-quarantine-title = Backups de segurança e quarentena de desinstalação
uninst-quarantine-restore = Restaurar
uninst-quarantine-purge = Limpar expiradas
uninst-audit-program-files = Auditar Arquivos de Programas
nav-recovery = Pontos de Restauração
recovery-title = Pontos de Restauração e Recuperação
recovery-subtitle = Crie, visualize e gerencie Pontos de Restauração do Windows junto com os backups em quarentena do Altair.
recovery-open-rstrui = Abrir Restauração do Sistema
recovery-create-title = Criar ponto de restauração manual
recovery-create-cta = Criar ponto

# Windows Debloater
nav-debloater = Debloater
debloat-title = Debloater e Privacidade do Windows
debloat-subtitle = Reduza telemetria, anúncios, recursos de IA e apps promocionais com prévia de diferenças e reversão instantânea.

# --- v0.7.0 Localization Expansion ---
common-cancel = Cancelar
common-clear = Limpar
common-details = Detalhes
common-installed = Instalado
common-not-installed = Não instalado
common-selected-count = { $count } selecionados
discover-browse-all = Explorar todos os apps
discover-explore-pack = Explorar pacote
discover-favorites-title = Seus favoritos ({ $count })
discover-favorites-view-all = Ver todos em Explorar →
discover-featured-pack-badge = PACOTE INICIAL EM DESTAQUE
discover-featured-today-badge = Atualizado diariamente
discover-featured-today-subtitle = Quatro destaques curados renovados automaticamente todo dia
discover-featured-today-title = Destaques de hoje
discover-install-all = Instalar todos ({ $count })
discover-install-selected = Instalar selecionados ({ $count })
discover-save-as-pack = Salvar como pacote
discover-scanning-banner = Verificando apps Windows instalados e procurando atualizações...
donation-banner-dismiss = Fechar
donation-banner-donate = Doar
donation-banner-message = O Altair é feito por um desenvolvedor solo — grátis e sem anúncios. Se ele economiza seu tempo, uma pequena doação ajuda a mantê-lo!
donation-banner-never = Não lembrar novamente
palette-apps-header = APLICATIVOS (Curados + WinGet ao vivo)
palette-apps-searching = APLICATIVOS (Pesquisando no WinGet...)
palette-check-updates = Verificar / Executar atualizações
palette-density-comfortable = Densidade: Confortável
palette-density-compact = Densidade: Compacta
palette-density-spacious = Densidade: Espaçosa
palette-favorites = ★ Favoritos ({ $count })
palette-footer-hint = Enter: abrir topo • Alt+Esq: voltar • Esc: fechar
palette-go-library = Ir para Biblioteca
palette-ignore-list = Lista de ignorados
palette-open-settings = Abrir Configurações
palette-quick-actions = AÇÕES RÁPIDAS
sc-hud-back = Voltar / Fechar
sc-hud-close = Fechar / Voltar
sc-hud-hold-hint = Segure { $key } para exibir • Esc para ocultar
sc-hud-logs = Logs de atividade
sc-hud-palette = Paleta de comandos
sc-hud-refresh = Atualizar
sc-hud-screens = Trocar telas
sc-hud-search = Focar busca
sc-hud-sidebar = Alternar barra lateral
sc-hud-title = ATALHOS DE TECLADO
settings-btn-copy-diag = Copiar diagnóstico
settings-btn-open-logs-folder = Abrir pasta de logs
settings-donation-disable-hint = Desativado por padrão para exibir um lembrete educado a cada 15 dias. Ative para ocultar permanentemente.
settings-donation-disable-label = Não me lembrar de doar novamente
settings-logs-privacy-badge = Somente local
settings-logs-privacy-desc = Todos os logs de atividade, saída da fila e diagnósticos permanecem apenas no seu PC e nunca são enviados automaticamente. A limpeza automática (15 dias / 14 dias) mantém o uso de disco baixo.
settings-logs-privacy-title = Privacidade 100% local e relato de problemas
settings-nav-shortcuts-desc = Os atalhos de tela seguem a ordem da barra lateral. Segure a tecla de dicas para exibir os atalhos diretamente na interface:
settings-nav-shortcuts-section = Atalhos de navegação
settings-shortcut-back = Voltar
settings-shortcut-overlay-custom = Tecla personalizada
settings-shortcut-overlay-desc = Segure esta tecla (padrão: Ctrl) para exibir os atalhos na barra lateral, barra de título e guia rápida.
settings-shortcut-overlay-key = Tecla:
settings-shortcut-overlay-press = Pressione uma tecla... (Esc cancelar)
settings-shortcut-overlay-section = Dicas de atalhos na tela
settings-support-section = Apoio e lembretes
support-card-all-cta = Ver todas as issues no GitHub
support-card-all-desc = Confira discussões existentes, problemas conhecidos e correções planejadas antes de publicar.
support-card-all-title = Explorar issues abertas
support-card-app-cta = Enviar sugestão de app
support-card-app-desc = Recomende um ótimo app Windows gratuito ou de código aberto para o catálogo curado do Altair.
support-card-app-title = Sugerir um app curado
support-card-bug-cta = Abrir formulário de bug
support-card-bug-desc = Relate travamentos, erros de WinGet/Scoop, falhas visuais ou de inicialização usando o modelo.
support-card-bug-title = Relatar um bug / problema
support-card-feat-cta = Abrir pedido de recurso
support-card-feat-desc = Proponha novos recursos, atalhos de teclado, opções de gerenciadores ou melhorias de pacotes.
support-card-feat-title = Solicitar um recurso
support-header-badge = GITHUB ISSUES • SUPORTE DA COMUNIDADE
about-contributors-heading = Colaboradores da comunidade
about-contributors-subtitle = Obrigado a todos que ajudam a melhorar a Altair App Store com código, traduções e curadoria.
about-contributors-empty = Seja o primeiro a aparecer aqui! Abra um PR de correção, curadoria de apps ou tradução no GitHub.
about-contributors-cta = Contribuir
