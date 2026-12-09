type Locale = "uk" | "en" | "ru";

const translations: Record<string, Record<Locale, string>> = {
  "Моніторинг серверів": { uk: "Моніторинг серверів", en: "Server monitoring", ru: "Мониторинг серверов" },
  "Поточні показники підключених Paper-серверів.": { uk: "Поточні показники підключених Paper-серверів.", en: "Live metrics from connected Paper servers.", ru: "Текущие показатели подключённых Paper-серверов." },
  "Відкрити моніторинг →": { uk: "Відкрити моніторинг →", en: "Open monitoring →", ru: "Открыть мониторинг →" },
  "Назад до Dashboard": { uk: "Назад до Dashboard", en: "Back to Dashboard", ru: "Назад в Dashboard" },
  "Усього серверів": { uk: "Усього серверів", en: "Total servers", ru: "Всего серверов" },
  "Онлайн": { uk: "Онлайн", en: "Online", ru: "Онлайн" },
  "Не онлайн": { uk: "Не онлайн", en: "Not online", ru: "Не в сети" },
  "Дані оновлюються автоматично кожні 10 секунд. TPS і MSPT надходять від Paper-плагіна.": { uk: "Дані оновлюються автоматично кожні 10 секунд. TPS і MSPT надходять від Paper-плагіна.", en: "Metrics refresh every 10 seconds. TPS and MSPT are reported by the Paper plugin.", ru: "Показатели обновляются каждые 10 секунд. TPS и MSPT передаёт Paper-плагин." },
  "Підключених серверів поки немає. Створи сервер у Dashboard і підключи Paper-плагін.": { uk: "Підключених серверів поки немає. Створи сервер у Dashboard і підключи Paper-плагін.", en: "No servers connected yet. Create a server in the Dashboard and connect the Paper plugin.", ru: "Подключённых серверов пока нет. Создай сервер в Dashboard и подключи Paper-плагин." },
  "Норма": { uk: "Норма", en: "Healthy", ru: "Норма" },
  "Знижено": { uk: "Знижено", en: "Degraded", ru: "Снижено" },
  "Критично": { uk: "Критично", en: "Critical", ru: "Критично" },
  "Очікуємо дані": { uk: "Очікуємо дані", en: "Waiting for data", ru: "Ожидаем данные" },
  "Підвищено": { uk: "Підвищено", en: "Elevated", ru: "Повышено" },
  "Високе навантаження": { uk: "Високе навантаження", en: "High load", ru: "Высокая нагрузка" },
  "Онлайн зараз": { uk: "Онлайн зараз", en: "Online now", ru: "Сейчас онлайн" },
  "Пам'ять JVM": { uk: "Пам'ять JVM", en: "JVM memory", ru: "Память JVM" },
  "Використання пам'яті JVM": { uk: "Використання пам'яті JVM", en: "JVM memory usage", ru: "Использование памяти JVM" },
  " використано": { uk: " використано", en: " used", ru: " использовано" },
  "Uptime: ": { uk: "Uptime: ", en: "Uptime: ", ru: "Uptime: " },
  "Останнє оновлення: ": { uk: "Останнє оновлення: ", en: "Last update: ", ru: "Последнее обновление: " },
  "Плагін ще не передав показники сервера.": { uk: "Плагін ще не передав показники сервера.", en: "The plugin has not reported server metrics yet.", ru: "Плагин ещё не передал показатели сервера." },
  "Не вдалося оновити показники: ": { uk: "Не вдалося оновити показники: ", en: "Could not refresh metrics: ", ru: "Не удалось обновить показатели: " },
  "Підключені сервери": { uk: "Підключені сервери", en: "Connected servers", ru: "Подключённые серверы" },
  "Назва сервера": { uk: "Назва сервера", en: "Server name", ru: "Название сервера" },
  "Створити сервер і токен": { uk: "Створити сервер і токен", en: "Create server and token", ru: "Создать сервер и токен" },
  "Одноразовий токен підключення": { uk: "Одноразовий токен підключення", en: "One-time pairing token", ru: "Одноразовый токен подключения" },
  "Дійсний до ": { uk: "Дійсний до ", en: "Дійсний до ", ru: "Дійсний до " },
  "Введи його під час налаштування ORVEX-плагіна на Paper-сервері.": { uk: "Введи його під час налаштування ORVEX-плагіна на Paper-сервері.", en: "Enter it when configuring the ORVEX plugin on your Paper server.", ru: "Введи его при настройке ORVEX-плагина на Paper-сервере." },
  "Скопіювати токен": { uk: "Скопіювати токен", en: "Copy token", ru: "Скопировать токен" },
  "Підключених серверів поки немає.": { uk: "Підключених серверів поки немає.", en: "No servers connected yet.", ru: "Подключённых серверов пока нет." },
  "Очікує підключення": { uk: "Очікує підключення", en: "Waiting for connection", ru: "Ожидает подключения" },
  "Немає даних": { uk: "Немає даних", en: "No data", ru: "Нет данных" },
  "Не підключено": { uk: "Не підключено", en: "Not connected", ru: "Не подключён" },
  "Результат невідомий": { uk: "Результат невідомий", en: "Outcome unknown", ru: "Результат неизвестен" },
  "Останній зв'язок: ": { uk: "Останній зв'язок: ", en: "Останній зв'язок: ", ru: "Останній зв'язок: " },
  "Ще не було": { uk: "Ще не було", en: "Never", ru: "Ещё не было" },
  "Гравці: ": { uk: "Гравці: ", en: "Players: ", ru: "Игроки: " },
  "TPS: ": { uk: "TPS: ", en: "TPS: ", ru: "TPS: " },
  "MSPT: ": { uk: "MSPT: ", en: "MSPT: ", ru: "MSPT: " },
  "Новий токен": { uk: "Новий токен", en: "New token", ru: "Новый токен" },
  "Відкликати доступ": { uk: "Відкликати доступ", en: "Revoke access", ru: "Отозвать доступ" },
  "Сервер створено. Токен підключення готовий.": { uk: "Сервер створено. Токен підключення готовий.", en: "Server created. Pairing token is ready.", ru: "Сервер создан. Токен подключения готов." },
  "Новий токен підключення створено.": { uk: "Новий токен підключення створено.", en: "A new pairing token was created.", ru: "Создан новый токен подключения." },
  "Доступ сервера відкликано.": { uk: "Доступ сервера відкликано.", en: "Server access has been revoked.", ru: "Доступ сервера отозван." },
  "Токен скопійовано.": { uk: "Токен скопійовано.", en: "Token copied.", ru: "Токен скопирован." },
  "Не вдалося скопіювати токен. Скопіюй його вручну.": { uk: "Не вдалося скопіювати токен. Скопіюй його вручну.", en: "Could not copy the token. Copy it manually.", ru: "Не удалось скопировать токен. Скопируй его вручную." },
  "online": { uk: "online", en: "online", ru: "в сети" },
  "offline": { uk: "offline", en: "offline", ru: "не в сети" },
  "reconnecting": { uk: "reconnecting", en: "reconnecting", ru: "переподключение" },
  "stale": { uk: "stale", en: "stale", ru: "нет связи" },
  "error": { uk: "error", en: "error", ru: "ошибка" },
  "ORVEX, головна": { uk: "ORVEX, головна", en: "ORVEX home", ru: "ORVEX, главная" },
  "Керуй серверами.": { uk: "Керуй серверами.", en: "Manage your servers.", ru: "Управляй серверами." },
  "В одному місці.": { uk: "В одному місці.", en: "All in one place.", ru: "В одном месте." },
  "ORVEX об'єднує керування Minecraft-серверами, командою та інструментами в єдиній панелі.": { uk: "ORVEX об'єднує керування Minecraft-серверами, командою та інструментами в єдиній панелі.", en: "ORVEX brings Minecraft server, team, and tool management into one dashboard.", ru: "ORVEX объединяет управление Minecraft-серверами, командой и инструментами в одной панели." },
  "Запит не виконано. Спробуй ще раз.": { uk: "Запит не виконано. Спробуй ще раз.", en: "The request failed. Please try again.", ru: "Не удалось выполнить запрос. Попробуй ещё раз." },
  "Перевіряємо посилання підтвердження.": { uk: "Перевіряємо посилання підтвердження.", en: "Checking the confirmation link.", ru: "Проверяем ссылку подтверждения." },
  "У посиланні немає токена підтвердження.": { uk: "У посиланні немає токена підтвердження.", en: "The confirmation token is missing from the link.", ru: "В ссылке отсутствует токен подтверждения." },
  "Email підтверджено. Тепер ти можеш увійти в ORVEX.": { uk: "Email підтверджено. Тепер ти можеш увійти в ORVEX.", en: "Email verified. You can now sign in to ORVEX.", ru: "Email подтверждён. Теперь ты можешь войти в ORVEX." },
  "Посилання недійсне або застаріле.": { uk: "Посилання недійсне або застаріле.", en: "This link is invalid or has expired.", ru: "Ссылка недействительна или устарела." },
  "Підтвердження email": { uk: "Підтвердження email", en: "Email verification", ru: "Подтверждение email" },
  "Завершення реєстрації ORVEX": { uk: "Завершення реєстрації ORVEX", en: "Complete your ORVEX registration", ru: "Завершение регистрации ORVEX" },
  "Перейти до входу": { uk: "Перейти до входу", en: "Go to sign in", ru: "Перейти ко входу" },
  "Перевіряємо запит на зміну email.": { uk: "Перевіряємо запит на зміну email.", en: "Checking the email change request.", ru: "Проверяем запрос на смену email." },
  "Нову email-адресу підтверджено. Усі активні сесії завершено. Увійди знову.": { uk: "Нову email-адресу підтверджено. Усі активні сесії завершено. Увійди знову.", en: "Your new email address is verified. All active sessions have been revoked. Sign in again.", ru: "Новый email подтверждён. Все активные сеансы завершены. Войди снова." },
  "Підтвердження нової email-адреси": { uk: "Підтвердження нової email-адреси", en: "Confirm new email address", ru: "Подтверждение нового email-адреса" },
  "Захист облікового запису ORVEX": { uk: "Захист облікового запису ORVEX", en: "ORVEX account security", ru: "Защита аккаунта ORVEX" },
  "Якщо адреса зареєстрована та підтверджена, лист надійде найближчим часом.": { uk: "Якщо адреса зареєстрована та підтверджена, лист надійде найближчим часом.", en: "If this address is registered and verified, an email will arrive shortly.", ru: "Если адрес зарегистрирован и подтверждён, письмо скоро придёт." },
  "Не вдалося надіслати запит.": { uk: "Не вдалося надіслати запит.", en: "Could not send the request.", ru: "Не удалось отправить запрос." },
  "Паролі не збігаються.": { uk: "Паролі не збігаються.", en: "Passwords do not match.", ru: "Пароли не совпадают." },
  "Пароль змінено. Увійди з новим паролем.": { uk: "Пароль змінено. Увійди з новим паролем.", en: "Password changed. Sign in with your new password.", ru: "Пароль изменён. Войди с новым паролем." },
  "Не вдалося змінити пароль.": { uk: "Не вдалося змінити пароль.", en: "Could not change the password.", ru: "Не удалось изменить пароль." },
  "Новий пароль": { uk: "Новий пароль", en: "New password", ru: "Новый пароль" },
  "Створи новий пароль для свого акаунта": { uk: "Створи новий пароль для свого акаунта", en: "Create a new password for your account", ru: "Создай новый пароль для своего аккаунта" },
  "Зберігаємо…": { uk: "Зберігаємо…", en: "Saving…", ru: "Сохраняем…" },
  "Змінити пароль": { uk: "Змінити пароль", en: "Change password", ru: "Изменить пароль" },
  "Відновлення пароля": { uk: "Відновлення пароля", en: "Password recovery", ru: "Восстановление пароля" },
  "Надішлемо посилання на підтверджену адресу email": { uk: "Надішлемо посилання на підтверджену адресу email", en: "We will send a link to your verified email address", ru: "Отправим ссылку на подтверждённый email" },
  "Надсилаємо…": { uk: "Надсилаємо…", en: "Sending…", ru: "Отправляем…" },
  "Надіслати посилання": { uk: "Надіслати посилання", en: "Send link", ru: "Отправить ссылку" },
  "Повернутися до входу": { uk: "Повернутися до входу", en: "Back to sign in", ru: "Вернуться ко входу" },
  "Панель керування серверами готується до першого запуску.": { uk: "Панель керування серверами готується до першого запуску.", en: "The server dashboard is getting ready for its first release.", ru: "Панель управления серверами готовится к первому запуску." },
  "Увійти": { uk: "Увійти", en: "Sign in", ru: "Войти" },
  "Створити акаунт": { uk: "Створити акаунт", en: "Create account", ru: "Создать аккаунт" },
  "Забув пароль?": { uk: "Забув пароль?", en: "Forgot password?", ru: "Забыл пароль?" },
  "Спочатку увійди через email і пароль та підключи Telegram у профілі.": { uk: "Спочатку увійди через email і пароль та підключи Telegram у профілі.", en: "First sign in with your email and password, then link Telegram in your profile.", ru: "Сначала войди по email и паролю, затем подключи Telegram в профиле." },
  "Провайдер не підтвердив email. Перевір налаштування email у провайдера.": { uk: "Провайдер не підтвердив email. Перевір налаштування email у провайдера.", en: "The provider did not verify your email. Check the provider's email settings.", ru: "Провайдер не подтвердил email. Проверь настройки email у провайдера." },
  "Вхід скасовано.": { uk: "Вхід скасовано.", en: "Sign-in was cancelled.", ru: "Вход отменён." },
  "Цей спосіб входу ще не налаштовано.": { uk: "Цей спосіб входу ще не налаштовано.", en: "This sign-in method is not configured yet.", ru: "Этот способ входа ещё не настроен." },
  "Не вдалося завершити соціальний вхід.": { uk: "Не вдалося завершити соціальний вхід.", en: "Could not complete social sign-in.", ru: "Не удалось завершить вход через провайдера." },
  "Для цього email знайдено кілька акаунтів. Обери потрібний.": { uk: "Для цього email знайдено кілька акаунтів. Обери потрібний.", en: "Several accounts use this email. Choose one.", ru: "Для этого email найдено несколько аккаунтов. Выбери нужный." },
  "Введи одноразовий код із застосунку-аутентифікатора або резервний код.": { uk: "Введи одноразовий код із застосунку-аутентифікатора або резервний код.", en: "Enter a one-time code from your authenticator app or a recovery code.", ru: "Введи одноразовый код из приложения-аутентификатора или резервный код." },
  "Не вдалося увійти. Перевір email і пароль.": { uk: "Не вдалося увійти. Перевір email і пароль.", en: "Sign-in failed. Check your email and password.", ru: "Не удалось войти. Проверь email и пароль." },
  "Код не прийнято. Перевір його та спробуй ще раз.": { uk: "Код не прийнято. Перевір його та спробуй ще раз.", en: "Code not accepted. Check it and try again.", ru: "Код не принят. Проверь его и попробуй ещё раз." },
  "Підтвердження входу": { uk: "Підтвердження входу", en: "Verify sign-in", ru: "Подтверждение входа" },
  "Вхід": { uk: "Вхід", en: "Sign in", ru: "Вход" },
  "Захист акаунта ORVEX, другий фактор": { uk: "Захист акаунта ORVEX, другий фактор", en: "ORVEX account security, second factor", ru: "Защита аккаунта ORVEX, второй фактор" },
  "Увійди до свого акаунта ORVEX": { uk: "Увійди до свого акаунта ORVEX", en: "Sign in to your ORVEX account", ru: "Войди в свой аккаунт ORVEX" },
  "Перевіряємо…": { uk: "Перевіряємо…", en: "Checking…", ru: "Проверяем…" },
  "Підтвердити вхід": { uk: "Підтвердити вхід", en: "Confirm sign-in", ru: "Подтвердить вход" },
  "Входимо…": { uk: "Входимо…", en: "Signing in…", ru: "Входим…" },
  "Продовжити": { uk: "Продовжити", en: "Continue", ru: "Продолжить" },
  "Або увійди через": { uk: "Або увійди через", en: "Or continue with", ru: "Или войди через" },
  "Ще немає акаунта?": { uk: "Ще немає акаунта?", en: "Don't have an account?", ru: "Ещё нет аккаунта?" },
  "Зареєструватися": { uk: "Зареєструватися", en: "Sign up", ru: "Зарегистрироваться" },
  "Завершуємо захищений вхід…": { uk: "Завершуємо захищений вхід…", en: "Completing secure sign-in…", ru: "Завершаем защищённый вход…" },
  "Обери акаунт ORVEX для входу.": { uk: "Обери акаунт ORVEX для входу.", en: "Choose an ORVEX account to continue.", ru: "Выбери аккаунт ORVEX для входа." },
  "Введи код другого фактора.": { uk: "Введи код другого фактора.", en: "Enter your second-factor code.", ru: "Введи код второго фактора." },
  "Не вдалося завершити вхід.": { uk: "Не вдалося завершити вхід.", en: "Could not complete sign-in.", ru: "Не удалось завершить вход." },
  "Код не прийнято.": { uk: "Код не прийнято.", en: "Code was not accepted.", ru: "Код не принят." },
  "Вхід через провайдера": { uk: "Вхід через провайдера", en: "Sign in with provider", ru: "Вход через провайдера" },
  "Підтвердження облікового запису ORVEX": { uk: "Підтвердження облікового запису ORVEX", en: "Verify your ORVEX account", ru: "Подтверждение аккаунта ORVEX" },
  "Акаунт створено. Перевір пошту та підтвердь email перед входом.": { uk: "Акаунт створено. Перевір пошту та підтвердь email перед входом.", en: "Account created. Check your inbox and verify your email before signing in.", ru: "Аккаунт создан. Проверь почту и подтверди email перед входом." },
  "Не вдалося створити акаунт.": { uk: "Не вдалося створити акаунт.", en: "Could not create the account.", ru: "Не удалось создать аккаунт." },
  "Створення акаунта": { uk: "Створення акаунта", en: "Create account", ru: "Создание аккаунта" },
  "Створи ORVEX акаунт для керування своїми серверами": { uk: "Створи ORVEX акаунт для керування своїми серверами", en: "Create an ORVEX account to manage your servers", ru: "Создай аккаунт ORVEX для управления своими серверами" },
  "Створюємо…": { uk: "Створюємо…", en: "Creating…", ru: "Создаём…" },
  "Вже маєш акаунт?": { uk: "Вже маєш акаунт?", en: "Already have an account?", ru: "Уже есть аккаунт?" },
  "Профіль оновлено.": { uk: "Профіль оновлено.", en: "Profile updated.", ru: "Профиль обновлён." },
  "Запит на зміну email прийнято. Поточна адреса діє до підтвердження нової.": { uk: "Запит на зміну email прийнято. Поточна адреса діє до підтвердження нової.", en: "Email change requested. Your current address stays active until the new one is verified.", ru: "Запрос на смену email принят. Текущий адрес действует до подтверждения нового." },
  "Запрошення створено. Лист надійде після обробки поштовим worker.": { uk: "Запрошення створено. Лист надійде після обробки поштовим worker.", en: "Invitation created. The email will be sent when the mail worker processes it.", ru: "Приглашение создано. Письмо будет отправлено после обработки почтовым worker." },
  "Роль створено. Вона не має дозволів за замовчуванням.": { uk: "Роль створено. Вона не має дозволів за замовчуванням.", en: "Role created. It has no permissions by default.", ru: "Роль создана. По умолчанию у неё нет разрешений." },
  "Дозволи ролі оновлено.": { uk: "Дозволи ролі оновлено.", en: "Role permissions updated.", ru: "Разрешения роли обновлены." },
  "Роль призначено.": { uk: "Роль призначено.", en: "Role assigned.", ru: "Роль назначена." },
  "Запрошення відкликано.": { uk: "Запрошення відкликано.", en: "Invitation revoked.", ru: "Приглашение отозвано." },
  "Вкажи причину операції.": { uk: "Вкажи причину операції.", en: "Enter a reason for this action.", ru: "Укажи причину действия." },
  "Доступ учасника призупинено.": { uk: "Доступ учасника призупинено.", en: "Member access suspended.", ru: "Доступ участника приостановлен." },
  "Доступ учасника відновлено.": { uk: "Доступ учасника відновлено.", en: "Member access restored.", ru: "Доступ участника восстановлен." },
  "Вкажи причину видалення.": { uk: "Вкажи причину видалення.", en: "Enter a reason for removal.", ru: "Укажи причину удаления." },
  "Учасника видалено з акаунта.": { uk: "Учасника видалено з акаунта.", en: "Member removed from the account.", ru: "Участник удалён из аккаунта." },
  "Не вдалося завантажити журнал аудиту.": { uk: "Не вдалося завантажити журнал аудиту.", en: "Could not load the audit log.", ru: "Не удалось загрузить журнал аудита." },
  "Не вдалося завантажити журнал ролей і дозволів.": { uk: "Не вдалося завантажити журнал ролей і дозволів.", en: "Could not load the roles and permissions log.", ru: "Не удалось загрузить журнал ролей и разрешений." },
  "Сесію завершено.": { uk: "Сесію завершено.", en: "Session revoked.", ru: "Сеанс завершён." },
  "Налаштування 2FA створено. Додай ключ у застосунок-аутентифікатор.": { uk: "Налаштування 2FA створено. Додай ключ у застосунок-аутентифікатор.", en: "2FA setup created. Add the key to your authenticator app.", ru: "Настройка 2FA создана. Добавь ключ в приложение-аутентификатор." },
  "Двофакторну автентифікацію ввімкнено. Збережи резервні коди.": { uk: "Двофакторну автентифікацію ввімкнено. Збережи резервні коди.", en: "Two-factor authentication enabled. Save your recovery codes.", ru: "Двухфакторная аутентификация включена. Сохрани резервные коды." },
  "Двофакторну автентифікацію вимкнено.": { uk: "Двофакторну автентифікацію вимкнено.", en: "Two-factor authentication disabled.", ru: "Двухфакторная аутентификация отключена." },
  "Не вдалося почати підключення.": { uk: "Не вдалося почати підключення.", en: "Could not start linking.", ru: "Не удалось начать подключение." },
  "Не вдалося завершити сесію. Перевір підключення та повтори.": { uk: "Не вдалося завершити сесію. Перевір підключення та повтори.", en: "Could not end the session. Check your connection and try again.", ru: "Не удалось завершить сеанс. Проверь подключение и повтори." },
  "Керування профілем і командою акаунта ORVEX.": { uk: "Керування профілем і командою акаунта ORVEX.", en: "Manage your ORVEX account profile and team.", ru: "Управление профилем и командой аккаунта ORVEX." },
  "Особистий профіль": { uk: "Особистий профіль", en: "Personal profile", ru: "Личный профиль" },
  "Аватар профілю": { uk: "Аватар профілю", en: "Profile avatar", ru: "Аватар профиля" },
  "Ім'я": { uk: "Ім'я", en: "Name", ru: "Имя" },
  "Email підтверджено": { uk: "Email підтверджено", en: "Email verified", ru: "Email подтверждён" },
  "Email ще не підтверджено": { uk: "Email ще не підтверджено", en: "Email not verified yet", ru: "Email ещё не подтверждён" },
  "Колір аватара": { uk: "Колір аватара", en: "Avatar color", ru: "Цвет аватара" },
  "Мова інтерфейсу": { uk: "Мова інтерфейсу", en: "Interface language", ru: "Язык интерфейса" },
  "Українська": { uk: "Українська", en: "Ukrainian", ru: "Украинский" },
  "Системна": { uk: "Системна", en: "System", ru: "Системная" },
  "Темна": { uk: "Темна", en: "Dark", ru: "Тёмная" },
  "Світла": { uk: "Світла", en: "Light", ru: "Светлая" },
  "Тема": { uk: "Тема", en: "Theme", ru: "Тема" },
  "Мова застосовується одразу та зберігається в налаштуваннях профілю.": { uk: "Мова застосовується одразу та зберігається в налаштуваннях профілю.", en: "Language changes apply immediately and are saved in your profile.", ru: "Язык применяется сразу и сохраняется в настройках профиля." },
  "Зберегти налаштування": { uk: "Зберегти налаштування", en: "Save settings", ru: "Сохранить настройки" },
  "Зміна email": { uk: "Зміна email", en: "Change email", ru: "Смена email" },
  "Поточна адреса залишиться активною, доки ти не підтвердиш нову. Після підтвердження ORVEX завершить усі активні сесії.": { uk: "Поточна адреса залишиться активною, доки ти не підтвердиш нову. Після підтвердження ORVEX завершить усі активні сесії.", en: "Your current address remains active until you verify the new one. ORVEX will then revoke all active sessions.", ru: "Текущий адрес останется активным, пока ты не подтвердишь новый. После подтверждения ORVEX завершит все активные сеансы." },
  "Нова email-адреса": { uk: "Нова email-адреса", en: "New email address", ru: "Новый email-адрес" },
  "Поточний пароль": { uk: "Поточний пароль", en: "Current password", ru: "Текущий пароль" },
  "Надіслати підтвердження": { uk: "Надіслати підтвердження", en: "Send confirmation", ru: "Отправить подтверждение" },
  "Двофакторна автентифікація": { uk: "Двофакторна автентифікація", en: "Two-factor authentication", ru: "Двухфакторная аутентификация" },
  "2FA активна. Під час кожного нового входу потрібен код із застосунку або невикористаний резервний код.": { uk: "2FA активна. Під час кожного нового входу потрібен код із застосунку або невикористаний резервний код.", en: "2FA is active. Each new sign-in requires an app code or an unused recovery code.", ru: "2FA активна. При каждом новом входе нужен код из приложения или неиспользованный резервный код." },
  "Код або резервний код": { uk: "Код або резервний код", en: "Code or recovery code", ru: "Код или резервный код" },
  "Вимкнути 2FA": { uk: "Вимкнути 2FA", en: "Disable 2FA", ru: "Отключить 2FA" },
  "Додай цей ключ у застосунок-аутентифікатор. Підтверди налаштування кодом із нього.": { uk: "Додай цей ключ у застосунок-аутентифікатор. Підтверди налаштування кодом із нього.", en: "Add this key to your authenticator app and confirm setup with its code.", ru: "Добавь этот ключ в приложение-аутентификатор и подтверди настройку его кодом." },
  "Шестизначний код": { uk: "Шестизначний код", en: "Six-digit code", ru: "Шестизначный код" },
  "Підтвердити та ввімкнути": { uk: "Підтвердити та ввімкнути", en: "Confirm and enable", ru: "Подтвердить и включить" },
  "Підключи застосунок-аутентифікатор. ORVEX зберігає секрет у зашифрованому вигляді.": { uk: "Підключи застосунок-аутентифікатор. ORVEX зберігає секрет у зашифрованому вигляді.", en: "Connect an authenticator app. ORVEX stores the secret in encrypted form.", ru: "Подключи приложение-аутентификатор. ORVEX хранит секрет в зашифрованном виде." },
  "Налаштувати 2FA": { uk: "Налаштувати 2FA", en: "Set up 2FA", ru: "Настроить 2FA" },
  "Резервні коди. Збережи їх зараз.": { uk: "Резервні коди. Збережи їх зараз.", en: "Recovery codes. Save them now.", ru: "Резервные коды. Сохрани их сейчас." },
  "Кожен код працює один раз. Після закриття сторінки ORVEX більше не показуватиме їх.": { uk: "Кожен код працює один раз. Після закриття сторінки ORVEX більше не показуватиме їх.", en: "Each code works once. ORVEX will not show them again after you leave this page.", ru: "Каждый код действует один раз. После закрытия страницы ORVEX больше не покажет их." },
  "Способи входу": { uk: "Способи входу", en: "Sign-in methods", ru: "Способы входа" },
  "Підключені провайдери дозволяють входити до цього ORVEX акаунта. Telegram не передає email, тому його спочатку потрібно прив'язати тут.": { uk: "Підключені провайдери дозволяють входити до цього ORVEX акаунта. Telegram не передає email, тому його спочатку потрібно прив'язати тут.", en: "Linked providers let you sign in to this ORVEX account. Telegram does not share an email, so link it here first.", ru: "Подключённые провайдеры позволяют входить в этот аккаунт ORVEX. Telegram не передаёт email, поэтому сначала привяжи его здесь." },
  "Підключено": { uk: "Підключено", en: "Connected", ru: "Подключено" },
  "Підключити": { uk: "Підключити", en: "Connect", ru: "Подключить" },
  "Активні сесії": { uk: "Активні сесії", en: "Active sessions", ru: "Активные сеансы" },
  "активних": { uk: "активних", en: "active", ru: "активных" },
  "Активних сесій немає.": { uk: "Активних сесій немає.", en: "No active sessions.", ru: "Активных сеансов нет." },
  "Поточна сесія": { uk: "Поточна сесія", en: "Current session", ru: "Текущий сеанс" },
  "Інша сесія": { uk: "Інша сесія", en: "Other session", ru: "Другой сеанс" },
  "Браузер не передав інформацію про пристрій": { uk: "Браузер не передав інформацію про пристрій", en: "The browser did not provide device information", ru: "Браузер не передал информацию об устройстве" },
  "Створено:": { uk: "Створено:", en: "Created:", ru: "Создан:" },
  "Остання активність:": { uk: "Остання активність:", en: "Last active:", ru: "Последняя активность:" },
  "Дійсна до:": { uk: "Дійсна до:", en: "Expires:", ru: "Действует до:" },
  "Завершити": { uk: "Завершити", en: "Revoke", ru: "Завершить" },
  "Поточну сесію завершує кнопка «Вийти». Інші сесії відображаються окремо.": { uk: "Поточну сесію завершує кнопка «Вийти». Інші сесії відображаються окремо.", en: "Use the Sign out button to end the current session. Other sessions are listed separately.", ru: "Текущий сеанс завершает кнопка «Выйти». Остальные сеансы показаны отдельно." },
  "Команда": { uk: "Команда", en: "Team", ru: "Команда" },
  "учасників": { uk: "учасників", en: "members", ru: "участников" },
  "Без ролі": { uk: "Без ролі", en: "No role", ru: "Без роли" },
  "Призначити роль…": { uk: "Призначити роль…", en: "Assign role…", ru: "Назначить роль…" },
  "Відновити": { uk: "Відновити", en: "Restore", ru: "Восстановить" },
  "Призупинити": { uk: "Призупинити", en: "Suspend", ru: "Приостановить" },
  "Видалити": { uk: "Видалити", en: "Remove", ru: "Удалить" },
  "Журнал аудиту акаунта": { uk: "Журнал аудиту акаунта", en: "Account audit log", ru: "Журнал аудита аккаунта" },
  "записів": { uk: "записів", en: "entries", ru: "записей" },
  "Подій безпеки та керування акаунтом ще немає.": { uk: "Подій безпеки та керування акаунтом ще немає.", en: "There are no account security or management events yet.", ru: "Событий безопасности и управления аккаунтом пока нет." },
  "Створено роль": { uk: "Створено роль", en: "Role created", ru: "Создана роль" },
  "Оновлено дозволи ролі": { uk: "Оновлено дозволи ролі", en: "Role permissions updated", ru: "Обновлены разрешения роли" },
  "Призначено роль учаснику": { uk: "Призначено роль учаснику", en: "Role assigned to member", ru: "Участнику назначена роль" },
  "Знято роль з учасника": { uk: "Знято роль з учасника", en: "Role removed from member", ru: "С участника снята роль" },
  "Успішний вхід": { uk: "Успішний вхід", en: "Successful sign-in", ru: "Успешный вход" },
  "Невдала спроба входу": { uk: "Невдала спроба входу", en: "Failed sign-in attempt", ru: "Неудачная попытка входа" },
  "Оновлено сесію": { uk: "Оновлено сесію", en: "Session refreshed", ru: "Сеанс обновлён" },
  "Завершено сесію": { uk: "Завершено сесію", en: "Session ended", ru: "Сеанс завершён" },
  "Змінено пароль": { uk: "Змінено пароль", en: "Password changed", ru: "Пароль изменён" },
  "Відновлено пароль": { uk: "Відновлено пароль", en: "Password reset", ru: "Пароль восстановлен" },
  "Підтверджено email": { uk: "Підтверджено email", en: "Email verified", ru: "Email подтверждён" },
  "Дозволів:": { uk: "Дозволів:", en: "Permissions:", ru: "Разрешений:" },
  "ID учасника:": { uk: "ID учасника:", en: "Member ID:", ru: "ID участника:" },
  "Завантаження…": { uk: "Завантаження…", en: "Loading…", ru: "Загрузка…" },
  "Показати старіші події": { uk: "Показати старіші події", en: "Show older events", ru: "Показать более старые события" },
  "Журнал аудиту команди": { uk: "Журнал аудиту команди", en: "Team audit log", ru: "Журнал аудита команды" },
  "Подій керування учасниками ще немає.": { uk: "Подій керування учасниками ще немає.", en: "There are no member management events yet.", ru: "Событий управления участниками пока нет." },
  "Доступ призупинено": { uk: "Доступ призупинено", en: "Access suspended", ru: "Доступ приостановлен" },
  "Доступ відновлено": { uk: "Доступ відновлено", en: "Access restored", ru: "Доступ восстановлен" },
  "Учасника видалено": { uk: "Учасника видалено", en: "Member removed", ru: "Участник удалён" },
  "Запросити учасника": { uk: "Запросити учасника", en: "Invite a member", ru: "Пригласить участника" },
  "Email учасника": { uk: "Email учасника", en: "Member email", ru: "Email участника" },
  "Початкова роль": { uk: "Початкова роль", en: "Initial role", ru: "Начальная роль" },
  "Надіслати запрошення": { uk: "Надіслати запрошення", en: "Send invitation", ru: "Отправить приглашение" },
  "Очікують прийняття": { uk: "Очікують прийняття", en: "Pending invitations", ru: "Ожидают принятия" },
  "до": { uk: "до", en: "until", ru: "до" },
  "Відкликати": { uk: "Відкликати", en: "Revoke", ru: "Отозвать" },
  "Ролі акаунта": { uk: "Ролі акаунта", en: "Account roles", ru: "Роли аккаунта" },
  "системна": { uk: "системна", en: "system", ru: "системная" },
  "дозволів": { uk: "дозволів", en: "permissions", ru: "разрешений" },
  "Налаштувати": { uk: "Налаштувати", en: "Configure", ru: "Настроить" },
  "Зберегти дозволи": { uk: "Зберегти дозволи", en: "Save permissions", ru: "Сохранить разрешения" },
  "Скасувати": { uk: "Скасувати", en: "Cancel", ru: "Отмена" },
  "Нова роль": { uk: "Нова роль", en: "New role", ru: "Новая роль" },
  "Створити роль": { uk: "Створити роль", en: "Create role", ru: "Создать роль" },
  "Дозволи": { uk: "Дозволи", en: "Permissions", ru: "Разрешения" },
  "Обробка…": { uk: "Обробка…", en: "Processing…", ru: "Обработка…" },
  "Вийти з акаунта": { uk: "Вийти з акаунта", en: "Sign out", ru: "Выйти из аккаунта" },
  "Перевіряємо запрошення…": { uk: "Перевіряємо запрошення…", en: "Checking invitation…", ru: "Проверяем приглашение…" },
  "У посиланні немає токена запрошення.": { uk: "У посиланні немає токена запрошення.", en: "The invitation token is missing from the link.", ru: "В ссылке отсутствует токен приглашения." },
  "Запрошення до акаунта": { uk: "Запрошення до акаунта", en: "Account invitation", ru: "Приглашение в аккаунт" },
  "Приєднання до команди ORVEX": { uk: "Приєднання до команди ORVEX", en: "Join the ORVEX team", ru: "Присоединение к команде ORVEX" },
  "Відкрити Dashboard": { uk: "Відкрити Dashboard", en: "Open dashboard", ru: "Открыть Dashboard" },
  "Повернутися до Dashboard": { uk: "Повернутися до Dashboard", en: "Back to dashboard", ru: "Вернуться в Dashboard" },
  "Перевірка сесії": { uk: "Перевірка сесії", en: "Checking session", ru: "Проверка сеанса" },
  "Захищене підключення до акаунта ORVEX": { uk: "Захищене підключення до акаунта ORVEX", en: "Secure connection to your ORVEX account", ru: "Защищённое подключение к аккаунту ORVEX" },
  "Перевіряємо активну сесію…": { uk: "Перевіряємо активну сесію…", en: "Checking active session…", ru: "Проверяем активный сеанс…" },
  "Секретний ключ": { uk: "Секретний ключ", en: "Secret key", ru: "Секретный ключ" },
  "Налаштування профілю": { uk: "Налаштування профілю", en: "Profile settings", ru: "Настройки профиля" },

  "Повтори пароль": { uk: "Повтори пароль", en: "Repeat password", ru: "Повтори пароль" },
  "Код підтвердження": { uk: "Код підтвердження", en: "Verification code", ru: "Код подтверждения" },
  "Пароль": { uk: "Пароль", en: "Password", ru: "Пароль" },
  "Акаунт": { uk: "Акаунт", en: "Account", ru: "Аккаунт" },
  "Підтвердити": { uk: "Підтвердити", en: "Confirm", ru: "Подтвердить" },
  "Твоє ім'я": { uk: "Твоє ім'я", en: "Your name", ru: "Твоё имя" },
  "Назва акаунта або мережі": { uk: "Назва акаунта або мережі", en: "Account or network name", ru: "Название аккаунта или сети" },
  "Щонайменше 12 символів": { uk: "Щонайменше 12 символів", en: "At least 12 characters", ru: "Не менее 12 символов" },
  "СЕКРЕТНИЙ КЛЮЧ": { uk: "СЕКРЕТНИЙ КЛЮЧ", en: "SECRET KEY", ru: "СЕКРЕТНЫЙ КЛЮЧ" },
  "Refresh-сесія зберігається в HttpOnly cookie на 30 днів. Access-токен оновлюється автоматично.": { uk: "Refresh-сесія зберігається в HttpOnly cookie на 30 днів. Access-токен оновлюється автоматично.", en: "The refresh session is stored in an HttpOnly cookie for 30 days. The access token refreshes automatically.", ru: "Refresh-сеанс хранится в HttpOnly cookie 30 дней. Access-токен обновляется автоматически." },
  "Завершити цю сесію? Пристрій втратить доступ після наступного оновлення токена.": { uk: "Завершити цю сесію? Пристрій втратить доступ після наступного оновлення токена.", en: "Revoke this session? The device will lose access after its next token refresh.", ru: "Завершить этот сеанс? Устройство потеряет доступ после следующего обновления токена." }

};


