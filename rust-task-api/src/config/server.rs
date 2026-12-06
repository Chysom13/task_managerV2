use std::env;
use std::net::{IpAddr, SocketAddr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub host: IpAddr,
    pub port: u16,
}

impl ServerConfig {
    pub fn from_env() -> Result<Self, String> {
        let host = parse_host_env("HOST", IpAddr::from([127, 0, 0, 1]))?;
        let port = parse_port_env("PORT", 3000)?;
        Ok(Self { host, port })
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }
}

fn parse_host_env(name: &str, default: IpAddr) -> Result<IpAddr, String> {
    match env::var(name) {
        Ok(value) => {
            let value = value.trim();
            if value.is_empty() {
                return Err(format!("{name} must not be empty"));
            }
            value.parse::<IpAddr>().map_err(|_| {
                format!("{name} must be a valid IP address (for example 127.0.0.1 or 0.0.0.0)")
            })
        }
        Err(env::VarError::NotPresent) => Ok(default),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{name} must be valid UTF-8")),
    }
}

fn parse_port_env(name: &str, default: u16) -> Result<u16, String> {
    match env::var(name) {
        Ok(value) => {
            let value = value.trim();
            if value.is_empty() {
                return Err(format!("{name} must not be empty"));
            }
            let port: u16 = value
                .parse()
                .map_err(|_| format!("{name} must be a valid port number between 1 and 65535"))?;
            if port == 0 {
                return Err(format!(
                    "{name} must be a valid port number between 1 and 65535"
                ));
            }
            Ok(port)
        }
        Err(env::VarError::NotPresent) => Ok(default),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{name} must be valid UTF-8")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_env(vars: &[(&str, Option<&str>)], f: impl FnOnce()) {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old: Vec<(String, Option<String>)> = vars
            .iter()
            .map(|(k, _)| (k.to_string(), env::var(k).ok()))
            .collect();
        for (k, v) in vars {
            unsafe {
                match v {
                    Some(val) => env::set_var(k, val),
                    None => env::remove_var(k),
                }
            }
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        for (k, v) in old {
            unsafe {
                match v {
                    Some(val) => env::set_var(&k, val),
                    None => env::remove_var(&k),
                }
            }
        }
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    #[test]
    fn defaults_when_host_and_port_missing() {
        with_env(&[("HOST", None), ("PORT", None)], || {
            let cfg = ServerConfig::from_env().expect("config should use defaults");
            assert_eq!(cfg.host, IpAddr::from([127, 0, 0, 1]));
            assert_eq!(cfg.port, 3000);
            assert_eq!(cfg.socket_addr(), "127.0.0.1:3000".parse().unwrap());
        });
    }

    #[test]
    fn custom_host_and_port_are_used() {
        with_env(&[("HOST", Some("0.0.0.0")), ("PORT", Some("8080"))], || {
            let cfg = ServerConfig::from_env().expect("config should parse");
            assert_eq!(cfg.host, IpAddr::from([0, 0, 0, 0]));
            assert_eq!(cfg.port, 8080);
            assert_eq!(cfg.socket_addr(), "0.0.0.0:8080".parse().unwrap());
        });
    }

    #[test]
    fn invalid_port_is_rejected() {
        with_env(&[("HOST", None), ("PORT", Some("abc"))], || {
            let err = ServerConfig::from_env().unwrap_err();
            assert!(err.contains("PORT"));
            assert!(err.contains("valid port number"));
        });
    }

    #[test]
    fn invalid_host_is_rejected() {
        with_env(&[("HOST", Some("not-an-ip")), ("PORT", None)], || {
            let err = ServerConfig::from_env().unwrap_err();
            assert!(err.contains("HOST"));
            assert!(err.contains("valid IP address"));
        });
    }

    #[test]
    fn out_of_range_port_is_rejected() {
        with_env(&[("HOST", None), ("PORT", Some("70000"))], || {
            let err = ServerConfig::from_env().unwrap_err();
            assert!(err.contains("PORT"));
        });
    }
}
