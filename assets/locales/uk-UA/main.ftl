# Altair App Store — Українська локалізація
#
# Перекладачі:
# 1. Скопіюйте цей каталог (`assets/locales/en-US/main.ftl`) у `assets/locales/<bcp47>/main.ftl` (наприклад, `de-DE`, `es-ES`, `fr-FR`, `ja-JP`, `pt-BR`).
# 2. Залиште ключі повідомлень зліва від `=` та заповнювачі, такі як `{ $count }`, без змін.
# 3. Для відсутніх ключів автоматично використовується англійська (en-US).

## Навігація та оболонка
nav-section-store = Магазин
nav-section-manage = Керування
nav-section-system = Система
nav-section-app = Додаток
nav-discover = Огляд
nav-browse = Каталог
nav-packs = Стартові пакети
nav-library = Бібліотека
nav-updates = Оновлення
nav-queue = Черга активності
nav-startup = Додатки автозапуску
nav-logs = Журнали активності
nav-settings = Налаштування
nav-support = Підтримка
nav-about = Про програму

## Заголовна панель та загальні дії
tb-search-placeholder = Пошук додатків, інструментів або ідентифікаторів winget...
tb-commands = Команди ({ $shortcut })
tb-sponsor = Спонсор
tb-star-github = Додати до обраного на GitHub
tb-whats-new = Що нового
tb-check-updates = Перевірити оновлення
action-get = Завантажити
action-install = Встановити
action-update = Оновити
action-installed = Встановлено
action-uninstall = Видалити
action-details = Деталі
action-launch = Запустити
action-cancel = Скасувати
action-retry = Спробувати ще раз
action-retry-admin = Спробувати ще раз як адміністратор
action-pin = Закріпити
action-unpin = Зняти з закріплення
action-ignore = Ігнорувати
action-unignore = Припинити ігнорувати
action-refresh = Оновити
action-save = Зберегти
action-clear = Очистити
action-select-all = Вибрати все
action-select-visible = Вибрати видимі
action-install-selected = Встановити вибране ({ $count })
action-update-selected = Оновити вибране ({ $count })
action-ignore-selected = Ігнорувати вибране ({ $count })
action-add-to-pack = Додати до набору

## Відкрити та переглянути
discover-stats = { $curated } відібраних програм • { $installed } встановлених на ПК
discover-updates-pill = Готово оновлень: { $count }
browse-title-all = Усі програми
browse-summary = { $matched } програм, що відповідають критеріям ({ $curated } відібраних • { $total } загалом проіндексовано)
browse-rescan = Пересканувати
browse-sync-index = Синхронізувати індекс WinGet

## Оновлення
updates-all-up-to-date = Усі програми оновлені
updates-available-heading = { $count } оновлення доступні
updates-subtitle = Враховує закріплені версії, проігноровані пакети, пропущені версії та програми з автоматичним оновленням.
updates-check-now = Перевірити зараз
updates-checking = Перевіряється...
updates-update-all = Оновити все ({ $count })

## Налаштування
settings-title = Налаштування
settings-subtitle = Налаштуйте зовнішній вигляд, політику оновлень, параметри встановлення за замовчуванням, локалізацію та ярлики.
settings-tab-general = Загальні та системний трей
settings-tab-appearance = Зовнішній вигляд
settings-tab-updates = Оновлення та захист
settings-tab-packages = Пакети та хуки
settings-tab-logs = Журнали та черга
settings-tab-backup = Резервне копіювання
settings-tab-ignore = Список ігнорування
settings-tab-shortcuts = Ярлики
settings-language-section = Мова та локалізація
settings-language-label = Мова відображення
settings-language-auto = Автоматично за системою ({ $resolved })
settings-language-hint = Використовує переклади у форматі Fluent (.ftl) з автоматичним переходом на англійську мову. Перемістіть власні файли .ftl у папку %LocalAppData%, щоб переглянути їх без перекомпіляції.
settings-language-open-folder = Відкрити папку локалей
settings-language-reload = Перезавантажити переклади


