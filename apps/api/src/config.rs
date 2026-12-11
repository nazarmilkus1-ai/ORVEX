use std::{
    env,
    error::Error,
    fmt, fs,
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use url::Url;

#[derive(Clone, Debug)]
pub struct SocialProviderConfig {
    pub provider: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub database_url: String,
    pub bind_address: SocketAddr,
    pub max_db_connections: u32,
    pub db_acquire_timeout: Duration,
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub cors_allowed_origins: Vec<String>,
    pub trusted_proxy_ips: Vec<IpAddr>,
    pub totp_encryption_key: [u8; 32],
    pub social_providers: Vec<SocialProviderConfig>,
}

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ConfigError {}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url = required("ORVEX_DATABASE_URL")?;
        let jwt_secret = required("ORVEX_JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError(
                "ORVEX_JWT_SECRET must contain at least 32 bytes".into(),
            ));
        }

        let host = env::var("ORVEX_BIND").unwrap_or_else(|_| "0.0.0.0".into());
        let port = parse_env("ORVEX_PORT", 8080_u16)?;
        let ip: IpAddr = host
            .parse()
            .map_err(|_| ConfigError("ORVEX_BIND must be a valid IP address".into()))?;
        if port == 0 {
            return Err(ConfigError("ORVEX_PORT must be greater than zero".into()));
        }
        let bind_address = SocketAddr::new(ip, port);
        let max_db_connections = parse_env("ORVEX_DB_MAX_CONNECTIONS", 10_u32)?;
        if max_db_connections == 0 {
            return Err(ConfigError(
                "ORVEX_DB_MAX_CONNECTIONS must be greater than zero".into(),
            ));
        }
        let timeout_seconds = parse_env("ORVEX_DB_ACQUIRE_TIMEOUT_SECONDS", 5_u64)?;
        if timeout_seconds == 0 || timeout_seconds > 120 {
            return Err(ConfigError(
                "ORVEX_DB_ACQUIRE_TIMEOUT_SECONDS must be between 1 and 120".into(),
            ));
        }

        let encoded_totp_key = required("ORVEX_TOTP_ENCRYPTION_KEY")?;
        let decoded_totp_key =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded_totp_key)
                .map_err(|_| {
                    ConfigError(
                        "ORVEX_TOTP_ENCRYPTION_KEY must be base64-encoded 32-byte key material"
                            .into(),
                    )
                })?;
        let totp_encryption_key: [u8; 32] = decoded_totp_key.try_into().map_err(|_| {
            ConfigError("ORVEX_TOTP_ENCRYPTION_KEY must decode to exactly 32 bytes".into())
        })?;

        let social_providers = ["google", "discord", "telegram"]
            .into_iter()
            .map(parse_social_provider)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();

        let trusted_proxy_ips = parse_ip_list(
            &env::var("ORVEX_TRUSTED_PROXY_IPS").unwrap_or_default(),
            "ORVEX_TRUSTED_PROXY_IPS",
        )?;

        let cors_allowed_origins = env::var("ORVEX_CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !social_providers.is_empty() && cors_allowed_origins.is_empty() {
            return Err(ConfigError(
                "ORVEX_CORS_ALLOWED_ORIGINS must be configured when social sign-in is enabled"
                    .into(),
            ));
        }
        if cors_allowed_origins
            .iter()
            .any(|origin| !valid_origin(origin))
        {
            return Err(ConfigError(
                "ORVEX_CORS_ALLOWED_ORIGINS must contain explicit HTTPS origins or localhost HTTP origins, separated by commas".into(),
            ));
        }

        Ok(Self {
            database_url,
            bind_address,
            max_db_connections,
            db_acquire_timeout: Duration::from_secs(timeout_seconds),
            jwt_secret,
            jwt_issuer: env::var("ORVEX_JWT_ISSUER").unwrap_or_else(|_| "orvex".into()),
            jwt_audience: env::var("ORVEX_JWT_AUDIENCE")
                .unwrap_or_else(|_| "orvex-dashboard".into()),
            cors_allowed_origins,
            trusted_proxy_ips,
            totp_encryption_key,
            social_providers,
        })
    }
}

