use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use base64::Engine;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::models::{EmailLog, EmailTemplate, User};
use crate::support::{notifications, settings};

pub const KEY_FROM_ADDRESS: &str = "mail.from_address";
pub const KEY_FROM_NAME: &str = "mail.from_name";
pub const KEY_HOST: &str = "mail.smtp_host";
pub const KEY_PORT: &str = "mail.smtp_port";
pub const KEY_USERNAME: &str = "mail.smtp_username";
pub const KEY_PASSWORD: &str = "mail.smtp_password";
pub const KEY_ENCRYPTION: &str = "mail.smtp_encryption";

pub const ENCRYPTIONS: &[&str] = &["none", "starttls", "tls"];
pub const DEFAULT_PORT: i64 = 587;

#[derive(Debug, Clone)]
pub struct MailConfig {
    pub from_address: String,
    pub from_name: String,
    pub host: String,
    pub port: i64,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption: String,
}

pub fn valid_email(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.len() <= 255
        && !value.chars().any(char::is_whitespace)
        && !value.contains(['\r', '\n', '<', '>', ',', ';'])
        && value
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.'))
}

pub fn valid_encryption(value: &str) -> bool {
    ENCRYPTIONS.contains(&value)
}

pub fn valid_port(port: i64) -> bool {
    (1..=65_535).contains(&port)
}

fn valid_header_value(value: &str) -> bool {
    !value.contains(['\r', '\n'])
}

/// Load mail settings. Returns `Ok(None)` when SMTP sending is not configured yet.
pub async fn config() -> laravel::Result<Option<MailConfig>> {
    let from_address = settings::get(KEY_FROM_ADDRESS).await?.unwrap_or_default().trim().to_owned();
    let host = settings::get(KEY_HOST).await?.unwrap_or_default().trim().to_owned();
    if from_address.is_empty() || host.is_empty() || !valid_email(&from_address) {
        return Ok(None);
    }
    let port = settings::get(KEY_PORT)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|value| valid_port(*value))
        .unwrap_or(DEFAULT_PORT);
    let encryption = settings::get(KEY_ENCRYPTION)
        .await?
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| valid_encryption(value))
        .unwrap_or_else(|| "none".to_owned());
    let from_name = settings::get(KEY_FROM_NAME).await?.unwrap_or_default().trim().to_owned();
    let username = settings::get(KEY_USERNAME)
        .await?
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let password = settings::get(KEY_PASSWORD)
        .await?
        .and_then(|value| laravel::crypt::decrypt_string(&value).ok())
        .filter(|value| !value.is_empty());

    Ok(Some(MailConfig {
        from_address,
        from_name,
        host,
        port,
        username,
        password,
        encryption,
    }))
}

pub async fn is_configured() -> laravel::Result<bool> {
    Ok(config().await?.is_some())
}

pub enum SmtpStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for SmtpStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            SmtpStream::Plain(stream) => stream.read(buf),
            SmtpStream::Tls(stream) => stream.read(buf),
        }
    }
}

impl Write for SmtpStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            SmtpStream::Plain(stream) => stream.write(buf),
            SmtpStream::Tls(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            SmtpStream::Plain(stream) => stream.flush(),
            SmtpStream::Tls(stream) => stream.flush(),
        }
    }
}

fn tls_config() -> Result<std::sync::Arc<ClientConfig>, String> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(std::sync::Arc::new(config))
}

fn wrap_tls(stream: TcpStream, host: &str) -> Result<SmtpStream, String> {
    let server_name = ServerName::try_from(host.to_owned())
        .map_err(|_| format!("Invalid SMTP server name '{host}'."))?;
    let connection = ClientConnection::new(tls_config()?, server_name)
        .map_err(|error| format!("TLS setup failed: {error}"))?;
    Ok(SmtpStream::Tls(Box::new(StreamOwned::new(connection, stream))))
}

fn read_line(stream: &mut SmtpStream) -> Result<String, String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                line.push(byte[0]);
                if byte[0] == b'\n' || line.len() > 8192 {
                    break;
                }
            }
            Err(error) => return Err(format!("SMTP read failed: {error}")),
        }
    }
    if line.is_empty() {
        return Err("SMTP connection closed unexpectedly.".to_owned());
    }
    Ok(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_owned())
}

fn read_response(stream: &mut SmtpStream) -> Result<(u16, String), String> {
    let mut code;
    let mut lines = Vec::new();
    loop {
        let line = read_line(stream)?;
        let parsed = line
            .get(..3)
            .and_then(|value| value.parse::<u16>().ok())
            .ok_or_else(|| format!("Unexpected SMTP response: {line}"))?;
        code = parsed;
        lines.push(line.clone());
        let more = line.as_bytes().get(3) == Some(&b'-');
        if !more {
            break;
        }
    }
    Ok((code, lines.join("\n")))
}