## Бібліотека
library-title = Встановлена бібліотека
library-summary = { $shown } відображено ({ $total } загалом виявлено у Windows)
library-rescan = Оновити перелік
library-rescanning = Оновлення...
library-export-bundle = Експортувати пакет
library-show-all = Показати все ({ $count })
library-collapse = Сховати, залишивши лише 150 найкращих
library-cleanup-title = Помічник повного видалення — { $count } залишкових папок для { $app } (загалом { $mb } МБ)

## Черга дій
queue-title = Черга дій та журнали
queue-subtitle = Операції з пакетами в режимі реального часу, постійний потік терміналу та автоматичне очищення елементів черги.
queue-empty = Черга неактивна. Встановіть або оновлюйте будь-яку програму, щоб спостерігати тут за ходом виконання та виведенням команд у реальному часі.
queue-clear-completed = Очистити завершені
queue-copy-diag = Копіювати діагностику
queue-terminal-title = ПОТОК ТЕРМІНАЛА ДЛЯ ДОСВІДЧЕНИХ КОРИСТУВАЧІВ

## Програми автозапуску
startup-title = Програми автозапуску Windows
startup-rescan = Повторно просканувати автозапуск

## Журнали аудиту
logs-title = Журнали активності та історія
logs-export = Експортувати журнал
logs-clear = Очистити історію
logs-empty = Жодні події журналу активності не відповідають вибраному фільтру.

## Стартові пакети, підтримка та журнал змін
packs-title = Стартові пакети та власні набори
packs-subtitle = Створюйте власні пакети додатків, зберігайте/діліться файлами .toml або імпортуйте та встановлюйте всі додатки одним кліком.
support-title = Допомога, проблеми та запити на нові функції
support-subtitle = Виявили помилку, проблему з інсталятором або маєте ідею, як покращити Altair? Створіть структурований квиток безпосередньо на GitHub — кожне повідомлення читається та відстежується.
changelog-title = Автоматичне оновлення Altair та журнал змін

## Екран «Про програму»
about-subtitle = Магазин програм для Windows з відкритим кодом, створений на чистій мові Rust із використанням GPUI від
about-free-forever = Усі основні функції залишаються безкоштовними назавжди — без платних обмежень та телеметрії.
about-tile-build = Складання та середовище виконання
about-tile-license = Ліцензія та конфіденційність
about-tile-catalog = Каталог та безпека
about-tile-help = Довідка та відгуки
about-changelog-heading = Історія випусків та що нового
about-libs-heading = Сторонні бібліотеки та SDK
about-libs-subtitle = Відкриті Rust-крати, нативні API Windows та інструменти для роботи з пакетами, на яких базується Altair App Store.
about-expand = Розгорнути
about-collapse = Згорнути

