import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { localizeApiError, setDocumentLocale } from "./i18n";
import { ApiRequestError, canAssignMemberRoles, loadOptionalResource } from "./dashboard-access";
import { startPolling } from "./server-polling";
import { classifyMspt, classifyTps, memoryUsagePercent } from "./server-monitoring";
import { buildMetricChart, type HistoryMetric, type MetricHistoryPoint } from "./server-metrics";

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
  let errorCode: string | undefined;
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
      errorCode = "code" in payload.error && typeof payload.error.code === "string" ? payload.error.code : undefined;
    }
  } catch {
    // Keep the generic message when the API response is not JSON.
  }
  throw new Error(localizeApiError(errorCode, message));
}


async function fetchAvailableSocialProviders(): Promise<string[]> {
  try {
    const response = await fetch(`${API_BASE}/api/v1/auth/oauth/providers`, {
      credentials: "include",
      headers: { Accept: "application/json" },
    });
    return response.ok ? await response.json() as string[] : [];
  } catch {
    return [];
  }
}

async function refreshSession(): Promise<TokenResponse> {
  const request = () => apiRequest<TokenResponse>("/refresh");
  if (!navigator.locks) return request();
  return navigator.locks.request("orvex-refresh-session", request);
}

async function protectedRequest<T>(
  path: string,
  session: SessionData,
  method = "GET",
  body?: Record<string, unknown>,
): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`, {
    method,
    credentials: "include",
    headers: {
      Accept: "application/json",
      Authorization: `Bearer ${session.access_token}`,
      ...(body ? { "Content-Type": "application/json" } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (response.ok) {
    if (response.status === 204) return undefined as T;
    return (await response.json()) as T;
  }
  let message = "Запит не виконано. Спробуй ще раз.";
  let errorCode: string | undefined;
  try {
    const payload: unknown = await response.json();
    if (typeof payload === "object" && payload !== null && "error" in payload &&
      typeof payload.error === "object" && payload.error !== null &&
      "message" in payload.error && typeof payload.error.message === "string") {
      message = payload.error.message;
      errorCode = "code" in payload.error && typeof payload.error.code === "string" ? payload.error.code : undefined;
    }
  } catch {
    // Keep a generic error when the response is not JSON.
  }
  throw new ApiRequestError(localizeApiError(errorCode, message), response.status);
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

function ConfirmEmailChange() {
  const [state, setState] = useState<"loading" | "success" | "error">("loading");
  const [message, setMessage] = useState("Перевіряємо запит на зміну email.");

  useEffect(() => {
    const token = new URLSearchParams(window.location.search).get("token");
    if (!token) {
      setState("error");
      setMessage("У посиланні немає токена підтвердження.");
      return;
    }
    let active = true;
    apiRequest("/email-change/confirm", { token })
      .then(() => {
        if (active) {
          setState("success");
          setMessage("Нову email-адресу підтверджено. Усі активні сесії завершено. Увійди знову.");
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
    <AuthCard title="Підтвердження нової email-адреси" subtitle="Захист облікового запису ORVEX">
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
type LoginResult =
  | TokenResponse
  | { status: "account_selection_required"; accounts: AccountChoice[] }
  | { status: "two_factor_required"; challenge_token: string; expires_in: number };

function isAccountSelection(result: LoginResult): result is { status: "account_selection_required"; accounts: AccountChoice[] } {
  return "status" in result && result.status === "account_selection_required";
}

function isTwoFactorRequired(result: LoginResult): result is { status: "two_factor_required"; challenge_token: string; expires_in: number } {
  return "status" in result && result.status === "two_factor_required";
}

function LoginForm({ onLogin }: { onLogin: (session: SessionData) => void }) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [accounts, setAccounts] = useState<AccountChoice[]>([]);
  const [accountId, setAccountId] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [challengeToken, setChallengeToken] = useState("");
  const [twoFactorCode, setTwoFactorCode] = useState("");
  const [socialProviders, setSocialProviders] = useState<string[]>([]);

  useEffect(() => {
    let active = true;
    fetchAvailableSocialProviders().then((providers) => { if (active) setSocialProviders(providers); });
    const oauthError = new URLSearchParams(window.location.search).get("oauth_error");
    if (oauthError) {
      const messages: Record<string, string> = {
        telegram_needs_link: "Спочатку увійди через email і пароль та підключи Telegram у профілі.",
        email_not_verified: "Провайдер не підтвердив email. Перевір налаштування email у провайдера.",
        cancelled: "Вхід скасовано.",
        provider_unavailable: "Цей спосіб входу ще не налаштовано.",
      };
      setNotice({ kind: "error", message: messages[oauthError] ?? "Не вдалося завершити соціальний вхід." });
    }
    return () => { active = false; };
  }, []);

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
      if (isTwoFactorRequired(result)) {
        setChallengeToken(result.challenge_token);
        setPassword("");
        setNotice({ kind: "info", message: "Введи одноразовий код із застосунку-аутентифікатора або резервний код." });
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

  async function verifyTwoFactor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      const result = await apiRequest<TokenResponse>("/2fa/verify", {
        challenge_token: challengeToken,
        code: twoFactorCode.trim(),
      });
      onLogin({ ...result, expiresAt: Date.now() + result.expires_in * 1000 });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Код не прийнято. Перевір його та спробуй ще раз." });
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard title={challengeToken ? "Підтвердження входу" : "Вхід"} subtitle={challengeToken ? "Захист акаунта ORVEX, другий фактор" : "Увійди до свого акаунта ORVEX"}>
      {challengeToken ? (
        <form className="form-stack" onSubmit={verifyTwoFactor}>
          <label>Код підтвердження<input value={twoFactorCode} onChange={(event) => setTwoFactorCode(event.target.value)} autoComplete="one-time-code" inputMode="numeric" maxLength={64} required /></label>
          <NoticeView notice={notice} />
          <button className="primary-button" type="submit" disabled={busy || !twoFactorCode.trim()}>{busy ? "Перевіряємо…" : "Підтвердити вхід"}</button>
          <button className="text-button" type="button" onClick={() => { setChallengeToken(""); setTwoFactorCode(""); setNotice(null); }}>Повернутися до входу</button>
        </form>
      ) : (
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
      )}
      {!challengeToken && socialProviders.length > 0 && <div className="social-auth">
        <div className="social-auth-divider">Або увійди через</div>
        {socialProviders.map((provider) => <a className="social-auth-button" key={provider} href={`${API_BASE}/api/v1/auth/oauth/${provider}/start`}>
          {provider === "google" ? "Google" : provider === "discord" ? "Discord" : "Telegram"}
        </a>)}
      </div>}
      {!challengeToken && <a className="text-link" href="/auth/forgot-password">Забув пароль?</a>}
      {!challengeToken && <div className="auth-switch">Ще немає акаунта? <a href="/auth/register">Зареєструватися</a></div>}
    </AuthCard>
  );
}


function OAuthCallback({ onLogin }: { onLogin: (session: SessionData) => void }) {
  const [accounts, setAccounts] = useState<AccountChoice[]>([]);
  const [accountId, setAccountId] = useState("");
  const [challengeToken, setChallengeToken] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>({ kind: "info", message: "Завершуємо захищений вхід…" });

  async function exchange(selectedAccount?: string) {
    setBusy(true);
    setNotice(null);
    try {
      const result = await apiRequest<LoginResult>("/oauth/exchange", selectedAccount ? { account_id: selectedAccount } : {});
      if (isAccountSelection(result)) {
        setAccounts(result.accounts);
        setAccountId(result.accounts[0]?.id ?? "");
        setNotice({ kind: "info", message: "Обери акаунт ORVEX для входу." });
      } else if (isTwoFactorRequired(result)) {
        setChallengeToken(result.challenge_token);
        setNotice({ kind: "info", message: "Введи код другого фактора." });
      } else {
        onLogin({ ...result, expiresAt: Date.now() + result.expires_in * 1000 });
      }
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завершити вхід." });
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    void exchange();
  }, []);

  async function verifyTwoFactor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      const result = await apiRequest<TokenResponse>("/2fa/verify", {
        challenge_token: challengeToken,
        code: code.trim(),
      });
      onLogin({ ...result, expiresAt: Date.now() + result.expires_in * 1000 });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Код не прийнято." });
    } finally {
      setBusy(false);
    }
  }

  return <AuthCard title="Вхід через провайдера" subtitle="Підтвердження облікового запису ORVEX">
    {accounts.length > 0 && !challengeToken && <form className="form-stack" onSubmit={(event) => { event.preventDefault(); void exchange(accountId); }}>
      <label>Акаунт
        <select value={accountId} onChange={(event) => setAccountId(event.target.value)} required>
          {accounts.map((account) => <option key={account.id} value={account.id}>{account.name}</option>)}
        </select>
      </label>
      <button className="primary-button" type="submit" disabled={busy || !accountId}>Продовжити</button>
    </form>}
    {challengeToken && <form className="form-stack" onSubmit={verifyTwoFactor}>
      <label>Код або резервний код<input value={code} onChange={(event) => setCode(event.target.value)} autoComplete="one-time-code" maxLength={64} required /></label>
      <button className="primary-button" type="submit" disabled={busy || !code.trim()}>Підтвердити</button>
    </form>}
    <NoticeView notice={notice} />
    {notice?.kind === "error" && <a className="primary-link" href="/auth/login">Повернутися до входу <span>→</span></a>}
  </AuthCard>;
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

type ProfileData = {
  user_id: string;
  email: string;
  display_name: string;
  avatar_key: string;
  locale: "uk" | "en" | "ru";
  theme: "dark" | "light" | "system";
  email_verified_at: string | null;
  created_at: string;
};
type MemberData = {
  user_id: string;
  email: string;
  display_name: string;
  status: string;
  joined_at: string;
  roles: string[];
};
type RoleData = { id: string; name: string; is_owner: boolean; permissions: string[] };
type PermissionData = { key: string; description: string };
type InvitationData = {
  id: string;
  email: string;
  role_name: string | null;
  created_at: string;
  expires_at: string;
};
type MemberAuditEvent = {
  id: string;
  actor_user_id: string;
  actor_display_name: string;
  target_user_id: string;
  target_display_name: string;
  action: "member.suspended" | "member.reactivated" | "member.removed";
  reason: string;
  created_at: string;
};
type AccountAuditEvent = {
  id: string;
  actor_display_name: string;
  action: string;
  target_type: string;
  target_id: string | null;
  details: Record<string, unknown>;
  created_at: string;
};
type ActiveSessionData = {
  id: string;
  user_agent: string | null;
  created_at: string;
  expires_at: string;
  last_seen_at: string;
  is_current: boolean;
};
type SocialIdentityData = { provider: string; linked_at: string };
type ServerStatusData = {
  online_players?: number;
  max_players?: number;
  tps?: number | null;
  mspt?: number | null;
  memory_used_bytes?: number | null;
  memory_max_bytes?: number | null;
  uptime_seconds?: number | null;
};
type ServerData = {
  id: string;
  name: string;
  connection_state: "offline" | "reconnecting" | "online" | "error" | "stale";
  created_at: string;
  last_seen_at: string | null;
  agent_version: string | null;
  paper_version: string | null;
  minecraft_version: string | null;
  java_version: string | null;
  protocol_version: number | null;
  capabilities: string[] | null;
  current_status: ServerStatusData | null;
};
type PairingInfo = { server_id: string; token: string; expires_at: string };
type ServerCommandData = {
  id: string;
  command: string;
  status: "queued" | "sent" | "running" | "succeeded" | "failed" | "expired" | "unknown";
  result_message: string | null;
  result_output: string | null;
  output_truncated: boolean;
  created_at: string;
  dispatched_at: string | null;
  started_at: string | null;
  completed_at: string | null;
  expires_at: string;
};
type ServerLogData = {
  id: number;
  event_id: string;
  occurred_at: string;
  level: "INFO" | "WARN" | "ERROR" | "DEBUG";
  logger: string;
  message: string;
};
type ServerPlayerData = {
  player_uuid: string;
  username: string;
  first_seen_at: string;
  last_seen_at: string;
  online: boolean;
};
type ModerationActionData = {
  id: string;
  player_uuid: string;
  action: "kick" | "ban" | "unban";
  reason: string | null;
  expires_at: string | null;
  status: "queued" | "sent" | "running" | "succeeded" | "failed" | "expired" | "unknown";
  result_code: string | null;
  result_message: string | null;
  delivery_attempts: number;
  created_at: string;
  delivery_expires_at: string;
  dispatched_at: string | null;
  started_at: string | null;
  completed_at: string | null;
};
type CreatedServerData = {
  id: string;
  name: string;
  connection_state: string;
  pairing_token: string;
  pairing_expires_at: string;
};


function formatBytes(value: number): string {
  if (!Number.isFinite(value) || value < 0) return "Немає даних";
  const units = ["Б", "КіБ", "МіБ", "ГіБ"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit++;
  }
  return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function formatUptime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "Немає даних";
  const total = Math.floor(seconds);
  const days = Math.floor(total / 86_400);
  const hours = Math.floor((total % 86_400) / 3_600);
  const minutes = Math.floor((total % 3_600) / 60);
  return days > 0 ? `${days} дн. ${hours} год.` : hours > 0 ? `${hours} год. ${minutes} хв.` : `${minutes} хв.`;
}

function ServerHistoryPanel({ serverId, session, locale }: { serverId: string; session: SessionData; locale: "uk" | "en" | "ru" }) {
  const [range, setRange] = useState<"24h" | "7d">("24h");
  const [metric, setMetric] = useState<HistoryMetric>("tps");
  const [points, setPoints] = useState<MetricHistoryPoint[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => startPolling<MetricHistoryPoint[]>({
    intervalMs: 60_000,
    fetchSnapshot: () => protectedRequest<MetricHistoryPoint[]>(
      `/api/v1/servers/${serverId}/metrics?range=${range}`,
      session,
    ),
    onSnapshot: (snapshot) => {
      setPoints(snapshot);
      setError(null);
    },
    onError: (reason) => setError(reason instanceof Error ? reason.message : "Не вдалося завантажити історію метрик."),
  }), [serverId, session.access_token, range]);

  const chart = buildMetricChart(points, metric);
  const latestLabel = chart.latest === null
    ? "Немає даних"
    : metric === "tps"
      ? `${chart.latest.toFixed(1)} TPS`
      : metric === "mspt"
        ? `${chart.latest.toFixed(1)} ms`
        : `${chart.latest.toFixed(1)}% RAM`;
  const metricLabel = metric === "tps" ? "TPS" : metric === "mspt" ? "MSPT" : "RAM";

  return (
    <section className="metric-history" aria-label="Історія метрик">
      <div className="metric-history-heading">
        <div><h4>Історія показників</h4><span>{points.length} часових інтервалів · оновлення щохвилини</span></div>
        <div className="metric-history-controls">
          <select aria-label="Період історії" value={range} onChange={(event) => setRange(event.target.value as "24h" | "7d")}>
            <option value="24h">24 години</option>
            <option value="7d">7 днів</option>
          </select>
          <select aria-label="Показник на графіку" value={metric} onChange={(event) => setMetric(event.target.value as HistoryMetric)}>
            <option value="tps">TPS</option>
            <option value="mspt">MSPT</option>
            <option value="memory">RAM</option>
          </select>
        </div>
      </div>
      {error && <div className="field-hint">{error}</div>}
      {points.length === 0 ? (
        <div className="metric-history-empty">Історія з'явиться після отримання нових показників від Paper-плагіна.</div>
      ) : (
        <>
          <div className="metric-history-current"><strong>{latestLabel}</strong><span>{metricLabel} · середнє за інтервал</span></div>
          <svg className="metric-history-chart" viewBox="0 0 720 180" role="img" aria-label={`Графік ${metricLabel} за ${range === "24h" ? "24 години" : "7 днів"}`}>
            <line x1="0" y1="179" x2="720" y2="179" className="chart-axis" />
            <line x1="0" y1="90" x2="720" y2="90" className="chart-gridline" />
            {chart.coordinates && <polyline points={chart.coordinates} className="chart-series" />}
          </svg>
          <div className="metric-history-axis"><span>{new Date(points[0].bucket).toLocaleString(locale)}</span><span>{new Date(points[points.length - 1].bucket).toLocaleString(locale)}</span></div>
        </>
      )}
    </section>
  );
}

function ServerCommandPanel({ serverId, session, online }: { serverId: string; session: SessionData; online: boolean }) {
  const [command, setCommand] = useState("");
  const [commands, setCommands] = useState<ServerCommandData[]>([]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  useEffect(() => startPolling<ServerCommandData[]>({
    intervalMs: 2_000,
    fetchSnapshot: () => protectedRequest<ServerCommandData[]>(`/api/v1/servers/${serverId}/commands`, session),
    onSnapshot: setCommands,
    onError: (error) => setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завантажити історію команд." }),
  }), [serverId, session.access_token]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = command.trim().replace(/^\/+/, "");
    if (!value || !online || busy) return;
    setBusy(true);
    setNotice(null);
    try {
      const created = await protectedRequest<ServerCommandData>(
        `/api/v1/servers/${serverId}/commands`,
        session,
        "POST",
        { command: value },
      );
      setCommands((current) => [created, ...current.filter((item) => item.id !== created.id)].slice(0, 50));
      setCommand("");
      setNotice({ kind: "success", message: "Команду додано до черги." });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося відправити команду." });
    } finally {
      setBusy(false);
    }
  }

  const statusLabels: Record<ServerCommandData["status"], string> = {
    queued: "У черзі",
    sent: "Відправлено",
    running: "Виконується",
    succeeded: "Виконано",
    failed: "Помилка",
    expired: "Час вичерпано",
    unknown: "Результат невідомий",
  };

  return (
    <section className="server-command-panel">
      <div className="section-heading"><h4>Команди сервера</h4><span>Останні 50 команд</span></div>
      <form className="server-command-form" onSubmit={submit}>
        <input
          aria-label="Команда Minecraft"
          value={command}
          onChange={(event) => setCommand(event.target.value)}
          maxLength={256}
          placeholder="say Привіт гравцям"
          disabled={!online || busy}
        />
        <button className="primary-button" type="submit" disabled={!online || busy || !command.trim()}>
          {busy ? "Надсилаємо…" : "Виконати"}
        </button>
      </form>
      {!online && <div className="field-hint">Команди доступні, коли Paper-плагін підключений.</div>}
      <NoticeView notice={notice} />
      {commands.length > 0 ? (
        <div className="server-command-list">
          {commands.slice(0, 8).map((item) => (
            <div className="server-command-row" key={item.id}>
              <div className="command-main"><code>{item.command}</code>{item.result_message && <small>{item.result_message}</small>}
                {item.result_output && <details className="command-output"><summary>Вивід команди</summary><pre>{item.result_output}</pre>{item.output_truncated && <small>Вивід обрізано через ліміт 8 КіБ або 100 рядків.</small>}</details>}</div>
              <span className={`command-state command-${item.status}`}>{statusLabels[item.status]}</span>
            </div>
          ))}
        </div>
      ) : <div className="field-hint">Історія команд поки порожня.</div>}
    </section>
  );
}

function ServerModerationPanel({ server, session, online, canModerate, canReadHistory }: {
  server: ServerData;
  session: SessionData;
  online: boolean;
  canModerate: boolean;
  canReadHistory: boolean;
}) {
  const [action, setAction] = useState<"kick" | "ban" | "unban">("kick");
  const [playerUuid, setPlayerUuid] = useState("");
  const [reason, setReason] = useState("");
  const [expiresAt, setExpiresAt] = useState("");
  const [history, setHistory] = useState<ModerationActionData[]>([]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  useEffect(() => {
    if (!canReadHistory) return;
    return startPolling<ModerationActionData[]>({
      intervalMs: 2_000,
      fetchSnapshot: () => protectedRequest<ModerationActionData[]>(
        `/api/v1/servers/${server.id}/moderation-actions?limit=50`,
        session,
      ),
      onSnapshot: setHistory,
      onError: (error) => setNotice({
        kind: "error",
        message: error instanceof Error ? error.message : "Не вдалося завантажити історію модерації.",
      }),
    });
  }, [server.id, session.access_token, canReadHistory]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const uuid = playerUuid.trim();
    const normalizedReason = reason.trim();
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(uuid)) {
      setNotice({ kind: "error", message: "Введи коректний UUID гравця." });
      return;
    }
    if (action !== "unban" && !normalizedReason) {
      setNotice({ kind: "error", message: "Для kick і ban потрібна причина." });
      return;
    }
    if (normalizedReason.length > 256 || /[\u0000-\u001f\u007f]/.test(normalizedReason)) {
      setNotice({ kind: "error", message: "Причина має містити до 256 символів без керувальних символів." });
      return;
    }
    if (expiresAt && action !== "ban") {
      setNotice({ kind: "error", message: "Строк дії задається лише для ban." });
      return;
    }
    const expiry = expiresAt ? new Date(expiresAt) : null;
    if (expiry && (!Number.isFinite(expiry.getTime()) || expiry.getTime() <= Date.now()
        || expiry.getTime() > Date.now() + 3650 * 24 * 60 * 60 * 1000)) {
      setNotice({ kind: "error", message: "Дата завершення має бути в майбутньому, не далі ніж через 10 років." });
      return;
    }

    const actionLabel = action === "kick" ? "відключити гравця" : action === "ban" ? "заблокувати гравця" : "зняти блокування";
    const confirmation = [
      `Сервер: ${server.name}`,
      `Дія: ${actionLabel}`,
      `UUID: ${uuid}`,
      normalizedReason ? `Причина: ${normalizedReason}` : null,
      expiry ? `До: ${expiry.toLocaleString()}` : action === "ban" ? "Строк: назавжди" : null,
    ].filter(Boolean).join("\n");
    if (!window.confirm(`Підтверди дію модерації.\n\n${confirmation}`)) return;

    setBusy(true);
    setNotice(null);
    try {
      const created = await protectedRequest<ModerationActionData>(
        `/api/v1/servers/${server.id}/moderation-actions`,
        session,
        "POST",
        {
          action,
          player_uuid: uuid,
          ...(normalizedReason ? { reason: normalizedReason } : {}),
          ...(expiry ? { expires_at: expiry.toISOString() } : {}),
        },
      );
      setHistory((current) => [created, ...current.filter((item) => item.id !== created.id)].slice(0, 50));
      setPlayerUuid("");
      setReason("");
      setExpiresAt("");
      setNotice({ kind: "success", message: "Дію модерації додано до черги." });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося створити дію модерації." });
    } finally {
      setBusy(false);
    }
  }

  const statusLabels: Record<ModerationActionData["status"], string> = {
    queued: "У черзі",
    sent: "Відправлено",
    running: "Виконується",
    succeeded: "Виконано",
    failed: "Помилка",
    expired: "Прострочено",
    unknown: "Результат невідомий",
  };
  const actionLabels: Record<ModerationActionData["action"], string> = {
    kick: "Kick",
    ban: "Ban",
    unban: "Unban",
  };

  return (
    <section className="server-moderation-panel">
      <div className="section-heading">
        <h4>Модерація гравців</h4>
        <span>{canReadHistory ? "Історія останніх 50 дій" : "Керування доступне за дозволом"}</span>
      </div>
      {canModerate && (
        <form className="server-moderation-form" onSubmit={submit}>
          <label>Дія
            <select
              value={action}
              onChange={(event) => {
                const nextAction = event.target.value as "kick" | "ban" | "unban";
                setAction(nextAction);
                if (nextAction !== "ban") setExpiresAt("");
              }}
              disabled={!online || busy}
            >
              <option value="kick">Kick, відключити онлайн-гравця</option>
              <option value="ban">Ban, заблокувати за UUID</option>
              <option value="unban">Unban, зняти блокування</option>
            </select>
          </label>
          <label>UUID гравця
            <input value={playerUuid} onChange={(event) => setPlayerUuid(event.target.value)} maxLength={36} placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" disabled={!online || busy} required />
          </label>
          <label>Причина {action === "unban" ? "(необов'язково)" : ""}
            <input value={reason} onChange={(event) => setReason(event.target.value)} maxLength={256} placeholder="Причина дії модерації" disabled={!online || busy} required={action !== "unban"} />
          </label>
          {action === "ban" && (
            <label>Завершення блокування (необов'язково)
              <input type="datetime-local" value={expiresAt} onChange={(event) => setExpiresAt(event.target.value)} disabled={!online || busy} />
            </label>
          )}
          <button className="primary-button" type="submit" disabled={!online || busy || !playerUuid.trim()}>
            {busy ? "Надсилаємо…" : "Підтвердити дію"}
          </button>
        </form>
      )}
      {!online && <div className="field-hint">Модерація доступна, коли Paper-плагін підключений.</div>}
      <NoticeView notice={notice} />
      {canReadHistory && (history.length > 0 ? (
        <div className="server-moderation-list">
          {history.slice(0, 12).map((item) => (
            <div className="server-moderation-row" key={item.id}>
              <div>
                <strong>{actionLabels[item.action]} · {item.player_uuid}</strong>
                {item.reason && <small>Причина: {item.reason}</small>}
                {item.result_message && <small>{item.result_message}</small>}
                <time>{new Date(item.created_at).toLocaleString()}</time>
              </div>
              <span className={`command-state command-${item.status}`}>{statusLabels[item.status]}</span>
            </div>
          ))}
        </div>
      ) : <div className="field-hint">Історія модерації поки порожня.</div>)}
    </section>
  );
}

function ServerLogsPanel({ serverId, session }: { serverId: string; session: SessionData }) {
  const [logs, setLogs] = useState<ServerLogData[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => startPolling<ServerLogData[]>({
    intervalMs: 2_000,
    fetchSnapshot: () => protectedRequest<ServerLogData[]>(`/api/v1/servers/${serverId}/logs?limit=100`, session),
    onSnapshot: setLogs,
    onError: (pollError) => setError(pollError instanceof Error ? pollError.message : "Не вдалося завантажити логи сервера."),
  }), [serverId, session.access_token]);

  return (
    <section className="server-logs-panel">
      <div className="section-heading"><h4>Логи сервера</h4><span>Останні 100 рядків · оновлення кожні 2 с</span></div>
      {error && <div className="field-hint">{error}</div>}
      {logs.length > 0 ? (
        <div className="server-log-list" aria-live="polite">
          {[...logs].reverse().map((entry) => (
            <div className="server-log-row" key={entry.event_id}>
              <time>{new Date(entry.occurred_at).toLocaleTimeString()}</time>
              <span className={`server-log-level log-${entry.level.toLowerCase()}`}>{entry.level}</span>
              <code>{entry.logger}</code>
              <span className="server-log-message">{entry.message}</span>
            </div>
          ))}
        </div>
      ) : (
        <div className="field-hint">Очікуємо повідомлення від Paper-плагіна.</div>
      )}
    </section>
  );
}

function ServerPlayersPanel({ server, session }: { server: ServerData; session: SessionData }) {
  const [players, setPlayers] = useState<ServerPlayerData[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => startPolling<ServerPlayerData[]>({
    intervalMs: 5_000,
    fetchSnapshot: () => protectedRequest<ServerPlayerData[]>(`/api/v1/servers/${server.id}/players`, session),
    onSnapshot: (snapshot) => {
      setPlayers(snapshot);
      setLoading(false);
      setError(null);
    },
    onError: (pollError) => {
      setLoading(false);
      setError(pollError instanceof Error ? pollError.message : "Не вдалося завантажити список гравців.");
    },
  }), [server.id, session.access_token]);

  const serverOnline = server.connection_state === "online"
    && server.last_seen_at !== null
    && Date.now() - new Date(server.last_seen_at).getTime() <= 45_000;

  return (
    <section className="server-players-panel">
      <div className="section-heading">
        <h4>Гравці онлайн</h4>
        <span>{serverOnline ? `${players.length} зараз` : "Сервер офлайн"}</span>
      </div>
      {!serverOnline ? (
        <div className="field-hint">Сервер не підключений. Список гравців недоступний.</div>
      ) : loading ? (
        <div className="field-hint">Завантажуємо список гравців…</div>
      ) : (
        <>
          {error && <div className="field-hint">Не вдалося оновити список: {error}. Показано останні отримані дані.</div>}
          {players.length === 0 ? (
            <div className="field-hint">Зараз на сервері немає гравців.</div>
          ) : (
            <div className="server-player-list">
              <div className="server-player-row server-player-header">
                <span>Гравець</span><span>UUID</span><span>Статус</span>
              </div>
              {players.map((player) => (
                <div className="server-player-row" key={player.player_uuid}>
                  <strong>{player.username}</strong>
                  <code>{player.player_uuid}</code>
                  <span className="player-online-state">{player.online ? "Онлайн" : "Офлайн"}</span>
                </div>
              ))}
            </div>
          )}
        </>
      )}
      <div className="field-hint">Оновлення кожні 5 секунд. ORVEX не збирає IP, чат або інвентар гравців.</div>
    </section>
  );
}

function MonitoringView({ servers, locale, refreshError, session, canExecuteCommands, canReadLogs, canReadPlayers, canModeratePlayers, canReadModeration }: { servers: ServerData[]; locale: "uk" | "en" | "ru"; refreshError: string | null; session: SessionData; canExecuteCommands: boolean; canReadLogs: boolean; canReadPlayers: boolean; canModeratePlayers: boolean; canReadModeration: boolean }) {
  const onlineCount = servers.filter((server) => server.connection_state === "online").length;
  const offlineCount = servers.length - onlineCount;

  return (
    <section className="monitoring-view">
      <div className="monitoring-summary">
        <div className="monitor-summary-card"><span>Усього серверів</span><strong>{servers.length}</strong></div>
        <div className="monitor-summary-card"><span>Онлайн</span><strong className="metric-good">{onlineCount}</strong></div>
        <div className="monitor-summary-card"><span>Не онлайн</span><strong>{offlineCount}</strong></div>
      </div>
      {refreshError && <div className="notice notice-error" role="status">Не вдалося оновити показники: {refreshError}</div>}
      <div className="field-hint">Дані оновлюються автоматично кожні 10 секунд. TPS і MSPT надходять від Paper-плагіна.</div>
      {servers.length === 0 ? (
        <div className="monitor-empty">Підключених серверів поки немає. Створи сервер у Dashboard і підключи Paper-плагін.</div>
      ) : (
        <div className="monitor-server-list">
          {servers.map((server) => {
            const status = server.current_status;
            const memoryPercent = memoryUsagePercent(status?.memory_used_bytes, status?.memory_max_bytes);
            const tpsHealth = classifyTps(status?.tps);
            const msptHealth = classifyMspt(status?.mspt);
            return (
              <article className="monitor-server-card" key={server.id}>
                <div className="monitor-server-heading">
                  <div><h3>{server.name}</h3><span className="monitor-server-version">{server.paper_version ?? "Paper: очікує підключення"} · {server.minecraft_version ?? "Minecraft: немає даних"}</span></div>
                  <span className={`server-state state-${server.connection_state}`}>{server.connection_state}</span>
                </div>
                <div className="monitor-metric-grid">
                  <div className="monitor-metric" data-health={tpsHealth}>
                    <span>TPS</span>
                    <strong>{status?.tps == null ? "Немає даних" : status.tps.toFixed(1)}</strong>
                    <small>{tpsHealth === "healthy" ? "Норма" : tpsHealth === "warning" ? "Знижено" : tpsHealth === "critical" ? "Критично" : "Очікуємо дані"}</small>
                  </div>
                  <div className="monitor-metric" data-health={msptHealth}>
                    <span>MSPT</span>
                    <strong>{status?.mspt == null ? "Немає даних" : `${status.mspt.toFixed(1)} ms`}</strong>
                    <small>{msptHealth === "healthy" ? "Норма" : msptHealth === "warning" ? "Підвищено" : msptHealth === "critical" ? "Високе навантаження" : "Очікуємо дані"}</small>
                  </div>
                  <div className="monitor-metric">
                    <span>Гравці</span>
                    <strong>{status ? `${status.online_players ?? 0}/${status.max_players ?? 0}` : "Немає даних"}</strong>
                    <small>Онлайн зараз</small>
                  </div>
                  <div className="monitor-metric">
                    <span>Пам'ять JVM</span>
                    <strong>{status?.memory_used_bytes == null || status.memory_max_bytes == null ? "Немає даних" : `${formatBytes(status.memory_used_bytes)} / ${formatBytes(status.memory_max_bytes)}`}</strong>
                    {memoryPercent !== null && <div className="monitor-memory-track" role="meter" aria-label="Використання пам'яті JVM" aria-valuemin={0} aria-valuemax={100} aria-valuenow={memoryPercent}><span style={{ width: `${memoryPercent}%` }} /></div>}
                    <small>{memoryPercent === null ? "Очікуємо дані" : `${memoryPercent}% використано`}</small>
                  </div>
                </div>
                <ServerHistoryPanel serverId={server.id} session={session} locale={locale} />
                {canReadPlayers && <ServerPlayersPanel server={server} session={session} />}
                {(canModeratePlayers || canReadModeration) && (
                  <ServerModerationPanel
                    server={server}
                    session={session}
                    online={server.connection_state === "online"}
                    canModerate={canModeratePlayers}
                    canReadHistory={canReadModeration}
                  />
                )}
                {canReadLogs && <ServerLogsPanel serverId={server.id} session={session} />}
                {canExecuteCommands && <ServerCommandPanel serverId={server.id} session={session} online={server.connection_state === "online"} />}
                <div className="monitor-server-footer">
                  <span>Uptime: {status?.uptime_seconds == null ? "Немає даних" : formatUptime(status.uptime_seconds)}</span>
                  <span>Останнє оновлення: {server.last_seen_at ? new Date(server.last_seen_at).toLocaleString(locale) : "Ще не було"}</span>
                </div>
                {!status && <div className="monitor-no-data">Плагін ще не передав показники сервера.</div>}
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}

function DashboardHome({ session, onLogout, onSessionUpdate }: { session: SessionData; onLogout: () => void; onSessionUpdate: (session: SessionData) => void }) {
  const [profile, setProfile] = useState<ProfileData | null>(null);
  const [servers, setServers] = useState<ServerData[]>([]);
  const [serversRefreshError, setServersRefreshError] = useState<string | null>(null);
  const [newServerName, setNewServerName] = useState("");
  const [pairingInfo, setPairingInfo] = useState<PairingInfo | null>(null);
  const [members, setMembers] = useState<MemberData[]>([]);
  const [roles, setRoles] = useState<RoleData[]>([]);
  const [permissionCatalog, setPermissionCatalog] = useState<PermissionData[]>([]);
  const [editingRoleId, setEditingRoleId] = useState<string | null>(null);
  const [selectedPermissions, setSelectedPermissions] = useState<string[]>([]);
  const [invitations, setInvitations] = useState<InvitationData[]>([]);
  const [memberAudit, setMemberAudit] = useState<MemberAuditEvent[]>([]);
  const [auditHasMore, setAuditHasMore] = useState(false);
  const [auditBusy, setAuditBusy] = useState(false);
  const [accountAudit, setAccountAudit] = useState<AccountAuditEvent[]>([]);
  const [accountAuditHasMore, setAccountAuditHasMore] = useState(false);
  const [accountAuditBusy, setAccountAuditBusy] = useState(false);
  const [sessions, setSessions] = useState<ActiveSessionData[]>([]);
  const [twoFactorEnabled, setTwoFactorEnabled] = useState(false);
  const [linkedSocialProviders, setLinkedSocialProviders] = useState<SocialIdentityData[]>([]);
  const [availableSocialProviders, setAvailableSocialProviders] = useState<string[]>([]);
  const [twoFactorSetup, setTwoFactorSetup] = useState<{ secret: string; otpauth_url: string } | null>(null);
  const [twoFactorRecoveryCodes, setTwoFactorRecoveryCodes] = useState<string[]>([]);
  const [twoFactorPassword, setTwoFactorPassword] = useState("");
  const [twoFactorCode, setTwoFactorCode] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [avatarKey, setAvatarKey] = useState("emerald");
  const [locale, setLocale] = useState<"uk" | "en" | "ru">("uk");
  const [theme, setTheme] = useState<"dark" | "light" | "system">("system");
  const [newEmail, setNewEmail] = useState("");
  const [emailChangePassword, setEmailChangePassword] = useState("");
  const [inviteEmail, setInviteEmail] = useState("");
  const [inviteRole, setInviteRole] = useState("");
  const [newRoleName, setNewRoleName] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const canReadMembers = session.permissions.includes("users.read");
  const canManageUsers = session.permissions.includes("users.manage");
  const canAssignRoles = canAssignMemberRoles(session.permissions);
  const canReadRoles = session.permissions.includes("roles.read");
  const canManageRoles = session.permissions.includes("roles.manage");
  const canReadAudit = session.permissions.includes("audit.read");
  const canReadSessions = session.permissions.includes("sessions.read");
  const canReadServers = session.permissions.includes("servers.read");
  const canReadProfile = session.permissions.includes("account.read");
  const canManageServers = session.permissions.includes("servers.manage");
  const canManageSessions = session.permissions.includes("sessions.manage");

  useEffect(() => {
    const linkedProvider = new URLSearchParams(window.location.search).get("social_linked");
    if (linkedProvider) {
      setNotice({ kind: "success", message: `${linkedProvider} підключено до акаунта.` });
    } else if (new URLSearchParams(window.location.search).has("social_link_error")) {
      setNotice({ kind: "error", message: "Не вдалося підключити провайдера. Перевір, чи він не прив'язаний до іншого ORVEX акаунта." });
    }
  }, []);

  useEffect(() => {
    let active = true;
    const delay = Math.max(session.expiresAt - Date.now() - 60_000, 0);
    const timer = window.setTimeout(async () => {
      try {
        const rotated = await refreshSession();
        if (active) onSessionUpdate({ ...rotated, expiresAt: Date.now() + rotated.expires_in * 1000 });
      } catch {
        if (active) onLogout();
      }
    }, delay);
    return () => { active = false; window.clearTimeout(timer); };
  }, [session.expiresAt, onSessionUpdate]);

  async function loadAccount() {
    const results = await Promise.all([
      canReadProfile
        ? loadOptionalResource(protectedRequest<ProfileData>("/api/v1/account/profile", session))
        : Promise.resolve(null),
      canReadMembers ? protectedRequest<MemberData[]>("/api/v1/account/members", session) : Promise.resolve([]),
      canReadRoles ? protectedRequest<RoleData[]>("/api/v1/account/roles", session) : Promise.resolve([]),
      canManageUsers ? protectedRequest<InvitationData[]>("/api/v1/account/invitations", session) : Promise.resolve([]),
      canReadRoles ? protectedRequest<PermissionData[]>("/api/v1/account/permissions", session) : Promise.resolve([]),
      canReadAudit ? protectedRequest<MemberAuditEvent[]>("/api/v1/account/audit/member-events?limit=50", session) : Promise.resolve([]),
      canReadAudit ? protectedRequest<AccountAuditEvent[]>("/api/v1/account/audit/events?limit=50", session) : Promise.resolve([]),
      canReadSessions ? protectedRequest<ActiveSessionData[]>("/api/v1/account/sessions", session) : Promise.resolve([]),
      protectedRequest<{ enabled: boolean }>("/api/v1/account/2fa/status", session),
      protectedRequest<SocialIdentityData[]>("/api/v1/account/auth-providers", session),
      fetchAvailableSocialProviders(),
      canReadServers ? protectedRequest<ServerData[]>("/api/v1/servers", session) : Promise.resolve([]),
    ]);
    setProfile(results[0]);
    if (results[0]) {
      setDisplayName(results[0].display_name);
      setAvatarKey(results[0].avatar_key);
      setLocale(results[0].locale);
      setTheme(results[0].theme);
      document.documentElement.lang = results[0].locale;
      document.documentElement.dataset.theme = results[0].theme;
    }
    setMembers(results[1]);
    setRoles(results[2]);
    setInvitations(results[3]);
    setPermissionCatalog(results[4]);
    setMemberAudit(results[5]);
    setAuditHasMore(results[5].length === 50);
    setAccountAudit(results[6]);
    setAccountAuditHasMore(results[6].length === 50);
    setSessions(results[7]);
    setTwoFactorEnabled(results[8].enabled);
    setLinkedSocialProviders(results[9]);
    setAvailableSocialProviders(results[10]);
    setServers(results[11]);
  }

  useEffect(() => {
    setDocumentLocale(locale);
  }, [locale]);

  useEffect(() => {
    let active = true;
    loadAccount().catch((error: unknown) => {
      if (active) setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завантажити дані акаунта." });
    });
    return () => { active = false; };
  }, [session.access_token]);

  useEffect(() => {
    if (!canReadServers) return;
    return startPolling<ServerData[]>({
      intervalMs: 10_000,
      fetchSnapshot: () => protectedRequest<ServerData[]>("/api/v1/servers", session),
      onSnapshot: (updated) => {
        setServers(updated);
        setServersRefreshError(null);
      },
      onError: (error) => {
        setServersRefreshError(error instanceof Error ? error.message : "Не вдалося оновити стан серверів.");
      },
    });
  }, [session.access_token, canReadServers]);

  async function runAction(action: () => Promise<void>, successMessage: string) {
    setBusy(true);
    setNotice(null);
    try {
      await action();
      await loadAccount();
      setNotice({ kind: "success", message: successMessage });
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Операцію не виконано." });
    } finally {
      setBusy(false);
    }
  }

  async function createServer(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      const created = await protectedRequest<CreatedServerData>(
        "/api/v1/servers",
        session,
        "POST",
        { name: newServerName },
      );
      setPairingInfo({
        server_id: created.id,
        token: created.pairing_token,
        expires_at: created.pairing_expires_at,
      });
      setNewServerName("");
    }, "Сервер створено. Токен підключення готовий.");
  }

  async function generatePairingToken(server: ServerData) {
    await runAction(async () => {
      const result = await protectedRequest<{ pairing_token: string; expires_at: string }>(
        `/api/v1/servers/${server.id}/pairing-token`,
        session,
        "POST",
        {},
      );
      setPairingInfo({
        server_id: server.id,
        token: result.pairing_token,
        expires_at: result.expires_at,
      });
    }, "Новий токен підключення створено.");
  }

  async function disconnectServer(server: ServerData) {
    if (!window.confirm(`Відкликати доступ ORVEX для сервера «${server.name}»? Плагін втратить доступ до API.`)) return;
    await runAction(async () => {
      await protectedRequest(
        `/api/v1/servers/${server.id}/agent-credential`,
        session,
        "DELETE",
      );
      if (pairingInfo?.server_id === server.id) setPairingInfo(null);
    }, "Доступ сервера відкликано.");
  }

  async function copyPairingToken() {
    if (!pairingInfo) return;
    try {
      await navigator.clipboard.writeText(pairingInfo.token);
      setNotice({ kind: "success", message: "Токен скопійовано." });
    } catch {
      setNotice({ kind: "error", message: "Не вдалося скопіювати токен. Скопіюй його вручну." });
    }
  }

  async function saveProfile(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      const updated = await protectedRequest<ProfileData>("/api/v1/account/profile", session, "PUT", {
        display_name: displayName,
        avatar_key: avatarKey,
        locale,
        theme,
      });
      setProfile(updated);
      document.documentElement.lang = updated.locale;
      document.documentElement.dataset.theme = updated.theme;
    }, "Профіль оновлено.");
  }

  async function requestEmailChange(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      await protectedRequest(
        "/api/v1/account/email-change/request",
        session,
        "POST",
        { new_email: newEmail, current_password: emailChangePassword },
      );
      setNewEmail("");
      setEmailChangePassword("");
    }, "Запит на зміну email прийнято. Поточна адреса діє до підтвердження нової.");
  }

  async function inviteMember(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      await protectedRequest("/api/v1/account/invitations", session, "POST", {
        email: inviteEmail,
        role_id: inviteRole || null,
      });
      setInviteEmail("");
      setInviteRole("");
    }, "Запрошення створено. Лист надійде після обробки поштовим worker.");
  }

  async function createRole(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      await protectedRequest("/api/v1/account/roles", session, "POST", { name: newRoleName });
      setNewRoleName("");
    }, "Роль створено. Вона не має дозволів за замовчуванням.");
  }

  function editRolePermissions(role: RoleData) {
    setEditingRoleId(role.id);
    setSelectedPermissions(role.permissions);
  }

  async function saveRolePermissions(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!editingRoleId) return;
    await runAction(async () => {
      await protectedRequest(
        `/api/v1/account/roles/${editingRoleId}/permissions`,
        session,
        "PUT",
        { permissions: selectedPermissions },
      );
      setEditingRoleId(null);
    }, "Дозволи ролі оновлено.");
  }

  async function assignRole(userId: string, roleId: string) {
    if (!roleId) return;
    await runAction(async () => {
      await protectedRequest(`/api/v1/account/members/${userId}/roles/${roleId}`, session, "PUT");
    }, "Роль призначено.");
  }

  async function revokeInvitation(invitationId: string) {
    await runAction(async () => {
      await protectedRequest(`/api/v1/account/invitations/${invitationId}`, session, "DELETE");
    }, "Запрошення відкликано.");
  }

  async function updateMemberStatus(member: MemberData) {
    const nextStatus = member.status === "suspended" ? "active" : "suspended";
    const reason = window.prompt(
      nextStatus === "suspended"
        ? `Причина призупинення доступу для ${member.display_name}:`
        : `Причина відновлення доступу для ${member.display_name}:`,
    );
    if (reason === null) return;
    if (!reason.trim()) {
      setNotice({ kind: "error", message: "Вкажи причину операції." });
      return;
    }
    await runAction(async () => {
      await protectedRequest(
        `/api/v1/account/members/${member.user_id}/status`,
        session,
        "PUT",
        { status: nextStatus, reason: reason.trim() },
      );
    }, nextStatus === "suspended" ? "Доступ учасника призупинено." : "Доступ учасника відновлено.");
  }

  async function removeMember(member: MemberData) {
    if (!window.confirm(`Видалити ${member.display_name} з цього акаунта? Його доступ до інших акаунтів ORVEX не зміниться.`)) return;
    const reason = window.prompt(`Причина видалення учасника ${member.display_name}:`);
    if (reason === null) return;
    if (!reason.trim()) {
      setNotice({ kind: "error", message: "Вкажи причину видалення." });
      return;
    }
    await runAction(async () => {
      await protectedRequest(
        `/api/v1/account/members/${member.user_id}`,
        session,
        "DELETE",
        { reason: reason.trim() },
      );
    }, "Учасника видалено з акаунта.");
  }

  async function loadOlderAudit() {
    const last = memberAudit[memberAudit.length - 1];
    if (!last || auditBusy) return;
    setAuditBusy(true);
    try {
      const older = await protectedRequest<MemberAuditEvent[]>(
        `/api/v1/account/audit/member-events?limit=50&before=${encodeURIComponent(last.created_at)}&before_id=${encodeURIComponent(last.id)}`,
        session,
      );
      setMemberAudit((current) => [...current, ...older]);
      setAuditHasMore(older.length === 50);
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завантажити журнал аудиту." });
    } finally {
      setAuditBusy(false);
    }
  }

  async function loadOlderAccountAudit() {
    const last = accountAudit[accountAudit.length - 1];
    if (!last || accountAuditBusy) return;
    setAccountAuditBusy(true);
    try {
      const older = await protectedRequest<AccountAuditEvent[]>(
        `/api/v1/account/audit/events?limit=50&before=${encodeURIComponent(last.created_at)}&before_id=${encodeURIComponent(last.id)}`,
        session,
      );
      setAccountAudit((current) => [...current, ...older]);
      setAccountAuditHasMore(older.length === 50);
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завантажити журнал ролей і дозволів." });
    } finally {
      setAccountAuditBusy(false);
    }
  }

  async function revokeSession(target: ActiveSessionData) {
    if (target.is_current) return;
    if (!window.confirm("Завершити цю сесію? Наступний захищений запит із цього пристрою буде відхилено.")) return;
    await runAction(async () => {
      await protectedRequest(
        `/api/v1/account/sessions/${target.id}`,
        session,
        "DELETE",
      );
    }, "Сесію завершено.");
  }

  async function startTwoFactor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      const setup = await protectedRequest<{ secret: string; otpauth_url: string }>(
        "/api/v1/account/2fa/enroll",
        session,
        "POST",
        { password: twoFactorPassword },
      );
      setTwoFactorSetup(setup);
      setTwoFactorPassword("");
      setTwoFactorRecoveryCodes([]);
    }, "Налаштування 2FA створено. Додай ключ у застосунок-аутентифікатор.");
  }

  async function confirmTwoFactor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      const result = await protectedRequest<{ recovery_codes: string[] }>(
        "/api/v1/account/2fa/confirm",
        session,
        "POST",
        { code: twoFactorCode.trim() },
      );
      setTwoFactorEnabled(true);
      setTwoFactorSetup(null);
      setTwoFactorCode("");
      setTwoFactorRecoveryCodes(result.recovery_codes);
    }, "Двофакторну автентифікацію ввімкнено. Збережи резервні коди.");
  }

  async function disableTwoFactor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runAction(async () => {
      await protectedRequest(
        "/api/v1/account/2fa/disable",
        session,
        "POST",
        { password: twoFactorPassword, code: twoFactorCode.trim() },
      );
      setTwoFactorEnabled(false);
      setTwoFactorSetup(null);
      setTwoFactorRecoveryCodes([]);
      setTwoFactorPassword("");
      setTwoFactorCode("");
    }, "Двофакторну автентифікацію вимкнено.");
  }


  async function linkSocialProvider(provider: string) {
    setBusy(true);
    setNotice(null);
    try {
      const result = await protectedRequest<{ authorization_url: string }>(
        `/api/v1/account/auth-providers/${provider}/link`,
        session,
        "POST",
        {},
      );
      window.location.assign(result.authorization_url);
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося почати підключення." });
      setBusy(false);
    }
  }

  async function logout() {
    setBusy(true);
    setNotice(null);
    try {
      await apiRequest("/logout");
      onLogout();
    } catch (error) {
      setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося завершити сесію. Перевір підключення та повтори." });
    } finally {
      setBusy(false);
    }
  }

  if (window.location.pathname.replace(/\/$/, "") === "/dashboard/monitoring") {
    return (
      <AuthCard title="Моніторинг серверів" subtitle="Поточні показники підключених Paper-серверів.">
        <MonitoringView
          servers={servers}
          locale={locale}
          refreshError={serversRefreshError}
          session={session}
          canExecuteCommands={session.permissions.includes("commands.execute")}
          canReadLogs={session.permissions.includes("logs.read")}
          canReadPlayers={session.permissions.includes("players.read")}
          canModeratePlayers={session.permissions.includes("players.moderate")}
          canReadModeration={session.permissions.includes("moderation.read")}
        />
        <a className="secondary-link monitor-back-link" href="/dashboard">Назад до Dashboard</a>
      </AuthCard>
    );
  }

  return (
    <AuthCard title={session.account_name} subtitle="Керування профілем і командою акаунта ORVEX.">
      <NoticeView notice={notice} />
      <section className="dashboard-section">
        <div className="section-heading"><h3>Підключені сервери</h3><a className="text-link" href="/dashboard/monitoring">Відкрити моніторинг →</a></div>
        <div className="field-hint" role="status">
          {serversRefreshError
            ? `Не вдалося оновити стан серверів: ${serversRefreshError}`
            : "Стан серверів оновлюється автоматично кожні 10 секунд."}
        </div>
        {canManageServers && (
          <form className="form-stack server-create-form" onSubmit={createServer}>
            <label>Назва сервера<input value={newServerName} onChange={(event) => setNewServerName(event.target.value)} maxLength={64} placeholder="Survival" required /></label>
            <button className="primary-button" type="submit" disabled={busy || !newServerName.trim()}>Створити сервер і токен</button>
          </form>
        )}
        {pairingInfo && (
          <div className="token-panel">
            <strong>Одноразовий токен підключення</strong>
            <code className="token-value">{pairingInfo.token}</code>
            <span>Дійсний до {new Date(pairingInfo.expires_at).toLocaleString(locale)}. Введи його під час налаштування ORVEX-плагіна на Paper-сервері.</span>
            <button className="secondary-button" type="button" onClick={() => void copyPairingToken()}>Скопіювати токен</button>
          </div>
        )}
        {servers.length === 0 ? (
          <div className="field-hint">Підключених серверів поки немає.</div>
        ) : (
          <div className="server-list">
            {servers.map((server) => (
              <article className="server-card" key={server.id}>
                <div className="server-card-heading">
                  <strong>{server.name}</strong>
                  <span className={`server-state state-${server.connection_state}`}>{server.connection_state}</span>
                </div>
                <div className="server-meta">
                  <span>Paper: {server.paper_version ?? "Очікує підключення"}</span>
                  <span>Minecraft: {server.minecraft_version ?? "Немає даних"}</span>
                  <span>Плагін: {server.agent_version ?? "Не підключено"}</span>
                  <span>Java: {server.java_version ?? "Немає даних"}</span>
                  <span>Протокол: {server.protocol_version ?? "Немає даних"}</span>
                  <span>Останній зв'язок: {server.last_seen_at ? new Date(server.last_seen_at).toLocaleString(locale) : "Ще не було"}</span>
                </div>
                {server.current_status && (
                  <div className="server-metrics">
                    <span>Пам'ять JVM: {server.current_status.memory_used_bytes == null || server.current_status.memory_max_bytes == null
                      ? "Немає даних"
                      : `${formatBytes(server.current_status.memory_used_bytes)} / ${formatBytes(server.current_status.memory_max_bytes)}`}</span>
                    <span>Uptime: {server.current_status.uptime_seconds == null
                      ? "Немає даних"
                      : formatUptime(server.current_status.uptime_seconds)}</span>
                  </div>
                )}
                {server.current_status && (
                  <div className="server-metrics">
                    <span>Гравці: {server.current_status.online_players ?? 0}/{server.current_status.max_players ?? 0}</span>
                    <span>TPS: {server.current_status.tps == null ? "Немає даних" : server.current_status.tps.toFixed(1)}</span>
                    <span>MSPT: {server.current_status.mspt == null ? "Немає даних" : server.current_status.mspt.toFixed(1)}</span>
                  </div>
                )}
                {canManageServers && (
                  <div className="server-actions">
                    <button className="secondary-button" type="button" disabled={busy} onClick={() => void generatePairingToken(server)}>Новий токен</button>
                    <button className="secondary-button" type="button" disabled={busy} onClick={() => void disconnectServer(server)}>Відкликати доступ</button>
                  </div>
                )}
              </article>
            ))}
          </div>
        )}
        {profile ? <>
        <h3>Особистий профіль</h3>
        <div className="profile-preview">
          <div className={`profile-avatar avatar-${avatarKey}`} aria-label="Аватар профілю">
            {displayName.trim().split(/\\s+/).filter(Boolean).slice(0, 2).map((part) => part[0]?.toLocaleUpperCase(locale)).join("") || "O"}
          </div>
          <div><strong>{displayName || "ORVEX User"}</strong><span>{profile?.email ?? ""}</span></div>
        </div>
        <form className="form-stack" onSubmit={saveProfile}>
          <label>Ім'я<input value={displayName} onChange={(event) => setDisplayName(event.target.value)} maxLength={80} required /></label>
          <label>Email<input value={profile?.email ?? ""} readOnly /></label>
          <div className="field-hint">{profile?.email_verified_at ? "Email підтверджено" : "Email ще не підтверджено"}</div>
          <fieldset className="avatar-picker">
            <legend>Колір аватара</legend>
            <div className="avatar-options">
              {(["emerald", "ocean", "violet", "amber", "rose", "slate"] as const).map((key) => (
                <button key={key} type="button" className={`avatar-choice avatar-${key} ${avatarKey === key ? "selected" : ""}`} onClick={() => setAvatarKey(key)} aria-label={key} aria-pressed={avatarKey === key}>
                  {displayName.trim().split(/\\s+/).filter(Boolean).slice(0, 2).map((part) => part[0]?.toLocaleUpperCase(locale)).join("") || "O"}
                </button>
              ))}
            </div>
          </fieldset>
          <label>Мова інтерфейсу
            <select value={locale} onChange={(event) => setLocale(event.target.value as "uk" | "en" | "ru")}>
              <option value="uk">Українська</option>
              <option value="en">English</option>
              <option value="ru">Русский</option>
            </select>
          </label>
          <label>Тема
            <select value={theme} onChange={(event) => setTheme(event.target.value as "dark" | "light" | "system")}>
              <option value="system">Системна</option>
              <option value="dark">Темна</option>
              <option value="light">Світла</option>
            </select>
          </label>
          <div className="field-hint">Мова застосовується одразу та зберігається в налаштуваннях профілю.</div>
          <button className="secondary-button" type="submit" disabled={busy}>Зберегти налаштування</button>
        </form>
        </> : <div className="field-hint">Перегляд і редагування особистого профілю недоступні для твоєї ролі.</div>}
      </section>

      <section className="dashboard-section">
        <h3>Зміна email</h3>
        <div className="field-hint">Поточна адреса залишиться активною, доки ти не підтвердиш нову. Після підтвердження ORVEX завершить усі активні сесії.</div>
        <form className="form-stack" onSubmit={requestEmailChange}>
          <label>Нова email-адреса<input type="email" value={newEmail} onChange={(event) => setNewEmail(event.target.value)} autoComplete="email" maxLength={254} required /></label>
          <label>Поточний пароль<input type="password" value={emailChangePassword} onChange={(event) => setEmailChangePassword(event.target.value)} autoComplete="current-password" required /></label>
          <button className="secondary-button" type="submit" disabled={busy || !newEmail || !emailChangePassword}>Надіслати підтвердження</button>
        </form>
      </section>

      <section className="dashboard-section">
        <h3>Двофакторна автентифікація</h3>
        {twoFactorEnabled ? (
          <>
            <div className="field-hint">2FA активна. Під час кожного нового входу потрібен код із застосунку або невикористаний резервний код.</div>
            <form className="form-stack" onSubmit={disableTwoFactor}>
              <label>Поточний пароль<input type="password" value={twoFactorPassword} onChange={(event) => setTwoFactorPassword(event.target.value)} autoComplete="current-password" required /></label>
              <label>Код або резервний код<input value={twoFactorCode} onChange={(event) => setTwoFactorCode(event.target.value)} autoComplete="one-time-code" maxLength={64} required /></label>
              <button className="secondary-button" type="submit" disabled={busy}>Вимкнути 2FA</button>
            </form>
          </>
        ) : twoFactorSetup ? (
          <>
            <div className="field-hint">Додай цей ключ у застосунок-аутентифікатор. Підтверди налаштування кодом із нього.</div>
            <div className="account-summary"><div><span>СЕКРЕТНИЙ КЛЮЧ</span><strong>{twoFactorSetup.secret}</strong></div></div>
            <div className="field-hint">otpauth URI: {twoFactorSetup.otpauth_url}</div>
            <form className="form-stack" onSubmit={confirmTwoFactor}>
              <label>Шестизначний код<input value={twoFactorCode} onChange={(event) => setTwoFactorCode(event.target.value)} autoComplete="one-time-code" inputMode="numeric" maxLength={6} required /></label>
              <button className="primary-button" type="submit" disabled={busy || twoFactorCode.length !== 6}>Підтвердити та ввімкнути</button>
            </form>
          </>
        ) : (
          <form className="form-stack" onSubmit={startTwoFactor}>
            <div className="field-hint">Підключи застосунок-аутентифікатор. ORVEX зберігає секрет у зашифрованому вигляді.</div>
            <label>Поточний пароль<input type="password" value={twoFactorPassword} onChange={(event) => setTwoFactorPassword(event.target.value)} autoComplete="current-password" required /></label>
            <button className="secondary-button" type="submit" disabled={busy}>Налаштувати 2FA</button>
          </form>
        )}
        {twoFactorRecoveryCodes.length > 0 && <div className="recovery-code-panel">
          <strong>Резервні коди. Збережи їх зараз.</strong>
          <div className="recovery-code-list">{twoFactorRecoveryCodes.map((code) => <code key={code}>{code}</code>)}</div>
          <div className="field-hint">Кожен код працює один раз. Після закриття сторінки ORVEX більше не показуватиме їх.</div>
        </div>}
      </section>


      <section className="dashboard-section">
        <h3>Способи входу</h3>
        <div className="field-hint">Підключені провайдери дозволяють входити до цього ORVEX акаунта. Telegram не передає email, тому його спочатку потрібно прив'язати тут.</div>
        <div className="social-provider-list">
          {(["google", "discord", "telegram"] as const).filter((provider) => availableSocialProviders.includes(provider) || linkedSocialProviders.some((item) => item.provider === provider)).map((provider) => {
            const linked = linkedSocialProviders.some((item) => item.provider === provider);
            return <div className="social-provider-row" key={provider}>
              <span>{provider === "google" ? "Google" : provider === "discord" ? "Discord" : "Telegram"}</span>
              {linked
                ? <span className="provider-linked">Підключено</span>
                : <button type="button" className="secondary-button" onClick={() => void linkSocialProvider(provider)} disabled={busy}>Підключити</button>}
            </div>;
          })}
        </div>
      </section>

      {canReadSessions && <section className="dashboard-section">
        <div className="section-heading"><h3>Активні сесії</h3><span>{sessions.length} активних</span></div>
        {sessions.length === 0 ? <div className="field-hint">Активних сесій немає.</div> : <div className="session-list">
          {sessions.map((item) => <article className="session-row" key={item.id}>
            <div className="session-info">
              <strong>{item.is_current ? "Поточна сесія" : "Інша сесія"}</strong>
              <span>{item.user_agent ?? "Браузер не передав інформацію про пристрій"}</span>
              <small>Створено: {new Date(item.created_at).toLocaleString()}</small>
              <small>Остання активність: {new Date(item.last_seen_at).toLocaleString()}</small>
              <small>Дійсна до: {new Date(item.expires_at).toLocaleString()}</small>
            </div>
            {canManageSessions && !item.is_current && <button type="button" className="text-button danger-button" onClick={() => void revokeSession(item)} disabled={busy}>Завершити</button>}
          </article>)}
        </div>}
        <div className="field-hint">Поточну сесію завершує кнопка «Вийти». Інші сесії відображаються окремо.</div>
      </section>}

      {canReadMembers && <section className="dashboard-section">
        <div className="section-heading"><h3>Команда</h3><span>{members.length} учасників</span></div>
        <div className="member-list">
          {members.map((member) => <article className="member-row" key={member.user_id}>
            <div className="member-info">
              <strong>{member.display_name}</strong>
              <span>{member.email}</span>
              <small>{member.roles.length ? member.roles.join(", ") : "Без ролі"} · {member.status}</small>
            </div>
            <div className="member-actions">
              {canAssignRoles && <select aria-label={`Призначити роль ${member.display_name}`} defaultValue="" onChange={(event) => void assignRole(member.user_id, event.target.value)} disabled={busy}>
                <option value="">Призначити роль…</option>
                {roles.filter((role) => !role.is_owner).map((role) => <option key={role.id} value={role.id}>{role.name}</option>)}
              </select>}
              {canManageUsers && member.user_id !== session.user_id && !member.roles.some((role) => role.toLowerCase() === "owner") && <>
                <button type="button" className="text-button" onClick={() => void updateMemberStatus(member)} disabled={busy}>
                  {member.status === "suspended" ? "Відновити" : "Призупинити"}
                </button>
                <button type="button" className="text-button danger-button" onClick={() => void removeMember(member)} disabled={busy}>Видалити</button>
              </>}
            </div>
          </article>)}
        </div>
      </section>}

      {canReadAudit && <section className="dashboard-section">
        <div className="section-heading"><h3>Журнал аудиту акаунта</h3><span>{accountAudit.length} записів</span></div>
        {accountAudit.length === 0 ? <div className="field-hint">Подій безпеки та керування акаунтом ще немає.</div> : <div className="audit-list">
          {accountAudit.map((event) => <article className="audit-row" key={event.id}>
            <div className="audit-main">
              <strong>{event.action === "role.created" ? "Створено роль" : event.action === "role.permissions_updated" ? "Оновлено дозволи ролі" : event.action === "member.role_assigned" ? "Призначено роль учаснику" : event.action === "member.role_removed" ? "Знято роль з учасника" : event.action === "auth.login_succeeded" ? "Успішний вхід" : event.action === "auth.login_failed" ? "Невдала спроба входу" : event.action === "auth.session_rotated" ? "Оновлено сесію" : event.action === "auth.session_revoked" ? "Завершено сесію" : event.action === "auth.password_changed" ? "Змінено пароль" : event.action === "auth.password_reset" ? "Відновлено пароль" : event.action === "auth.email_verified" ? "Підтверджено email" : event.action}</strong>
              <span>{event.actor_display_name} · {event.target_type} {event.target_id ?? ""}</span>
              <small>{typeof event.details.name === "string" ? event.details.name : Array.isArray(event.details.permissions) ? `Дозволів: ${event.details.permissions.length}` : typeof event.details.user_id === "string" ? `ID учасника: ${event.details.user_id}` : JSON.stringify(event.details)}</small>
            </div>
            <time dateTime={event.created_at}>{new Date(event.created_at).toLocaleString()}</time>
          </article>)}
        </div>}
        {accountAuditHasMore && <button type="button" className="secondary-button" onClick={() => void loadOlderAccountAudit()} disabled={accountAuditBusy}>{accountAuditBusy ? "Завантаження…" : "Показати старіші події"}</button>}
      </section>}

      {canReadAudit && <section className="dashboard-section">
        <div className="section-heading"><h3>Журнал аудиту команди</h3><span>{memberAudit.length} записів</span></div>
        {memberAudit.length === 0 ? <div className="field-hint">Подій керування учасниками ще немає.</div> : <div className="audit-list">
          {memberAudit.map((event) => <article className="audit-row" key={event.id}>
            <div className="audit-main">
              <strong>{event.action === "member.suspended" ? "Доступ призупинено" : event.action === "member.reactivated" ? "Доступ відновлено" : "Учасника видалено"}</strong>
              <span>{event.actor_display_name} · {event.target_display_name}</span>
              <small>{event.reason}</small>
            </div>
            <time dateTime={event.created_at}>{new Date(event.created_at).toLocaleString()}</time>
          </article>)}
        </div>}
        {auditHasMore && <button type="button" className="secondary-button" onClick={() => void loadOlderAudit()} disabled={auditBusy}>{auditBusy ? "Завантаження…" : "Показати старіші події"}</button>}
      </section>}

      {canManageUsers && <section className="dashboard-section">
        <h3>Запросити учасника</h3>
        <form className="form-stack" onSubmit={inviteMember}>
          <label>Email учасника<input type="email" value={inviteEmail} onChange={(event) => setInviteEmail(event.target.value)} maxLength={254} required /></label>
          <label>Початкова роль
            <select value={inviteRole} onChange={(event) => setInviteRole(event.target.value)}>
              <option value="">Без ролі</option>
              {roles.filter((role) => !role.is_owner).map((role) => <option key={role.id} value={role.id}>{role.name}</option>)}
            </select>
          </label>
          <button className="primary-button" type="submit" disabled={busy}>Надіслати запрошення</button>
        </form>
        {invitations.length > 0 && <div className="invitation-list">
          <h4>Очікують прийняття</h4>
          {invitations.map((invitation) => <div className="invitation-row" key={invitation.id}>
            <div><strong>{invitation.email}</strong><span>{invitation.role_name ?? "Без ролі"} · до {new Date(invitation.expires_at).toLocaleDateString()}</span></div>
            <button type="button" className="text-button" onClick={() => void revokeInvitation(invitation.id)} disabled={busy}>Відкликати</button>
          </div>)}
        </div>}
      </section>}

      {canReadRoles && <section className="dashboard-section">
        <h3>Ролі акаунта</h3>
        <div className="role-list">
          {roles.map((role) => <div className="role-card" key={role.id}>
            <div className="role-row">
              <strong>{role.name}{role.is_owner ? " · системна" : ""}</strong>
              <span>{role.permissions.length} дозволів</span>
              {canManageRoles && !role.is_owner && <button type="button" className="text-button" onClick={() => editRolePermissions(role)}>Налаштувати</button>}
            </div>
            {editingRoleId === role.id && <form className="permission-editor" onSubmit={saveRolePermissions}>
              {permissionCatalog.map((permission) => <label key={permission.key}>
                <input
                  type="checkbox"
                  checked={selectedPermissions.includes(permission.key)}
                  onChange={(event) => setSelectedPermissions((current) =>
                    event.target.checked
                      ? [...current, permission.key]
                      : current.filter((key) => key !== permission.key)
                  )}
                />
                <span><strong>{permission.description}</strong><small>{permission.key}</small></span>
              </label>)}
              <div className="permission-actions">
                <button className="primary-button" type="submit" disabled={busy}>Зберегти дозволи</button>
                <button className="text-button" type="button" onClick={() => setEditingRoleId(null)}>Скасувати</button>
              </div>
            </form>}
          </div>)}
        </div>
        {canManageRoles && <form className="form-stack role-create" onSubmit={createRole}>
          <label>Нова роль<input value={newRoleName} onChange={(event) => setNewRoleName(event.target.value)} maxLength={64} required /></label>
          <button className="secondary-button" type="submit" disabled={busy}>Створити роль</button>
        </form>}
      </section>}

      <div className="account-summary">
        <div><span>ACCOUNT ID</span><strong>{session.account_id}</strong></div>
        <div><span>USER ID</span><strong>{session.user_id}</strong></div>
        <div><span>Дозволи</span><strong>{session.permissions.length}</strong></div>
      </div>
      <div className="notice notice-info">Refresh-сесія зберігається в HttpOnly cookie на 30 днів. Access-токен оновлюється автоматично.</div>
      <button className="secondary-button" type="button" onClick={() => void logout()} disabled={busy}>{busy ? "Обробка…" : "Вийти з акаунта"}</button>
    </AuthCard>
  );
}

function AcceptInvitation({ session }: { session: SessionData }) {
  const [notice, setNotice] = useState<Notice | null>({ kind: "info", message: "Перевіряємо запрошення…" });
  const [done, setDone] = useState(false);
  useEffect(() => {
    const token = new URLSearchParams(window.location.search).get("token") ?? "";
    let active = true;
    if (!token) {
      setNotice({ kind: "error", message: "У посиланні немає токена запрошення." });
      return;
    }
    protectedRequest<{ status: string; account_id: string }>(
      "/api/v1/invitations/accept", session, "POST", { token },
    ).then((result) => {
      if (active) {
        setDone(true);
        setNotice({ kind: "success", message: `Запрошення прийнято. ID нового акаунта: ${result.account_id}. Вийди та увійди знову, щоб вибрати його.` });
      }
    }).catch((error: unknown) => {
      if (active) setNotice({ kind: "error", message: error instanceof Error ? error.message : "Не вдалося прийняти запрошення." });
    });
    return () => { active = false; };
  }, [session.access_token]);
  return <AuthCard title="Запрошення до акаунта" subtitle="Приєднання до команди ORVEX">
    <NoticeView notice={notice} />
    {done && <a className="primary-link" href="/dashboard">Відкрити Dashboard <span>→</span></a>}
    {!done && <a className="text-link" href="/dashboard">Повернутися до Dashboard</a>}
  </AuthCard>;
}

export default function App() {
  const path = window.location.pathname.replace(/\/$/, "") || "/";
  const shouldRestoreSession = path === "/" || path === "/dashboard" || path === "/dashboard/monitoring" || path === "/auth/login" || path === "/auth/accept-invitation";
  const [session, setSession] = useState<SessionData | null>(null);
  const [restoring, setRestoring] = useState(shouldRestoreSession);

  useEffect(() => {
    if (!shouldRestoreSession) return;
    let active = true;
    refreshSession()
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
    case "/auth/confirm-email-change":
      page = <ConfirmEmailChange />;
      break;
    case "/auth/reset-password":
    case "/auth/forgot-password":
      page = <PasswordReset />;
      break;
    case "/auth/login":
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <LoginForm onLogin={setSession} />;
      break;
    case "/auth/oauth/callback":
      page = <OAuthCallback onLogin={setSession} />;
      break;
    case "/auth/register":
      page = <RegisterForm />;
      break;
    case "/auth/accept-invitation":
      page = session ? <AcceptInvitation session={session} /> : <LoginForm onLogin={setSession} />;
      break;
    case "/dashboard":
    case "/dashboard/monitoring":
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <LoginForm onLogin={setSession} />;
      break;
    default:
      page = session ? <DashboardHome session={session} onLogout={() => setSession(null)} onSessionUpdate={setSession} /> : <Home />;
    }
  }
  return <Shell>{page}</Shell>;
}