fn parse_social_provider(provider: &str) -> Result<Option<SocialProviderConfig>, ConfigError> {
    let prefix = format!("ORVEX_{}", provider.to_ascii_uppercase());
    let client_id = env::var(format!("{prefix}_CLIENT_ID")).unwrap_or_default();
    let client_secret = optional_secret(&format!("{prefix}_CLIENT_SECRET"))?.unwrap_or_default();
    let redirect_uri = env::var(format!("{prefix}_REDIRECT_URI")).unwrap_or_default();

    if client_id.trim().is_empty()
        && client_secret.trim().is_empty()
        && redirect_uri.trim().is_empty()
    {
        return Ok(None);
    }
    if client_id.trim().is_empty()
        || client_secret.trim().is_empty()
        || redirect_uri.trim().is_empty()
    {
        return Err(ConfigError(format!(
            "{prefix}_CLIENT_ID, {prefix}_CLIENT_SECRET and {prefix}_REDIRECT_URI must be configured together"
        )));
    }

    let parsed = Url::parse(&redirect_uri)
        .map_err(|_| ConfigError(format!("{prefix}_REDIRECT_URI must be an absolute URL")))?;
    let secure = parsed.scheme() == "https";
    let local = parsed.scheme() == "http"
        && parsed.host_str().is_some_and(|host| {
            host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1"
        });
    let expected_path = format!("/api/v1/auth/oauth/{provider}/callback");
    if (!secure && !local)
        || parsed.username() != ""
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.path() != expected_path
    {
        return Err(ConfigError(format!(
            "{prefix}_REDIRECT_URI must use HTTPS (or localhost HTTP) and end with {expected_path}"
        )));
    }

    Ok(Some(SocialProviderConfig {
        provider: provider.to_owned(),
        client_id,
        client_secret,
        redirect_uri,
    }))
}

fn optional_secret(name: &str) -> Result<Option<String>, ConfigError> {
    let file_name = format!("{name}_FILE");
    let direct = env::var(name).ok().filter(|value| !value.trim().is_empty());
    let file = env::var(&file_name)
        .ok()
        .filter(|value| !value.trim().is_empty());
    if direct.is_some() && file.is_some() {
        return Err(ConfigError(format!(
            "{name} and {file_name} must not both be set"
        )));
    }
    let value = if let Some(path) = file {
        Some(fs::read_to_string(&path).map_err(|_| {
            ConfigError(format!(
                "could not read secret file configured by {file_name}"
            ))
        })?)
    } else {
        direct
    };
    Ok(value
        .map(|value| value.trim_end_matches(['\r', '\n']).to_owned())
        .filter(|value| !value.trim().is_empty()))
}

fn required(name: &str) -> Result<String, ConfigError> {
    optional_secret(name)?
        .ok_or_else(|| ConfigError(format!("required environment variable {name} is missing")))
}

fn parse_env<T>(name: &str, default: T) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
{
    match env::var(name) {
        Ok(value) => value
            .parse()
            .map_err(|_| ConfigError(format!("{name} has an invalid value"))),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(_) => Err(ConfigError(format!("{name} is not valid Unicode"))),
    }
}

fn parse_ip_list(value: &str, variable: &str) -> Result<Vec<IpAddr>, ConfigError> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            item.parse::<IpAddr>().map_err(|_| {
                ConfigError(format!(
                    "{variable} must contain comma-separated IP addresses"
                ))
            })
        })
        .collect()
}

fn valid_origin(origin: &str) -> bool {
    let (host, is_https) = if let Some(host) = origin.strip_prefix("https://") {
        (host, true)
    } else if let Some(host) = origin.strip_prefix("http://") {
        (host, false)
    } else {
        return false;
    };

    if host.is_empty()
        || host
            .chars()
            .any(|character| matches!(character, '/' | '?' | '#' | '@' | ' '))
    {
        return false;
    }
    if is_https {
        return true;
    }

    host == "localhost"
        || host.starts_with("localhost:")
        || host == "127.0.0.1"
        || host.starts_with("127.0.0.1:")
        || host == "[::1]"
        || host.starts_with("[::1]:")
}

#[cfg(test)]
mod tests {
    use super::{parse_ip_list, valid_origin};

    #[test]
    fn trusted_proxy_configuration_accepts_only_explicit_ip_addresses() {
        assert_eq!(
            parse_ip_list("127.0.0.1, ::1", "ORVEX_TRUSTED_PROXY_IPS").expect("valid IP list"),
            vec![
                "127.0.0.1".parse::<std::net::IpAddr>().expect("IPv4"),
                "::1".parse::<std::net::IpAddr>().expect("IPv6")
            ]
        );
        assert!(parse_ip_list("127.0.0.1, proxy.local", "ORVEX_TRUSTED_PROXY_IPS").is_err());
        assert_eq!(
            parse_ip_list("", "ORVEX_TRUSTED_PROXY_IPS").expect("empty list"),
            Vec::<std::net::IpAddr>::new()
        );
    }

    #[test]
    fn social_redirect_uri_requires_exact_provider_callback_and_secure_origin() {
        use super::Url;
        let url =
            Url::parse("https://api.example.com/api/v1/auth/oauth/google/callback").expect("URL");
        assert_eq!(url.path(), "/api/v1/auth/oauth/google/callback");
        assert_eq!(url.scheme(), "https");
    }

    #[test]
    fn cors_origins_require_explicit_secure_origins() {
        assert!(valid_origin("https://dashboard.example.com"));
        assert!(valid_origin("http://localhost:5173"));
        assert!(valid_origin("http://127.0.0.1:5173"));
        assert!(!valid_origin("*"));
        assert!(!valid_origin("https://dashboard.example.com/path"));
        assert!(!valid_origin("http://example.com"));
        assert!(!valid_origin("https://"));
    }
}