## Розгорнуті налаштування та параметри
settings-stored-at = Збережено в { $path }
settings-stored-portable = Збережено в { $path } (Портативний режим)
settings-profile-debug = Профіль: Ізольований режим налагодження
settings-profile-release = Профіль: Реліз
settings-help-translate = Допомога з перекладом
settings-startup-section = Запуск, системний лоток та сповіщення
settings-autostart = Автозапуск Altair під час входу в Windows
settings-startup-mode = Режим запуску
settings-start-window = Запускати у вікні
settings-start-tray = Запускати з мінімізацією у системний лоток
settings-close-tray = Мінімізувати у системний лоток під час закриття вікна
settings-tray-dots = Показувати крапки індикатора стану на піктограмі у системному лотку
settings-enable-desktop-notifications = Увімкнути сповіщення на робочому столі
settings-enable-inapp-notifications = Увімкнути сповіщення в додатках
settings-toast-placement = Розташування спливаючих повідомлень
settings-toast-duration = Тривалість спливаючих повідомлень
settings-banner-timer = Таймер верхнього банера
settings-manual-only = Тільки вручну
settings-startup-registered = Запуск Windows: Зареєстровано
settings-startup-not-registered = Запуск Windows: Не зареєстровано
settings-priv-admin = Привілеї: Адміністратор (UIPI активний)
settings-priv-user = Привілеї: Стандартний користувач
settings-relaunch-admin = Перезапустити як адміністратор
settings-test-notification = Тестове сповіщення
settings-hide-tray = Сховати в системний трей
settings-quit-altair = Вийти з Altair
settings-storefront-section = Відображення каталогу та вітрини
settings-show-installed-discover = Показати встановлені програми в Discover
settings-show-installed-browse = Показати встановлені програми в «Огляд»
settings-skip-self-updaters = Пропускати програми з автоматичним оновленням під час перевірки оновлень та автоматичних оновлень (Discord, VS Code, Chrome)
settings-check-edge-updates = Перевіряти оновлення Microsoft Edge через WinGet (не рекомендується для вбудованого Edge)
settings-appearance-section = Зовнішній вигляд, кольори та анімація
settings-themes-label = Вбудовані та власні теми у форматі .toml
settings-import-theme = Імпортувати тему у форматі .toml
settings-backdrop-label = Фон вікна
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Акрил
settings-backdrop-solid = Однотонний
settings-density-label = Щільність карток
settings-density-compact = Компактна
settings-density-comfortable = Зручна
settings-density-spacious = Простора
settings-search-width-label = Верхня панель пошуку
settings-font-scale-label = Масштаб шрифту інтерфейсу
settings-accent-label = Індивідуальний акцент
settings-accent-default = За замовчуванням теми
settings-accent-apply = Застосувати шістнадцятковий код
settings-reduced-motion = Зменшена анімація (вимкнути ефекти переходу)
settings-os-motion = Дотримуватися налаштувань «Ефекти анімації» у розділі «Візуальні ефекти» Windows
settings-sync-win-accent = Синхронізувати основний акцент із персоналізацією Windows
settings-fetch-icons = Автоматично завантажувати та зберігати в кеші справжні іконки додатків
settings-fetch-shots = Автоматично завантажувати та зберігати в кеші знімки екрана додатків у вікні детальної інформації
settings-updates-section = Автоматичні оновлення, планувальник та Smart Guards
settings-auto-update-detect = Автоматично оновлювати додатки, щойно будуть виявлені оновлення
settings-update-policy-label = Політика оновлення
settings-policy-manual = Тільки вручну
settings-policy-notify = Повідомляти мене
settings-policy-silent = Автоматичне оновлення у фоновому режимі
settings-check-schedule-label = Розклад перевірок
settings-bg-scheduler = Увімкнути фонові перевірки оновлень за допомогою Планувальника завдань Windows (працює у фоновому режимі, навіть коли Altair закрито)
settings-self-update-label = Автоматичне оновлення Altair
settings-btn-check-altair = Перевірити наявність оновлень Altair
settings-guard-gaming = Призупинити оновлення під час гри або роботи програми у повноекранному режимі
settings-guard-metered = Призупинити оновлення при підключенні до Wi-Fi з обмеженим трафіком або через точку доступу
settings-guard-battery = Призупинити оновлення у режимі економії заряду акумулятора (<30%)
settings-guard-quiet = Тихі години ({ $start }–{ $end })
settings-quiet-window-label = Вікно «Тихі години»
settings-auto-elevate = Автоматичне підвищення привілеїв для пакетів, що вимагають прав адміністратора (одноразове та пакетне UAC)
settings-recheck-now = Перевірити зараз
settings-ignored-section = Ігноровані оновлення та пропущені версії
settings-providers-deps-section = Постачальники, джерела та системні залежності
settings-providers-deps-subtitle = Увімкнути або вимкнути джерела, відстежувати стан сканування в режимі реального часу, відкривати папки інструментів, а також встановлювати чи оновлювати WinGet, PowerShell, Scoop, Chocolatey та Git.
settings-btn-rescan-inventory = Повторно просканувати інвентар
settings-btn-repair-winget = Відновити джерела WinGet
settings-btn-repairing = Відновлення...
settings-btn-sync-pins = Синхронізувати позначки WinGet
settings-btn-syncing = Синхронізація...
settings-btn-check-deps = Перевірити залежності
settings-btn-checking = Перевіряється...
settings-source-github = Прямі випуски GitHub (примітки до випуску та незалежне вільне програмне забезпечення)
settings-install-defaults-section = Встановлення за замовчуванням та сховище
settings-network-catalog-section = Мережеві джерела та каталоги
settings-hooks-workbench-section = Хуки PowerShell та виконання під час роботи
settings-scope-label = Область дії за замовчуванням
settings-scope-user = Користувач (Без UAC, якщо можливо)
settings-scope-machine = Комп’ютер (усі користувачі)
settings-arch-label = Архітектура
settings-arch-auto = Авто
settings-prefer-scoop = Надавати перевагу портативним версіям (Scoop), якщо вони доступні
settings-no-desktop-lnk = Не додавати ярлики на робочий стіл після встановлення
settings-no-startmenu-lnk = Не додавати ярлики в меню «Пуск» після встановлення
settings-interactive-installs = Запускати інсталятори в інтерактивному режимі за замовчуванням
settings-skip-hash = Пропустити перевірку хешу SHA-256 для користувацьких/прямих ресурсів
settings-clean-uninstall = Пропонувати сканування залишків після повного видалення
settings-parallel-queue-label = Паралельна черга
settings-btn-clear-cache = Очистити кеш
settings-cache-limit-label = Обмеження кешу
settings-proxy-label = URL-адреса HTTP-проксі
settings-btn-apply-proxy = Застосувати проксі
settings-catalog-url-label = URL-адреса каналу каталогу
settings-btn-check-catalog = Перевірити оновлення каталогу
settings-prefer-pwsh7 = Використовувати PowerShell 7 (pwsh.exe) для запусків із підвищеними правами та хуків
settings-auto-sync-catalog = Автоматична синхронізація зовнішнього віддаленого каталогу (altair-catalog) під час запуску
settings-enable-hooks = Увімкнути хуки PowerShell до та після інсталяції (виконуються під час інсталяції та оновлення)
settings-btn-save-hooks = Зберегти хуки інсталяції
settings-queue-section = Термінал черги активності та автоматичне видалення
settings-always-show-terminal = Завжди показувати панель виводу терміналу в черзі активності
settings-queue-autoremove-desc = Автоматично видаляє застарілі картки завдань та потік виводу терміналу з черги активності через обраний інтервал, зберігаючи журнали активності без змін.
settings-auto-remove-label = Автоматичне видалення через
settings-removal-scope-label = Область видалення
settings-btn-clear-queue-now = Очистити чергу завершених завдань зараз
settings-audit-section = Постійні журнали активності
settings-audit-summary = Наразі зберігається { $count } подія(подій) за адресою { $path } (відстежує зміни налаштувань, встановлення, оновлення, видалення, ігнорування, закріплення та помилки).
settings-btn-open-logs-page = Відкрити журнали активності
settings-btn-export-audit = Експортувати журнал активності
settings-btn-clear-audit = Очистити історію активності
settings-shortcuts-section = Клавіатурні скорочення
settings-shortcuts-hint = Натисніть «Перепризначити» і введіть будь-яку комбінацію клавіш (наприклад, Ctrl+B). Вбудовані: Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L — перемикання екранів, Esc — повернення назад, F5 — оновлення.
settings-shortcut-sidebar = Увімкнути/вимкнути бічну панель (згорнути / розгорнути)
settings-shortcut-refresh = Оновлення інвентарю та оновлень вручну
settings-shortcut-palette = Відкрити палітру команд
settings-shortcut-search = Перейти до глобальної панелі пошуку
settings-btn-reset-shortcuts = Скинути комбінації клавіш до значень за замовчуванням
settings-cli-section = Посібник з безграфічного інтерфейсу командного рядка та автоматизації
settings-btn-add-path = Додати до PATH Windows
settings-btn-remove-path = Видалити зі шляху PATH
settings-btn-copy = Копіювати