fn expect(stream: &mut SmtpStream, expected: &[u16], step: &str) -> Result<(), String> {
    let (code, response) = read_response(stream)?;
    if expected.contains(&code) {
        Ok(())
    } else {
        Err(format!("SMTP {step} failed ({code}): {response}"))
    }
}

fn command(stream: &mut SmtpStream, line: &str) -> Result<(), String> {
    stream
        .write_all(format!("{line}\r\n").as_bytes())
        .and_then(|_| stream.flush())
        .map_err(|error| format!("SMTP write failed: {error}"))
}

fn dot_stuff(body: &str) -> String {
    body.lines()
        .map(|line| {
            if line.starts_with('.') {
                format!(".{line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn deliver(config: &MailConfig, to_email: &str, subject: &str, body: &str) -> Result<(), String> {
    if !valid_email(&config.from_address) || !valid_email(to_email) {
        return Err("The sender or recipient email address is not valid.".to_owned());
    }
    if !valid_header_value(subject) || subject.len() > 255 || !valid_header_value(&config.from_name) {
        return Err("The email subject or sender name contains invalid characters.".to_owned());
    }
    let address = format!("{}:{}", config.host, config.port);
    let tcp = TcpStream::connect(&address).map_err(|error| format!("SMTP connection failed: {error}"))?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(15)));

    let mut stream = if config.encryption == "tls" {
        wrap_tls(tcp, &config.host)?
    } else {
        SmtpStream::Plain(tcp)
    };
    expect(&mut stream, &[220], "greeting")?;
    let hostname = config
        .host
        .split('.')
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("localhost");
    command(&mut stream, &format!("EHLO {hostname}"))?;
    expect(&mut stream, &[250], "EHLO")?;

    if config.encryption == "starttls" {
        command(&mut stream, "STARTTLS")?;
        expect(&mut stream, &[220], "STARTTLS")?;
        let tcp = match stream {
            SmtpStream::Plain(tcp) => tcp,
            SmtpStream::Tls(_) => return Err("SMTP TLS state is invalid.".to_owned()),
        };
        stream = wrap_tls(tcp, &config.host)?;
        command(&mut stream, &format!("EHLO {hostname}"))?;
        expect(&mut stream, &[250], "EHLO after STARTTLS")?;
    }

    if let Some(username) = &config.username {
        let password = config.password.as_deref().unwrap_or_default();
        let token = base64::engine::general_purpose::STANDARD.encode(format!("\0{username}\0{password}"));
        command(&mut stream, &format!("AUTH PLAIN {token}"))?;
        expect(&mut stream, &[235], "AUTH")?;
    }

    command(&mut stream, &format!("MAIL FROM:<{}>", config.from_address))?;
    expect(&mut stream, &[250], "MAIL FROM")?;
    command(&mut stream, &format!("RCPT TO:<{to_email}>"))?;
    expect(&mut stream, &[250, 251], "RCPT TO")?;
    command(&mut stream, "DATA")?;
    expect(&mut stream, &[354], "DATA")?;

    let from_header = if config.from_name.is_empty() {
        format!("<{}>", config.from_address)
    } else {
        format!("{} <{}>", config.from_name, config.from_address)
    };
    let message = format!(
        "From: {from_header}\r\nTo: <{to_email}>\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{}\r\n.\r\n",
        dot_stuff(body)
    );
    stream
        .write_all(message.as_bytes())
        .and_then(|_| stream.flush())
        .map_err(|error| format!("SMTP write failed: {error}"))?;
    expect(&mut stream, &[250], "message")?;
    let _ = command(&mut stream, "QUIT");
    Ok(())
}

async fn attempt(log: &mut EmailLog, config: &MailConfig) -> Result<(), String> {
    let outcome = deliver(config, &log.to_email, &log.subject, &log.body);
    match outcome {
        Ok(()) => {
            let now: Timestamp = laravel::now().into();
            update!(log {
                status: "sent",
                error: None::<String>,
                sent_at: Some(now),
            })
            .await
            .map_err(|error| error.to_string())?;
            Ok(())
        }
        Err(message) => {
            update!(log {
                status: "failed",
                error: Some(message.as_str()),
                sent_at: None::<Timestamp>,
            })
            .await
            .map_err(|error| error.to_string())?;
            Err(message)
        }
    }
}

/// Queue and attempt to deliver an email. Every attempt is recorded in `email_logs`.
pub async fn send_email(
    to_email: &str,
    to_name: Option<&str>,
    subject: &str,
    body: &str,
) -> laravel::Result<EmailLog> {
    let mut log = create!(EmailLog {
        to_email,
        to_name,
        subject,
        body,
        status: "queued",
        error: None::<String>,
        sent_at: None::<Timestamp>,
    })
    .await?;

    let Some(config) = config().await? else {
        let message = "Email settings are not configured.";
        update!(log {
            status: "failed",
            error: Some(message),
        })
        .await?;
        return Ok(log);
    };

    let _ = attempt(&mut log, &config).await;
    Ok(log)
}

pub async fn retry(log: &mut EmailLog) -> laravel::Result<Result<(), String>> {
    let Some(config) = config().await? else {
        let message = "Email settings are not configured.";
        update!(log {
            status: "failed",
            error: Some(message),
        })
        .await?;
        return Ok(Err(message.to_owned()));
    };
    Ok(attempt(log, &config).await)
}

pub const DEFAULT_TEMPLATE_SUBJECT: &str = "{{title}}";
pub const DEFAULT_TEMPLATE_BODY: &str = "{{body}}";
pub const TEMPLATE_PLACEHOLDERS: &[&str] = &[
    "{{title}}",
    "{{body}}",
    "{{level}}",
    "{{notification_type}}",
    "{{user_name}}",
];

pub const DEFAULT_LOCALE: &str = "en";

/// Locale used for a user's emails. Users without a saved locale get English.
pub fn user_email_locale(locale: Option<&str>) -> String {
    locale
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_LOCALE)
        .to_owned()
}

/// Return the stored template for one type and exact locale, or `None` when default is used.
pub async fn stored_template(
    notification_type: &str,
    locale: &str,
) -> laravel::Result<Option<EmailTemplate>> {
    EmailTemplate::query()
        .filter(
            EmailTemplate::notification_type.eq(notification_type) & EmailTemplate::locale.eq(locale),
        )
        .first()
        .await
}

/// Return the effective template for a notification type and locale and whether it is customized.
pub async fn template_content_for(
    notification_type: &str,
    locale: &str,
) -> laravel::Result<(String, String, bool)> {
    let template = stored_template(notification_type, locale).await?;
    Ok(match template {
        Some(template) => (template.subject, template.body, true),
        None => (
            DEFAULT_TEMPLATE_SUBJECT.to_owned(),
            DEFAULT_TEMPLATE_BODY.to_owned(),
            false,
        ),
    })
}

/// Template used when sending: the user's locale, then the English template, then defaults.
pub async fn template_for_sending(
    notification_type: &str,
    locale: &str,
) -> laravel::Result<(String, String)> {
    if let Some(template) = stored_template(notification_type, locale).await? {
        return Ok((template.subject, template.body));
    }
    if locale != DEFAULT_LOCALE
        && let Some(template) = stored_template(notification_type, DEFAULT_LOCALE).await?
    {
        return Ok((template.subject, template.body));
    }
    Ok((
        DEFAULT_TEMPLATE_SUBJECT.to_owned(),
        DEFAULT_TEMPLATE_BODY.to_owned(),
    ))
}

pub async fn save_template(
    notification_type: &str,
    locale: &str,
    subject: &str,
    body: &str,
) -> laravel::Result<()> {
    match stored_template(notification_type, locale).await? {
        Some(mut template) => {
            update!(template {
                subject,
                body,
            })
            .await?;
        }
        None => {
            create!(EmailTemplate {
                notification_type,
                locale,
                subject,
                body,
            })
            .await?;
        }
    }
    Ok(())
}

/// Remove the custom template for one type and locale.
pub async fn reset_template(notification_type: &str, locale: &str) -> laravel::Result<()> {
    if let Some(template) = stored_template(notification_type, locale).await? {
        template.delete().await?;
    }
    Ok(())
}

/// Replace `{{key}}` placeholders with values. Unknown placeholders stay unchanged.
pub fn render_placeholders(template: &str, vars: &[(&str, &str)]) -> String {
    let mut output = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let key = after[..end].trim();
            if let Some((_, value)) = vars.iter().find(|(name, _)| *name == key) {
                output.push_str(value);
            } else {
                output.push_str(&rest[start..start + 2 + end + 2]);
            }
            rest = &after[end + 2..];
        } else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    output.push_str(rest);
    output
}

/// Send the notification email as a best-effort copy when mail is configured.
pub async fn send_notification_copy(
    user_id: u64,
    notification_type: &str,
    title: &str,
    body: &str,
    level: &str,
) -> laravel::Result<()> {
    if !is_configured().await? {
        return Ok(());
    }
    let Some(user) = User::query().filter(User::id.eq(user_id)).first().await? else {
        return Ok(());
    };
    let locale = user_email_locale(user.locale.as_deref());
    let (subject_template, body_template) = template_for_sending(notification_type, &locale).await?;
    let vars = [
        ("title", title),
        ("body", body),
        ("level", level),
        ("notification_type", notification_type),
        ("user_name", user.name.as_str()),
    ];
    let subject = render_placeholders(&subject_template, &vars);
    let rendered_body = render_placeholders(&body_template, &vars);
    let subject = subject.trim();
    let subject = if subject.is_empty() {
        title.to_owned()
    } else if subject.chars().count() > 255 {
        subject.chars().take(255).collect()
    } else {
        subject.to_owned()
    };
    let _ = send_email(&user.email, Some(&user.name), &subject, &rendered_body).await?;
    Ok(())
}