export const API_ERROR_CODES = [
  "invalid_input",
  "invalid_or_expired_token",
  "unauthorized",
  "forbidden",
  "not_found",
  "service_unavailable",
  "email_already_registered",
  "two_factor_already_enabled",
  "two_factor_enrollment_missing",
  "two_factor_enrollment_attempts_exhausted",
  "two_factor_state_changed",
  "two_factor_not_enabled",
  "already_a_member",
  "role_name_taken",
  "current_session"
] as const;

type ApiErrorCode = (typeof API_ERROR_CODES)[number];

const apiErrorTranslations: Record<ApiErrorCode, Record<Locale, string>> = {
  invalid_input: { uk: "Перевір введені дані та спробуй ще раз.", en: "Check the submitted information and try again.", ru: "Проверь введённые данные и попробуй ещё раз." },
  invalid_or_expired_token: { uk: "Посилання або токен недійсні, прострочені чи вже використані.", en: "The link or token is invalid, expired, or already used.", ru: "Ссылка или токен недействительны, просрочены или уже использованы." },
  unauthorized: { uk: "Потрібно увійти до акаунта або повторно пройти автентифікацію.", en: "Sign in or authenticate again to continue.", ru: "Войди в аккаунт или пройди аутентификацию повторно." },
  forbidden: { uk: "У тебе немає дозволу на цю дію.", en: "You do not have permission to perform this action.", ru: "У тебя нет разрешения на это действие." },
  not_found: { uk: "Запитаний ресурс не знайдено.", en: "The requested resource was not found.", ru: "Запрошенный ресурс не найден." },
  service_unavailable: { uk: "Сервіс тимчасово недоступний. Спробуй пізніше.", en: "The service is temporarily unavailable. Try again later.", ru: "Сервис временно недоступен. Попробуй позже." },
  email_already_registered: { uk: "Ця email-адреса вже зареєстрована.", en: "This email address is already registered.", ru: "Этот email уже зарегистрирован." },
  two_factor_already_enabled: { uk: "Двофакторну автентифікацію вже ввімкнено.", en: "Two-factor authentication is already enabled.", ru: "Двухфакторная аутентификация уже включена." },
  two_factor_enrollment_missing: { uk: "Налаштування 2FA відсутнє або прострочене. Почни налаштування знову.", en: "The 2FA enrollment is missing or expired. Start setup again.", ru: "Настройка 2FA отсутствует или истекла. Начни настройку заново." },
  two_factor_enrollment_attempts_exhausted: { uk: "Вичерпано спроби підтвердження 2FA. Почни налаштування знову.", en: "The 2FA confirmation attempts are exhausted. Start setup again.", ru: "Попытки подтверждения 2FA исчерпаны. Начни настройку заново." },
  two_factor_state_changed: { uk: "Стан 2FA змінився. Онови сторінку та повтори дію.", en: "The 2FA state changed. Refresh the page and try again.", ru: "Состояние 2FA изменилось. Обнови страницу и повтори действие." },
  two_factor_not_enabled: { uk: "Двофакторну автентифікацію не ввімкнено.", en: "Two-factor authentication is not enabled.", ru: "Двухфакторная аутентификация не включена." },
  already_a_member: { uk: "Цей користувач уже є учасником акаунта.", en: "This user is already a member of the account.", ru: "Этот пользователь уже состоит в аккаунте." },
  role_name_taken: { uk: "Роль із такою назвою вже існує.", en: "A role with this name already exists.", ru: "Роль с таким названием уже существует." },
  current_session: { uk: "Поточну сесію заверши через кнопку виходу.", en: "Use the sign-out action to end the current session.", ru: "Заверши текущий сеанс через кнопку выхода." }
};