logs-subtitle = { $count } записаних подій активності — хронологія встановлень, оновлень та налаштувань (окремо від журналів черги, терміналу та збіїв).
support-activity-logs-title = Журнали активності
support-activity-logs-desc = Постійний журнал історій встановлення, оновлень, видалення, змін налаштувань, закріплень та помилок вашого додатка (зберігається на диску окремо від поточного виводу терміналу черги та діагностичних журналів збою).
support-activity-logs-open = Відкрити журнали активності
about-tile-help-sub = Проблеми, журнали активності та діагностика
settings-btn-open-folder = Відкрити папку
settings-audit-retention-label = Автоматичне видалення журналів
support-faq-title = Поширені запитання (FAQ)
support-faq-subtitle = Швидкі відповіді щодо SmartScreen, підвищення прав користувача (UAC), відстеження випусків на GitHub, некерованих додатків та повного видалення.
about-repos-heading = Пов’язані репозиторії
about-repos-subtitle = Офіційний веб-сайт та репозиторії каталогу спільноти, на яких базується Altair App Store.
about-repo-website-title = Веб-сайт Altair
about-repo-website-desc = Офіційний портал завантаження Astro, документація щодо командного рядка та журнал змін у версіях (altair.gerstudio.com).
about-repo-catalog-title = Каталог спільноти
about-repo-catalog-desc = Відібрані маніфести додатків для Windows, стартові пакети та щоденні оновлення каталогу SQLite, перевірені за SHA-256.
about-repo-open-btn = Відкрити репозиторій

