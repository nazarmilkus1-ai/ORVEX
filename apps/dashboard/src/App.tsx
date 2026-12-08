import { useEffect, useState, type FormEvent, type ReactNode } from "react";

const API_BASE = (import.meta.env.VITE_ORVEX_API_BASE_URL ?? "").replace(/\/$/, "");

type Notice = { kind: "success" | "error" | "info"; message: string };

async function apiRequest(path: string, body?: Record<string, string>): Promise<void> {
  const response = await fetch(`${API_BASE}/api/v1/auth${path}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "application/json" },
    body: JSON.stringify(body ?? {}),
  });

  if (response.ok) return;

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

function LoginPlaceholder() {
  return (
    <AuthCard title="Вхід" subtitle="Форма входу буде підключена до сесій Dashboard наступним етапом.">
      <NoticeView notice={{ kind: "info", message: "API входу вже працює. Зараз готується безпечне керування сесією на стороні Dashboard." }} />
      <a className="primary-link" href="/">На головну <span>→</span></a>
      <a className="text-link" href="/auth/forgot-password">Відновити пароль</a>
    </AuthCard>
  );
}

function RegisterPlaceholder() {
  return (
    <AuthCard title="Реєстрація" subtitle="Реєстрація через API вже доступна. Інтерфейс створення акаунта буде наступним кроком.">
      <NoticeView notice={{ kind: "info", message: "Після реєстрації ORVEX надішле лист для підтвердження email." }} />
      <a className="primary-link" href="/">На головну <span>→</span></a>
    </AuthCard>
  );
}

export default function App() {
  const path = window.location.pathname.replace(/\/$/, "") || "/";
  let page: ReactNode;
  switch (path) {
    case "/auth/verify-email":
      page = <VerifyEmail />;
      break;
    case "/auth/reset-password":
    case "/auth/forgot-password":
      page = <PasswordReset />;
      break;
    case "/auth/login":
      page = <LoginPlaceholder />;
      break;
    case "/auth/register":
      page = <RegisterPlaceholder />;
      break;
    default:
      page = <Home />;
  }
  return <Shell>{page}</Shell>;
}
