use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{AdminPolicy, EmailLog, User};
use crate::support::{access, audit, locales, mail, notifications as notification_types, permissions, settings};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveMail {
    #[validate(required, max_length(255))]
    from_address: String,
    #[validate(max_length(120))]
    from_name: Option<String>,
    #[validate(required, max_length(255))]
    host: String,
    port: Option<i64>,
    #[validate(max_length(255))]
    username: Option<String>,
    #[validate(max_length(2048))]
    password: Option<String>,
    #[validate(max_length(20))]
    encryption: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TestEmail {
    #[validate(required, max_length(255))]
    to_email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveTemplate {
    #[validate(required, max_length(16))]
    locale: String,
    #[validate(required, max_length(255))]
    subject: String,
    #[validate(required)]
    body: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ResetTemplate {
    #[validate(required, max_length(16))]
    locale: String,
}

#[derive(Serialize)]
pub struct MailSettingsRow {
    pub from_address: String,
    pub from_name: String,
    pub host: String,
    pub port: i64,
    pub username: String,
    pub encryption: String,
    pub has_password: bool,
    pub configured: bool,
}

#[derive(Serialize)]
pub struct EmailTemplateLocaleRow {
    pub locale: String,
    pub locale_name: String,
    pub subject: String,
    pub body: String,
    pub is_custom: bool,
}

#[derive(Serialize)]
pub struct EmailTemplateRow {
    pub key: String,
    pub label: String,
    pub default_subject: String,
    pub default_body: String,
    pub translations: Vec<EmailTemplateLocaleRow>,
}

#[derive(Serialize)]
pub struct EmailLogRow {
    pub id: u64,
    pub to_email: String,
    pub to_name: Option<String>,
    pub subject: String,
    pub status: String,
    pub error: Option<String>,
    pub sent_at: Option<String>,
    pub created_at: String,
}

async fn require_admin(user: &User) -> laravel::Result<()> {
    user.authorize(AdminPolicy::access, ()).await?;
    access::authorize(user, permissions::SETTINGS_MANAGE).await
}

async fn valid_template_locale(value: &str) -> laravel::Result<String> {
    let locale = value.trim().to_owned();
    let available = locales::available().await?;
    if !available.iter().any(|item| item.code == locale) {
        invalid!(locale => "This language is not available.");
    }
    Ok(locale)
}

fn clean(value: Option<&str>) -> String {
    value.map(str::trim).unwrap_or_default().to_owned()
}

fn row_from_log(log: EmailLog) -> EmailLogRow {
    EmailLogRow {
        id: log.id,
        to_email: log.to_email,
        to_name: log.to_name,
        subject: log.subject,
        status: log.status,
        error: log.error,
        sent_at: log.sent_at.map(|value| value.to_string()),
        created_at: log.created_at.to_string(),
    }
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user).await?;

    let from_address = settings::get(mail::KEY_FROM_ADDRESS).await?.unwrap_or_default();
    let from_name = settings::get(mail::KEY_FROM_NAME).await?.unwrap_or_default();
    let host = settings::get(mail::KEY_HOST).await?.unwrap_or_default();
    let port = settings::get(mail::KEY_PORT)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(mail::DEFAULT_PORT);
    let username = settings::get(mail::KEY_USERNAME).await?.unwrap_or_default();
    let encryption = settings::get(mail::KEY_ENCRYPTION)
        .await?
        .unwrap_or_else(|| "none".to_owned());
    let has_password = settings::get(mail::KEY_PASSWORD)
        .await?
        .and_then(|value| laravel::crypt::decrypt_string(&value).ok())
        .is_some_and(|value| !value.is_empty());
    let configured = mail::is_configured().await?;

    let logs = EmailLog::query()
        .order_by(EmailLog::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(row_from_log)
        .collect::<Vec<_>>();

    let available_locales = locales::available().await?;
    let mut templates = Vec::new();
    for (key, label) in notification_types::TYPES {
        let mut translations = Vec::with_capacity(available_locales.len());
        for locale in &available_locales {
            let (subject, body, is_custom) = mail::template_content_for(key, &locale.code).await?;
            translations.push(EmailTemplateLocaleRow {
                locale: locale.code.clone(),
                locale_name: locale.name.clone(),
                subject,
                body,
                is_custom,
            });
        }
        templates.push(EmailTemplateRow {
            key: (*key).to_owned(),
            label: (*label).to_owned(),
            default_subject: mail::DEFAULT_TEMPLATE_SUBJECT.to_owned(),
            default_body: mail::DEFAULT_TEMPLATE_BODY.to_owned(),
            translations,
        });
    }

    Ok(inertia::render(
        "Admin/Email",
        props! {
            mail => MailSettingsRow {
                from_address,
                from_name,
                host,
                port,
                username,
                encryption,
                has_password,
                configured,
            },
            templates => templates,
            emailLogs => logs,
            canManage => access::has_permission(&user, permissions::SETTINGS_MANAGE).await?,
        },
    ))
}

pub async fn update(user: Authenticated<User>, Valid(form): Valid<SaveMail>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let from_address = form.from_address.trim().to_ascii_lowercase();
    if !mail::valid_email(&from_address) {
        invalid!(from_address => "The sender email address is not valid.");
    }
    let from_name = clean(form.from_name.as_deref());
    if from_name.len() > 120 {
        invalid!(from_name => "The sender name must be at most 120 characters.");
    }
    let host = form.host.trim().to_owned();
    if host.is_empty() || host.len() > 255 || host.chars().any(char::is_whitespace) {
        invalid!(host => "The SMTP host is not valid.");
    }
    let port = form.port.unwrap_or(mail::DEFAULT_PORT);
    if !mail::valid_port(port) {
        invalid!(port => "The SMTP port must be between 1 and 65535.");
    }
    let encryption = form
        .encryption
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("none")
        .to_ascii_lowercase();
    if !mail::valid_encryption(&encryption) {
        invalid!(encryption => "The SMTP encryption must be none, starttls or tls.");
    }
    let username = clean(form.username.as_deref());
    let password = form
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    settings::set(mail::KEY_FROM_ADDRESS, &from_address).await?;
    settings::set(mail::KEY_FROM_NAME, &from_name).await?;
    settings::set(mail::KEY_HOST, &host).await?;
    settings::set(mail::KEY_PORT, &port.to_string()).await?;
    settings::set(mail::KEY_USERNAME, &username).await?;
    settings::set(mail::KEY_ENCRYPTION, &encryption).await?;
    let password_rotated = password.is_some();
    if let Some(password) = password {
        let encrypted = laravel::crypt::encrypt_string(&password).map_err(|_| laravel::abort(500))?;
        settings::set(mail::KEY_PASSWORD, &encrypted).await?;
    }

    audit::record(
        Some(&user),
        "mail.settings_updated",
        &format!(
            "Updated mail settings: host {host}:{port}, encryption {encryption}, sender {from_address}{}",
            if password_rotated { ", SMTP password rotated" } else { "" }
        ),
    )
    .await?;

    Ok(Redirect::to("/admin/email").with("status", "Email settings were saved."))
}

pub async fn update_template(
    user: Authenticated<User>,
    Params(template_type): Params<String>,
    Valid(form): Valid<SaveTemplate>,
) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let template_type = template_type.trim().to_ascii_lowercase();
    if !notification_types::valid_type(&template_type) {
        return Err(laravel::abort(404));
    }
    let locale = valid_template_locale(&form.locale).await?;
    let subject = form.subject.trim().to_owned();
    if subject.is_empty() {
        invalid!(subject => "The email subject is required.");
    }
    if subject.chars().count() > 255 || subject.contains(['\r', '\n']) {
        invalid!(subject => "The email subject must be one line with at most 255 characters.");
    }
    let body = form.body.trim().to_owned();
    if body.is_empty() {
        invalid!(body => "The email body is required.");
    }
    if body.chars().count() > 20_000 {
        invalid!(body => "The email body must be at most 20000 characters.");
    }

    mail::save_template(&template_type, &locale, &subject, &body).await?;

    audit::record(
        Some(&user),
        "mail.template_updated",
        &format!("Updated email template for '{template_type}' notifications in '{locale}'"),
    )
    .await?;

    Ok(Redirect::to("/admin/email").with("status", "Email template was saved."))
}

pub async fn reset_template(
    user: Authenticated<User>,
    Params(template_type): Params<String>,
    Valid(form): Valid<ResetTemplate>,
) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let template_type = template_type.trim().to_ascii_lowercase();
    if !notification_types::valid_type(&template_type) {
        return Err(laravel::abort(404));
    }
    let locale = valid_template_locale(&form.locale).await?;

    mail::reset_template(&template_type, &locale).await?;

    audit::record(
        Some(&user),
        "mail.template_reset",
        &format!("Reset email template for '{template_type}' notifications in '{locale}' to default"),
    )
    .await?;

    Ok(Redirect::to("/admin/email").with("status", "Email template was reset to default."))
}

pub async fn send_test(user: Authenticated<User>, Valid(form): Valid<TestEmail>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let to_email = form.to_email.trim().to_ascii_lowercase();
    if !mail::valid_email(&to_email) {
        invalid!(to_email => "The recipient email address is not valid.");
    }
    if !mail::is_configured().await? {
        return Ok(Redirect::to("/admin/email")
            .with("status", "Save the SMTP settings before sending a test email."));
    }

    let log = mail::send_email(
        &to_email,
        None,
        "VeeHost test email",
        "This is a test email from VeeHost. Your SMTP settings work.",
    )
    .await?;

    let status = if log.status == "sent" {
        format!("Test email to {to_email} was sent.")
    } else {
        format!(
            "Test email to {to_email} failed: {}",
            log.error.as_deref().unwrap_or("unknown error")
        )
    };

    Ok(Redirect::to("/admin/email").with("status", status))
}

pub async fn retry_log(user: Authenticated<User>, Params(log_id): Params<u64>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let Some(mut log) = EmailLog::query().filter(EmailLog::id.eq(log_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if log.status == "sent" {
        return Ok(Redirect::to("/admin/email").with("status", "This email was already sent."));
    }

    let outcome = mail::retry(&mut log).await?;
    let status = match outcome {
        Ok(()) => format!("Email to {} was sent.", log.to_email),
        Err(message) => format!("Email to {} failed: {message}", log.to_email),
    };

    audit::record(
        Some(&user),
        "mail.retried",
        &format!("Retried email '{}' to {}", log.subject, log.to_email),
    )
    .await?;

    Ok(Redirect::to("/admin/email").with("status", status))
}