browse-sort-popular = Сортувати: Популярні
browse-sort-az = Сортувати: A–Z
browse-sort-updated = Сортувати: Оновлені
browse-cat-all = Усі
browse-flt-foss = З відкритим кодом
browse-flt-portable = Портативні
browse-flt-noadmin = Не потребують прав адміністратора
browse-flt-verified = Перевірені
browse-flt-notelemetry = Без телеметрії
browse-flt-selfupdate = З автоматичним оновленням
browse-flt-raw = Усі джерела (WinGet)
browse-status-default = Стан: За замовчуванням
browse-status-not-installed = Стан: Не встановлено
browse-status-installed = Стан: Встановлено
browse-src-curated = Джерело: Найкращий збіг
browse-src-all = Джерело: Усі
browse-reset-filters = Скинути фільтри
browse-select-visible = Вибрати видимі

## Джерела пакетів, глобальні інструменти розробки та GitHub PAT
settings-sources-section = Увімкнені джерела пакетів та автентифікація GitHub
settings-sources-subtitle = Перемикайте активні постачальники робочого столу та глобальні набори інструментів розробки, а також переглядайте стан сканування в режимі реального часу.
settings-dev-tools-heading = Глобальні постачальники інструментів для розробників
settings-dev-tools-scope-note = Тільки глобальний рівень — Altair ніколи не зчитує та не змінює локальні для проєкту virtualenvs, node_modules або .config/dotnet-tools.json. За замовчуванням доступ обмежений.
settings-github-pat-heading = Аутентифікація через API GitHub (опціонально, рекомендується)
settings-github-pat-info = Перевірки релізів GitHub без аутентифікації мають ліміт 60 запитів на годину на IP-адресу. Додавання токена особистого доступу до публічних репозиторіїв лише для читання (опціонально, настійно рекомендується — не потрібні жодні права на запис, зберігається у зашифрованому вигляді в Менеджері облікових даних Windows) збільшує ваш ліміт до 5 000 запитів на годину.


## Порожні стани та контекстні повідомлення
empty-filtered-title = Ніщо не відповідає цим фільтрам.
empty-clear-filters-cta = Очистити фільтри
empty-clear-search-cta = Очистити пошук
empty-provider-unavailable-title = Це джерело наразі недоступне.
empty-offline-title = Ви перебуваєте в автономному режимі.
empty-offline-desc = Ви перебуваєте в автономному режимі. Ми відновимо з’єднання, коли мережа знову запрацює.
empty-scan-failed-title = Нам не вдалося завершити це сканування.
empty-scan-failed-desc = Не вдалося виконати сканування одного або кількох увімкнених джерел пакетів. Розгорніть розділ «Стан джерел пакетів» вище або повторіть сканування, перш ніж вважати, що все оновлено.
empty-scan-failed-cta = Повторити сканування

loading-initial-title = Готуємося...
loading-initial-desc = Підготовка ваших програм та інформації про пакети.
loading-sources-title = Перевірка ваших джерел програмного забезпечення
loading-sources-desc = Пошук доступних оновлень серед увімкнених постачальників.
loading-catalog-title = Оновлення каталогу
loading-catalog-desc = Оновлення інформації про програми та індексів пошуку.
loading-startup-desc = Сканування реєстру Windows, папок автозавантаження, запланованих завдань та програм у пакетах.

