use std::{
    env,
    error::Error,
    fmt,
    net::{IpAddr, SocketAddr},
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub database_url: String,
    pub bind_address: SocketAddr,
    pub max_db_connections: u32,
    pub db_acquire_timeout: Duration,
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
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

        Ok(Self {
            database_url,
            bind_address,
            max_db_connections,
            db_acquire_timeout: Duration::from_secs(timeout_seconds),
            jwt_secret,
            jwt_issuer: env::var("ORVEX_JWT_ISSUER").unwrap_or_else(|_| "orvex".into()),
            jwt_audience: env::var("ORVEX_JWT_AUDIENCE")
                .unwrap_or_else(|_| "orvex-dashboard".into()),
        })
    }
}

fn required(name: &str) -> Result<String, ConfigError> {
    env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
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
