use std::env;
#[derive(Clone)]
pub struct Config {
    pub app_env: String,
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_ttl_minutes: i64,
    pub otp_ttl_minutes: i64,
    pub otp_max_attempts: i16,
    pub cache_ttl_seconds: u64,
    pub admin_email: String,
    pub admin_password: String,
    pub james_email: String,
    pub james_password: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
}
impl Config {
    pub fn from_env() -> Result<Self, String> {
        let required =
            |k: &str| env::var(k).map_err(|_| format!("Missing environment variable {k}"));
        let num = |k: &str, d: &str| -> Result<u64, String> {
            env::var(k)
                .unwrap_or_else(|_| d.into())
                .parse()
                .map_err(|_| format!("{k} must be an integer"))
        };
        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 characters".into());
        }
        let c = Self {
            app_env: env::var("APP_ENV").unwrap_or_else(|_| "development".into()),
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: num("PORT", "3000")? as u16,
            database_url: required("DATABASE_URL")?,
            jwt_secret,
            jwt_ttl_minutes: num("JWT_TTL_MINUTES", "60")? as i64,
            otp_ttl_minutes: num("OTP_TTL_MINUTES", "5")? as i64,
            otp_max_attempts: num("OTP_MAX_ATTEMPTS", "5")? as i16,
            cache_ttl_seconds: num("CACHE_TTL_SECONDS", "30")?,
            admin_email: required("ADMIN_EMAIL")?,
            admin_password: required("ADMIN_PASSWORD")?,
            james_email: required("JAMES_EMAIL")?,
            james_password: required("JAMES_PASSWORD")?,
            smtp_host: env::var("SMTP_HOST").unwrap_or_else(|_| "localhost".into()),
            smtp_port: num("SMTP_PORT", "1025")? as u16,
            smtp_username: env::var("SMTP_USERNAME").ok().filter(|v| !v.is_empty()),
            smtp_password: env::var("SMTP_PASSWORD").ok().filter(|v| !v.is_empty()),
            smtp_from: env::var("SMTP_FROM").unwrap_or_else(|_| "no-reply@example.local".into()),
        };
        if c.otp_ttl_minutes != 5 {
            return Err("Assignment requirement: OTP_TTL_MINUTES must be 5".into());
        }
        if c.otp_max_attempts < 1 || c.jwt_ttl_minutes < 1 {
            return Err("TTL and attempt settings must be positive".into());
        }
        if c.app_env == "production"
            && (c.admin_password.starts_with("ChangeThis")
                || c.james_password.starts_with("ChangeThis"))
        {
            return Err("Replace example seed passwords before production".into());
        }
        Ok(c)
    }
    pub fn is_development(&self) -> bool {
        self.app_env == "development" || self.app_env == "test"
    }
}