empty-queue-status = ЧЕРГА У СПОКОЙНОМУ СТАНІ
empty-queue-idle-title = На фронті встановлення все спокійно.
empty-queue-idle-desc = Наразі немає активних завдань. Коли ви встановлюєте або оновлюєте програму, тут ви побачите її хід виконання та вихідні дані команди.
empty-queue-idle-cta = Переглянути програми
empty-queue-filtered-title = Жодне завдання не відповідає цьому фільтру.
empty-queue-filtered-desc = Жодне завдання в черзі або завершене завдання не відповідає фільтру активного статусу.
empty-queue-filtered-cta = Показати всі завдання

empty-updates-clean-title = Усе оновлено.
empty-updates-clean-desc = Ваші встановлені додатки у порядку. Ми повідомимо вас, коли з’являться оновлення.
empty-updates-clean-cta = Перевірити наявність оновлень
empty-updates-filtered-desc = Скасуйте фільтр за активним постачальником або екосистемою, щоб переглянути всі доступні оновлення.
empty-updates-filtered-cta = Показати всіх постачальників
empty-updates-queued-title = Усі очікувані оновлення знаходяться у черзі активності
empty-updates-queued-desc = Хід активних завантажень та встановлень відображається у черзі активності.
empty-updates-queued-cta = Відкрити чергу активності
empty-updates-suppressed-title = Наразі немає оновлень, які можна виконати
empty-updates-suppressed-desc = { $count } виключених програм або пропущених версій приховано з цього списку.
empty-updates-suppressed-cta = Керувати виключеннями ({ $count })

empty-library-title = Ваша колекція починається тут.
empty-library-desc = Встановлені програми з’являться тут, щойно Altair просканує вашу систему.
empty-library-cta = Просканувати встановлені програми
empty-library-filtered-desc = Спробуйте очистити активні фільтри бібліотеки або скоригувати свій пошуковий запит.
empty-duplicates-title = Дублікатів встановлень не знайдено.
empty-duplicates-filtered-desc = Жодна група дублікатів не відповідає вашому поточному фільтру пошуку.
empty-duplicates-desc = Паралельні середовища виконання (VC++ Redistributable, .NET SDK, Python) та версії Insiders/Canary автоматично виключаються, щоб уникнути помилкових спрацьовувань.

empty-discover-title = Чудове програмне забезпечення — вже зовсім поруч.
empty-discover-desc = Досліджуйте корисні програми, відкривайте для себе нові інструменти та створіть свою ідеальну конфігурацію.
empty-discover-cta = Переглянути програми

empty-browse-title = Цей пошук не дав результатів.
empty-browse-desc = Спробуйте ввести іншу назву, ідентифікатор пакета або пошуковий запит. Ви також можете скасувати деякі фільтри.
empty-browse-filtered-desc = Жодна програма не відповідає вашим активним фільтрам за категорією або атрибутами.

empty-startup-title = Тихий запуск Windows.
empty-startup-desc = У цій системі не виявлено записів автозапуску.
empty-startup-filtered-desc = Не знайдено записів автозапуску, що відповідають цьому перегляду.
empty-startup-cta = Повторно сканувати записи автозапуску

empty-ignore-overview-title = Жодного додатка не пропущено.
empty-ignore-overview-desc = Тут з’являться додатки та пропущені версії, які ви виключили з оновлень.
empty-ignore-apps-title = Наразі жодних програм не ігнорується.
empty-ignore-apps-filtered-title = Жодні ігноровані програми не відповідають вашому пошуку.
empty-ignore-apps-desc = Відкрийте розгорнуте меню (…) у будь-якому рядку в розділі «Бібліотека» або «Оновлення» та виберіть «Ігнорувати оновлення», щоб приховати всі майбутні оновлення для цієї програми.
empty-ignore-skipped-title = Немає пропущених версій.
empty-ignore-skipped-filtered-title = Жодна пропущена версія не відповідає вашому пошуку.
empty-ignore-skipped-desc = У розділі «Оновлення» відкрийте меню розширеного вибору (…) у будь-якого очікуваного оновлення та виберіть «Пропустити цю версію», щоб відкласти конкретний випуск.
empty-ignore-search-desc = Очистіть або налаштуйте верхнє поле пошуку, щоб переглянути всі виключені записи.

