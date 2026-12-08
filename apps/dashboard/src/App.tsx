import { useEffect, useState, type FormEvent, type ReactNode } from "react";

const API_BASE = (import.meta.env.VITE_ORVEX_API_BASE_URL ?? "").replace(/\/$/, "");

type Notice = { kind: "success" | "error" | "info"; message: string };

async function apiRequest<T = void>(path: string, body?: Record<string, string>, accessToken?: string): Promise<T> {
  const response = await fetch(`${API_BASE}/api/v1/auth${path}`, {
    method: "POST",
    credentials: "include",
    headers: {
      ...(body ? { "Content-Type": "application/json" } : {}),
      Accept: "application/json",
      ...(accessToken ? { Authorization: `Bearer ${accessToken}` } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });

  if (response.ok) {
    if (response.status === 204) return undefined as T;
    const contentType = response.headers.get("content-type") ?? "";
    return (contentType.includes("application/json") ? await response.json() : undefined) as T;
  }

  let message = "Запит не виконано. Спробуй ще раз.";
  try {
    const payload: unknown = await response.json();
    if (
      typeof payload === "object" &&
      payload !== null &&
      "error" in payload &&
      typeof payload.error === "object" &&
      payload.error !== null &&
      "message" in payload.error &&
      typeof payload.error.message === "string"
    ) {
      message = payload.error.message;
    }
  } catch {
    // Keep the generic message when the API response is not JSON.
  }
  throw new Error(message);
}

async function refreshSession(): Promise<TokenResponse> {
  const request = () => apiRequest<TokenResponse>("/refresh");
  if (!navigator.locks) return request();
  return navigator.locks.request("orvex-refresh-session", request);
}

function Brand() {
  return (
    <a className="brand" href="/" aria-label="ORVEX, головна">
      <span className="brand-mark">O</span>
      <span>ORVEX</span>
    </a>
  );
}

function Shell({ children }: { children: ReactNode }) {
  return (
    <main className="page-shell">
      <header className="topbar">
        <Brand />
        <span className="topbar-caption">SERVER MANAGEMENT PLATFORM</span>
      </header>
      <section className="auth-layout">
        <div className="intro">
          <div className="eyebrow"><span className="status-dot" /> CONTROL CENTER</div>
          <h1>Керуй серверами.<br /><span>В одному місці.</span></h1>
          <p>ORVEX об'єднує керування Minecraft-серверами, командою та інструментами в єдиній панелі.</p>
          <div className="intro-footer">
            <span>SECURE BY DESIGN</span>
            <span>ORVEX PLATFORM · EARLY ACCESS</span>
          </div>
        </div>
        <div className="form-wrap">{children}</div>
      </section>
      <footer className="site-footer">
        <span>© {new Date().getFullYear()} ORVEX</span>
        <span>Paper-first server management</span>
      </footer>
    </main>
  );
}

function NoticeView({ notice }: { notice: Notice | null }) {
  if (!notice) return null;
  return <div className={`notice notice-${notice.kind}`} role="status">{notice.message}</div>;
}

function VerifyEmail() {
  const [state, setState] = useState<"loading" | "success" | "error">("loading");
  const [message, setMessage] = useState("Перевіряємо посилання підтвердження.");

  useEffect(() => {
    const token = new URLSearchParams(window.location.search).get("token");
    if (!token) {
      setState("error");
      setMessage("У посиланні немає токена підтвердження.");
      return;
    }

    let active = true;
    apiRequest("/verify-email", { token })
      .then(() => {
        if (active) {
          setState("success");
          setMessage("Email підтверджено. Тепер ти можеш увійти в ORVEX.");
        }
      })
      .catch((error: unknown) => {
        if (active) {
          setState("error");
          setMessage(error instanceof Error ? error.message : "Посилання недійсне або застаріле.");
        }
      });

    return () => { active = false; };
  }, []);

  return (
    <AuthCard title="Підтвердження email" subtitle="Завершення реєстрації ORVEX">
      <div className={`result-icon result-${state}`}>{state === "loading" ? "…" : state === "success" ? "✓" : "!"}</div>
      <p className="result-message">{message}</p>
      {state !== "loading" && <a className="primary-link" href="/auth/login">Перейти до входу <span>→</span></a>}
    </AuthCard>
  );
}

function PasswordReset() {
  const token = new URLSearchParams(window.location.search).get("token") ?? "";
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [notice, setNotice] = useState<Notice | null>(null);
  const [busy, setBusy] = useState(false);
  const [sent, setSent] = useState(false);

  async function requestReset(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      await apiRequest("/password-reset/request", { email });
      setSent(true);
      setNotice({ kind: "success", message: "Якщо адреса зареєстрована та підтверджена, лист надійде найближчим часом." });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося надіслати запит." });
    } finally {
      setBusy(false);
    }
  }

  async function confirmReset(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (password !== confirmation) {
      setNotice({ kind: "error", message: "Паролі не збігаються." });
      return;
    }
    setBusy(true);
    setNotice(null);
    try {
      await apiRequest("/password-reset/confirm", { token, new_password: password });
      setNotice({ kind: "success", message: "Пароль змінено. Увійди з новим паролем." });
      setPassword("");
      setConfirmation("");
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося змінити пароль." });
    } finally {
      setBusy(false);
    }
  }

  if (token) {
    return (
      <AuthCard title="Новий пароль" subtitle="Створи новий пароль для свого акаунта">
        <form onSubmit={confirmReset} className="form-stack">
          <label>Новий пароль<input type="password" value={password} onChange={(event) => setPassword(event.target.value)} minLength={12} maxLength={1024} autoComplete="new-password" required /></label>
          <label>Повтори пароль<input type="password" value={confirmation} onChange={(event) => setConfirmation(event.target.value)} minLength={12} maxLength={1024} autoComplete="new-password" required /></label>
          <NoticeView notice={notice} />
          <button className="primary-button" type="submit" disabled={busy}>{busy ? "Зберігаємо…" : "Змінити пароль"}</button>
        </form>
      </AuthCard>
    );
  }

  return (
    <AuthCard title="Відновлення пароля" subtitle="Надішлемо посилання на підтверджену адресу email">
      {sent ? <NoticeView notice={notice} /> : (
        <form onSubmit={requestReset} className="form-stack">
          <label>Email<input type="email" value={email} onChange={(event) => setEmail(event.target.value)} autoComplete="email" required /></label>
          <NoticeView notice={notice} />
          <button className="primary-button" type="submit" disabled={busy}>{busy ? "Надсилаємо…" : "Надіслати посилання"}</button>
        </form>
      )}
      <a className="text-link" href="/auth/login">Повернутися до входу</a>
    </AuthCard>
  );
}

function AuthCard({ title, subtitle, children }: { title: string; subtitle: string; children: ReactNode }) {
  return (
    <div className="auth-card">
      <div className="card-kicker">ACCOUNT SECURITY</div>
      <h2>{title}</h2>
      <p className="card-subtitle">{subtitle}</p>
      {children}
    </div>
  );
}

function Home() {
  return (
    <AuthCard title="ORVEX Dashboard" subtitle="Панель керування серверами готується до першого запуску.">
      <div className="home-links">
        <a className="primary-link" href="/auth/login">Увійти <span>→</span></a>
        <a className="secondary-link" href="/auth/register">Створити акаунт</a>
        <a className="text-link" href="/auth/forgot-password">Забув пароль?</a>
      </div>
    </AuthCard>
  );
}

type TokenResponse = {
  access_token: string;
  expires_in: number;
  user_id: string;
  account_id: string;
  account_name: string;
  permissions: string[];
};

type SessionData = TokenResponse & { expiresAt: number };
type AccountChoice = { id: string; name: string };
type LoginResult = TokenResponse | { status: "account_selection_required"; accounts: AccountChoice[] };

function isAccountSelection(result: LoginResult): result is { status: "account_selection_required"; accounts: AccountChoice[] } {
  return "status" in result && result.status === "account_selection_required";
}

function LoginForm({ onLogin }: { onLogin: (session: SessionData) => void }) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [accounts, setAccounts] = useState<AccountChoice[]>([]);
  const [accountId, setAccountId] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      const result = await apiRequest<LoginResult>("/login", {
        email,
        password,
        ...(accountId ? { account_id: accountId } : {}),
      });
      if (isAccountSelection(result)) {
        setAccounts(result.accounts);
        setAccountId(result.accounts[0]?.id ?? "");
        setNotice({ kind: "info", message: "Для цього email знайдено кілька акаунтів. Обери потрібний." });
        return;
      }
      onLogin({ ...result, expiresAt: Date.now() + result.expires_in * 1000 });
    } catch (error) {
      setAccounts([]);
      setAccountId("");
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося увійти. Перевір email і пароль." });
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard title="Вхід" subtitle="Увійди до свого акаунта ORVEX">
      <form className="form-stack" onSubmit={submit}>
        <label>Email<input type="email" value={email} onChange={(event) => { setEmail(event.target.value); setAccounts([]); setAccountId(""); }} autoComplete="username" maxLength={254} required /></label>
        <label>Пароль<input type="password" value={password} onChange={(event) => { setPassword(event.target.value); setAccounts([]); setAccountId(""); }} autoComplete="current-password" required /></label>
        {accounts.length > 0 && (
          <label>Акаунт
            <select value={accountId} onChange={(event) => setAccountId(event.target.value)} required>
              {accounts.map((account) => <option key={account.id} value={account.id}>{account.name}</option>)}
            </select>
          </label>
        )}
        <NoticeView notice={notice} />
        <button className="primary-button" type="submit" disabled={busy || (accounts.length > 0 && !accountId)}>{busy ? "Входимо…" : accounts.length > 0 ? "Продовжити" : "Увійти"}</button>
      </form>
      <a className="text-link" href="/auth/forgot-password">Забув пароль?</a>
      <div className="auth-switch">Ще немає акаунта? <a href="/auth/register">Зареєструватися</a></div>
    </AuthCard>
  );
}