export function setActiveLocale(locale: Locale): void {
  activeLocale = locale;
}

export function localizeApiError(code: string | undefined, fallback: string): string {
  if (!code || !Object.prototype.hasOwnProperty.call(apiErrorTranslations, code)) return fallback;
  return apiErrorTranslations[code as ApiErrorCode][activeLocale] ?? fallback;
}

let activeLocale: Locale = "uk";
let observer: MutationObserver | null = null;

function translate(value: string, locale: Locale): string {
  const normalized = value.trim();
  if (!normalized) return value;
  for (const [source, variants] of Object.entries(translations)) {
    if (normalized === source || normalized === variants.en || normalized === variants.ru) {
      const translated = variants[locale];
      const leading = value.match(/^\s*/)?.[0] ?? "";
      const trailing = value.match(/\s*$/)?.[0] ?? "";
      return leading + translated + trailing;
    }
  }

  if (locale !== "uk") {
    const patterns: Array<[RegExp, (match: RegExpMatchArray) => string]> = [
      [/^Призначити роль (.+)$/, (m) => locale === "en" ? `Assign a role to ${m[1]}` : `Назначить роль для ${m[1]}`],
      [/^Причина призупинення доступу для (.+):$/, (m) => locale === "en" ? `Reason for suspending access for ${m[1]}:` : `Причина приостановки доступа для ${m[1]}:`],
      [/^Причина відновлення доступу для (.+):$/, (m) => locale === "en" ? `Reason for restoring access for ${m[1]}:` : `Причина восстановления доступа для ${m[1]}:`],
      [/^Причина видалення учасника (.+):$/, (m) => locale === "en" ? `Reason for removing member ${m[1]}:` : `Причина удаления участника ${m[1]}:`],
      [/^Видалити (.+) з цього акаунта\? Його доступ до інших акаунтів ORVEX не зміниться\.$/, (m) => locale === "en" ? `Remove ${m[1]} from this account? Their access to other ORVEX accounts will not change.` : `Удалить ${m[1]} из этого аккаунта? Доступ к другим аккаунтам ORVEX не изменится.`],
      [/^(.+) підключено до акаунта\.$/, (m) => locale === "en" ? `${m[1]} linked to the account.` : `${m[1]} подключён к аккаунту.`],
      [/^(\d+) активних$/, (m) => locale === "en" ? `${m[1]} active` : `${m[1]} активных`],
      [/^(\d+) записів$/, (m) => locale === "en" ? `${m[1]} entries` : `${m[1]} записей`],
      [/^(\d+) учасників$/, (m) => locale === "en" ? `${m[1]} members` : `${m[1]} участников`],
      [/^Дозволів: (\d+)$/, (m) => locale === "en" ? `Permissions: ${m[1]}` : `Разрешений: ${m[1]}`],
      [/^ID учасника: (.+)$/, (m) => locale === "en" ? `Member ID: ${m[1]}` : `ID участника: ${m[1]}`]
    ];
    for (const [pattern, replacement] of patterns) {
      const match = normalized.match(pattern);
      if (match) return replacement(match);
    }
  }
  return value;
}

function localizeNode(node: Node): void {
  if (node.nodeType === Node.TEXT_NODE) {
    const original = node.nodeValue ?? "";
    const translated = translate(original, activeLocale);
    if (translated !== original) node.nodeValue = translated;
    return;
  }
  if (node instanceof Element) {
    for (const attribute of ["aria-label", "title", "placeholder"]) {
      const value = node.getAttribute(attribute);
      if (value) {
        const translated = translate(value, activeLocale);
        if (translated !== value) node.setAttribute(attribute, translated);
      }
    }
    node.childNodes.forEach(localizeNode);
  }
}

export function setDocumentLocale(locale: Locale): void {
  setActiveLocale(locale);
  document.documentElement.lang = locale;
  localizeNode(document.body);
  if (!observer) {
    observer = new MutationObserver((records) => {
      for (const record of records) {
        record.addedNodes.forEach(localizeNode);
        if (record.type === "characterData" && record.target.nodeType === Node.TEXT_NODE) {
          localizeNode(record.target);
        }
        if (record.type === "attributes" && record.target instanceof Element) {
          localizeNode(record.target);
        }
      }
    });
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
      attributeFilter: ["aria-label", "title", "placeholder"]
    });
  }
}