empty-logs-title = Поки що немає про що повідомляти.
empty-logs-desc = Інформація про встановлення, оновлення, видалення та зміни налаштувань з’явиться тут після їхнього запису.
empty-logs-filtered-desc = Жодне записане подія в журналі активності не відповідає активній категорії або фільтру пошуку.

empty-backup-title = Ваша перша резервна копія чекає на створення.
empty-backup-desc = У будь-який час збережіть локальний знімок у форматі .toml або .ubundle ваших встановлених програм та налаштувань.
empty-backup-cta = Створити резервну копію зараз
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Скасувати
uninst-confirm-start = Почати видалення
uninst-confirm-dry-run = Запустити пробне сканування
uninst-confirm-force = Сканувати та примусово видалити
uninst-opt-restore-point = Створити точку відновлення системи Windows
uninst-opt-silent-fallback = Видалити в автоматичному режимі (у разі потреби перейти до інтерактивного режиму)
uninst-opt-close-running = Автоматично закрити запущені процеси програми
uninst-opt-scan-leftovers = Сканувати залишки після видалення
uninst-opt-dry-run = Тільки симуляція / тестове сканування (файли не видаляються)
uninst-quarantine-title = Видалення резервних копій безпеки та карантин
uninst-quarantine-restore = Відновити
uninst-quarantine-purge = Очистити прострочені
uninst-audit-program-files = Перевірка папки «Program Files»
nav-recovery = Точки відновлення
recovery-title = Точки відновлення та відновлення
recovery-subtitle = Створюйте, перевіряйте та безпечно керуйте точками відновлення системи Windows разом із резервними копіями карантину Altair для видалення.
recovery-open-rstrui = Відкрити «Відновлення системи»
recovery-create-title = Створити точку відновлення вручну
recovery-create-cta = Створити точку відновлення

# Windows Debloater
nav-debloater = Debloater
debloat-title = Windows Debloater та конфіденційність
debloat-subtitle = Безпечно зменшуйте обсяг телеметрії, реклами, зайвих елементів штучного інтелекту та рекламних додатків за допомогою попереднього перегляду змін у реальному часі та миттєвого відкату.