function RegisterForm() {
  const [displayName, setDisplayName] = useState("");
  const [accountName, setAccountName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [busy, setBusy] = useState(false);
  const [complete, setComplete] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (password !== confirmation) {
      setNotice({ kind: "error", message: "Паролі не збігаються." });
      return;
    }
    setBusy(true);
    setNotice(null);
    try {
      await apiRequest("/register", { display_name: displayName, account_name: accountName, email, password });
      setComplete(true);
      setNotice({ kind: "success", message: "Акаунт створено. Перевір пошту та підтвердь email перед входом." });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося створити акаунт." });
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard title="Створення акаунта" subtitle="Створи ORVEX акаунт для керування своїми серверами">
      {complete ? (
        <>
          <NoticeView notice={notice} />
          <a className="primary-link" href="/auth/login">Перейти до входу <span>→</span></a>
        </>
      ) : (
        <form className="form-stack" onSubmit={submit}>
          <label>Твоє ім'я<input value={displayName} onChange={(event) => setDisplayName(event.target.value)} autoComplete="name" maxLength={80} required /></label>
          <label>Назва акаунта або мережі<input value={accountName} onChange={(event) => setAccountName(event.target.value)} maxLength={80} required /></label>
          <label>Email<input type="email" value={email} onChange={(event) => setEmail(event.target.value)} autoComplete="email" maxLength={254} required /></label>
          <label>Пароль<input type="password" value={password} onChange={(event) => setPassword(event.target.value)} autoComplete="new-password" minLength={12} maxLength={1024} required /><span className="field-hint">Щонайменше 12 символів</span></label>
          <label>Повтори пароль<input type="password" value={confirmation} onChange={(event) => setConfirmation(event.target.value)} autoComplete="new-password" minLength={12} maxLength={1024} required /></label>
          <NoticeView notice={notice} />
          <button className="primary-button" type="submit" disabled={busy}>{busy ? "Створюємо…" : "Створити акаунт"}</button>
        </form>
      )}
      {!complete && <div className="auth-switch">Вже маєш акаунт? <a href="/auth/login">Увійти</a></div>}
    </AuthCard>
  );
}

function DashboardHome({ session, onLogout, onSessionUpdate }: { session: SessionData; onLogout: () => void; onSessionUpdate: (session: SessionData) => void }) {
  const [identity, setIdentity] = useState<{ subject: string; account_id: string; permissions: string[] } | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    const delay = Math.max(session.expiresAt - Date.now() - 60_000, 0);
    const timer = window.setTimeout(async () => {
      try {
        const rotated = await refreshSession();
        if (active) {
          onSessionUpdate({ ...rotated, expiresAt: Date.now() + rotated.expires_in * 1000 });
        }
      } catch {
        if (active) onLogout();
      }
    }, delay);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [session.expiresAt, onSessionUpdate]);

  useEffect(() => {
    let active = true;
    async function loadIdentity() {
      try {
        let current = session;
        if (Date.now() >= current.expiresAt - 30_000) {
          const rotated = await apiRequest<TokenResponse>("/refresh");
          current = { ...rotated, expiresAt: Date.now() + rotated.expires_in * 1000 };
          onSessionUpdate(current);
        }
        const response = await fetch(`${API_BASE}/api/v1/me`, {
          credentials: "include",
          headers: { Accept: "application/json", Authorization: `Bearer ${current.access_token}` },
        });
        if (!response.ok) throw new Error("Сесію завершено. Увійди ще раз.");
        const payload = await response.json();
        if (active) setIdentity(payload);
      } catch (error) {
        if (active) setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завантажити акаунт." });
      }
    }
    void loadIdentity();
    return () => { active = false; };
  }, [session]);

  async function logout() {
    setBusy(true);
    setNotice(null);
    try {
      await apiRequest("/logout");
      onLogout();
    } catch (error) {
      setNotice({
        kind: "error",
        message: error instanceof Error ? error.message : "Не вдалося завершити сесію. Перевір підключення та повтори.",
      });
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard title={session.account_name} subtitle="Твій акаунт ORVEX готовий до налаштування серверів.">
      <div className="account-summary">
        <div><span>ACCOUNT ID</span><strong>{session.account_id}</strong></div>
        <div><span>USER ID</span><strong>{session.user_id}</strong></div>
        <div><span>Дозволи</span><strong>{identity?.permissions?.length ?? session.permissions.length}</strong></div>
      </div>
      <NoticeView notice={notice} />
      <div className="notice notice-info">Refresh-сесія зберігається в HttpOnly cookie на 30 днів. Access-токен оновлюється автоматично та не записується в браузерне сховище.</div>
      <button className="secondary-button" type="button" onClick={() => void logout()} disabled={busy}>{busy ? "Вихід…" : "Вийти з акаунта"}</button>
    </AuthCard>
  );
}

export default function App() {
  const path = window.location.pathname.replace(/\/$/, "") || "/";
  const shouldRestoreSession = path === "/" || path === "/dashboard" || path === "/auth/login";
  const [session, setSession] = useState<SessionData | null>(null);
  const [restoring, setRestoring] = useState(shouldRestoreSession);

  useEffect(() => {
    if (!shouldRestoreSession) return;
    let active = true;
    apiRequest<TokenResponse>("/refresh")
      .then((result) => {
        if (active) setSession({ ...result, expiresAt: Date.now() + result.expires_in * 1000 });
      })
      .catch(() => {
        // No active browser session. The login page remains available.
      })
      .finally(() => {
        if (active) setRestoring(false);
      });
    return () => { active = false; };
  }, []);

  let page: ReactNode;
  if (restoring) {
    page = <AuthCard title="Перевірка сесії" subtitle="Захищене підключення до акаунта ORVEX"><NoticeView notice={{ kind: "info", message: "Перевіряємо активну сесію…" }} /></AuthCard>;
  } else {
  switch (path) {
    case "/auth/verify-email":
      page = <VerifyEmail />;
      break;
    case "/auth/reset-password":
    case "/auth/forgot-password":
      page = <PasswordReset />;
      break;
    case "/auth/login":
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <LoginForm onLogin={setSession} />;
      break;
    case "/auth/register":
      page = <RegisterForm />;
      break;
    case "/dashboard":
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <LoginForm onLogin={setSession} />;
      break;
    default:
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <Home />;
    }
  }
  return <Shell>{page}</Shell>;
}