# --- v0.7.0 Розширення локалізації ---
common-cancel = Скасувати
common-clear = Очистити
common-details = Деталі
common-installed = Встановлено
common-not-installed = Не встановлено
common-selected-count = Вибрано { $count }
discover-browse-all = Переглянути всі програми
discover-explore-pack = Переглянути пакет
discover-favorites-title = Ваші улюблені ({ $count })
discover-favorites-view-all = Переглянути всі в розділі «Перегляд» →
discover-featured-pack-badge = РЕКОМЕНДОВАНИЙ СТАРТОВИЙ ПАКЕТ
discover-featured-today-badge = Оновлюється щодня
discover-featured-today-subtitle = Чотири ретельно підібрані пропозиції, що автоматично змінюються щодня
discover-featured-today-title = Рекомендовано сьогодні
discover-install-all = Встановити все ({ $count })
discover-install-selected = Встановити вибране ({ $count })
discover-save-as-pack = Зберегти як пакет
discover-scanning-banner = Сканування встановлених програм Windows та перевірка наявності оновлень...
donation-banner-dismiss = Закрити
donation-banner-donate = Зробити пожертву
donation-banner-message = Altair розроблено одним розробником — безкоштовно та без реклами. Якщо програма економить ваш час, невелика пожертва допоможе підтримати її роботу!
donation-banner-never = Більше не нагадувати
palette-apps-header = ПРОГРАМИ (Підібрані + WinGet у реальному часі)
palette-apps-searching = ПРОГРАМИ (Пошук у WinGet в режимі реального часу...)
palette-check-updates = Перевірити / Запустити оновлення
palette-density-comfortable = Щільність: Зручна
palette-density-compact = Щільність: Компактна
palette-density-spacious = Щільність: Простора
palette-favorites = ★ Улюблені ({ $count })
palette-footer-hint = Enter: відкрити перший збіг • Alt+Вліво: назад • Esc: закрити
palette-go-library = Перейти до бібліотеки
palette-ignore-list = Список ігнорування
palette-open-settings = Відкрити налаштування
palette-quick-actions = ШВИДКІ ДІЇ
sc-hud-back = Назад / Закрити
sc-hud-close = Закрити / Назад
sc-hud-hold-hint = Утримуйте { $key }, щоб переглянути • Esc, щоб приховати
sc-hud-logs = Журнали активності
sc-hud-palette = Палітра команд
sc-hud-refresh = Оновити
sc-hud-screens = Перемикати екрани
sc-hud-search = Фокус на пошук
sc-hud-sidebar = Увімкнути/вимкнути бічну панель
sc-hud-title = КОМБІНАЦІЇ КЛАВІШ
settings-btn-copy-diag = Копіювати діагностичні дані
settings-btn-open-logs-folder = Відкрити папку журналів
settings-donation-disable-hint = За замовчуванням ця опція вимкнена, тому Altair кожні 15 днів відображає ввічливе нагадування про підтримку незалежного розробника. Увімкніть цю опцію, щоб приховати це нагадування назавжди.
settings-donation-disable-label = Не нагадувати мені про пожертвування знову
settings-logs-privacy-badge = Тільки на пристрої
settings-logs-privacy-desc = Усі журнали активності, вихідні дані черги та локальна діагностика залишаються виключно на вашому ПК і ніколи не надсилаються куди-небудь автоматично. Автоматичне очищення (за замовчуванням: 15 днів для журналів активності, 14 днів для діагностичних даних) дозволяє мінімізувати використання дискового простору, зберігаючи при цьому контекст за кілька днів.
settings-logs-privacy-title = 100% локальна конфіденційність та повідомлення про проблеми
settings-nav-shortcuts-desc = Вбудовані екранні комбінації клавіш відповідають порядку на бічній панелі. У будь-який момент утримуйте клавішу накладки комбінацій, щоб відобразити назви клавіш безпосередньо в інтерфейсі:
settings-nav-shortcuts-section = Екранні клавіші швидкого доступу
settings-shortcut-back = Повернутися назад
settings-shortcut-overlay-custom = Встановити власну клавішу
settings-shortcut-overlay-desc = Утримуйте цю клавішу (за замовчуванням: Ctrl), щоб відобразити позначки клавіш швидкого доступу безпосередньо на бічній панелі, панелі заголовка та панелі швидкого доступу.
settings-shortcut-overlay-key = Утримуйте клавішу:
settings-shortcut-overlay-press = Натисніть будь-яку клавішу... (Esc — скасувати)
settings-shortcut-overlay-section = Підказки щодо екранних скорочень
settings-support-section = Підтримка та нагадування
support-card-all-cta = Переглянути всі проблеми на GitHub
support-card-all-desc = Перед публікацією перевірте наявні обговорення, відомі проблеми та активні виправлення у дорожній карті на GitHub.
support-card-all-title = Переглянути відкриті проблеми
support-card-app-cta = Надіслати пропозицію щодо програми
support-card-app-desc = Рекомендуйте чудову безкоштовну програму або утиліту з відкритим кодом для Windows для добірки Altair.
support-card-app-title = Запропонувати додаток для добірки
support-card-bug-cta = Відкрити форму звіту про помилку
support-card-bug-desc = Повідомляйте про збій у роботі, помилки аналізу WinGet/Scoop, збої в інтерфейсі користувача або проблеми із запуском, використовуючи шаблон звіту про помилку.
support-card-bug-title = Повідомити про помилку / проблему
support-card-feat-cta = Відкрити форму запиту на додавання функції
support-card-feat-desc = Запропонуйте нові функції магазину, сценарії роботи з клавіатурою, опції менеджера пакетів або вдосконалення Starter Pack.
support-card-feat-title = Запропонувати функцію
support-header-badge = ПРОБЛЕМИ НА GITHUB • ПІДТРИМКА СПІЛЬНОТИ
