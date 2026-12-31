use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use app::models::{EmailLog, EmailTemplate, Notification, Role, Tenant, User};
use app::support::notifications;
use app::support::permissions as catalog;
use base64::Engine;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

struct MockSmtp {
    port: i64,
    commands: Arc<Mutex<Vec<String>>>,
    messages: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockSmtp {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let port = listener.local_addr().expect("addr").port() as i64;
        let commands: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let messages: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_commands = Arc::clone(&commands);
        let thread_messages = Arc::clone(&messages);
        let thread_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => handle_client(stream, &thread_commands, &thread_messages),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            port,
            commands,
            messages,
            stop,
            handle: Some(handle),
        }
    }

    fn commands(&self) -> Vec<String> {
        self.commands.lock().expect("lock").clone()
    }

    fn messages(&self) -> Vec<String> {
        self.messages.lock().expect("lock").clone()
    }
}

impl Drop for MockSmtp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_client(
    stream: TcpStream,
    commands: &Arc<Mutex<Vec<String>>>,
    messages: &Arc<Mutex<Vec<String>>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let _ = writer.write_all(b"220 mock ESMTP\r\n");
    let _ = writer.flush();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let command = line.trim_end_matches(['\r', '\n']).to_owned();
        commands.lock().expect("lock").push(command.clone());
        let upper = command.to_ascii_uppercase();
        if upper.starts_with("EHLO") || upper.starts_with("HELO") {
            let _ = writer.write_all(b"250-mock\r\n250 AUTH PLAIN\r\n");
        } else if upper.starts_with("AUTH PLAIN") {
            let _ = writer.write_all(b"235 ok\r\n");
        } else if upper.starts_with("MAIL FROM") || upper.starts_with("RCPT TO") {
            let _ = writer.write_all(b"250 ok\r\n");
        } else if upper == "DATA" {
            let _ = writer.write_all(b"354 go ahead\r\n");
            let _ = writer.flush();
            let mut message = String::new();
            loop {
                let mut data_line = String::new();
                match reader.read_line(&mut data_line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if data_line == ".\r\n" || data_line == ".\n" {
                    break;
                }
                message.push_str(&data_line);
            }
            messages.lock().expect("lock").push(message);
            let _ = writer.write_all(b"250 queued\r\n");
        } else if upper == "QUIT" {
            let _ = writer.write_all(b"221 bye\r\n");
            let _ = writer.flush();
            break;
        } else {
            let _ = writer.write_all(b"250 ok\r\n");
        }
        let _ = writer.flush();
    }
}

#[laravel::test]
async fn admins_configure_smtp_send_test_and_notifications_are_emailed(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer_user = customer().await?;
    let mock = MockSmtp::start();

    // Customers cannot manage email settings.
    app.get("/admin/email").acting_as(&customer_user).await.assert_forbidden();
    app.post("/admin/email")
        .acting_as(&customer_user)
        .form([
            ("from_address", "nope@example.com"),
            ("host", "127.0.0.1"),
        ])
        .await
        .assert_forbidden();

    // Validation rejects a bad sender, port and encryption.
    app.post("/admin/email")
        .acting_as(&admin)
        .from("/admin/email")
        .form([
            ("from_address", "not-an-email"),
            ("host", "127.0.0.1"),
            ("port", "2525"),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_back_with_errors(&["from_address"]);
    app.post("/admin/email")
        .acting_as(&admin)
        .from("/admin/email")
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", "0"),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_back_with_errors(&["port"]);
    app.post("/admin/email")
        .acting_as(&admin)
        .from("/admin/email")
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", "2525"),
            ("encryption", "ssl"),
        ])
        .await
        .assert_redirect_back_with_errors(&["encryption"]);

    // Save valid SMTP settings through the admin form.
    app.post("/admin/email")
        .acting_as(&admin)
        .form([
            ("from_address", "Panel@Example.com"),
            ("from_name", "VeeHost Panel"),
            ("host", "127.0.0.1"),
            ("port", mock.port.to_string().as_str()),
            ("username", "mailer"),
            ("password", "smtp-secret"),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    let stored_password = app::support::settings::get(app::support::mail::KEY_PASSWORD)
        .await?
        .expect("stored password");
    assert_ne!(stored_password, "smtp-secret");
    assert_eq!(laravel::crypt::decrypt_string(&stored_password)?, "smtp-secret");

    let page = app.get("/admin/email").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("mail.configured").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("mail.has_password").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("mail.from_address").and_then(|value| value.as_str()), Some("panel@example.com"));
    assert!(page.prop("mail.password").is_none());

    // Invalid test recipient is rejected.
    app.post("/admin/email/test")
        .acting_as(&admin)
        .from("/admin/email")
        .form([("to_email", "bad-address")])
        .await
        .assert_redirect_back_with_errors(&["to_email"]);

    // Send a test email through HTTP; the mock SMTP server must receive it.
    app.post("/admin/email/test")
        .acting_as(&admin)
        .form([("to_email", "Test.User@Example.com")])
        .await
        .assert_redirect_to("/admin/email");

    let log = EmailLog::query()
        .filter(EmailLog::to_email.eq("test.user@example.com"))
        .first_or_fail()
        .await?;
    assert_eq!(log.status, "sent");
    assert!(log.sent_at.is_some());
    assert!(log.error.is_none());

    let commands = mock.commands();
    assert!(commands.iter().any(|line| line == "MAIL FROM:<panel@example.com>"));
    assert!(commands.iter().any(|line| line == "RCPT TO:<test.user@example.com>"));
    let auth = commands
        .iter()
        .find_map(|line| line.strip_prefix("AUTH PLAIN "))
        .expect("AUTH PLAIN command");
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(auth)
        .expect("base64 auth");
    assert_eq!(String::from_utf8_lossy(&decoded), "\0mailer\0smtp-secret");

    let messages = mock.messages();
    assert!(messages[0].contains("From: VeeHost Panel <panel@example.com>"));
    assert!(messages[0].contains("To: <test.user@example.com>"));
    assert!(messages[0].contains("Subject: VeeHost test email"));
    assert!(messages[0].contains("Your SMTP settings work."));

    // In-app notifications also create an email when SMTP is configured.
    let owner = customer().await?;
    let tenant = create!(Tenant {
        parent_id: None,
        name: "Mail Tenant",
        slug: format!("mail-tenant-{}", owner.id),
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;
    notifications::notify_tenant(
        tenant.id,
        "Invoice paid",
        "Invoice INV-42 was paid successfully.",
        "success",
        Some("/billing"),
    )
    .await?;

    assert_eq!(
        Notification::query()
            .filter(Notification::user_id.eq(owner.id))
            .count()
            .await?,
        1
    );
    let owner_email = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()))
        .first_or_fail()
        .await?;
    assert_eq!(owner_email.status, "sent");
    assert_eq!(owner_email.subject, "Invoice paid");
    let messages = mock.messages();
    assert!(messages.iter().any(|message| {
        message.contains(&format!("To: <{}>", owner.email))
            && message.contains("Subject: Invoice paid")
            && message.contains("Invoice INV-42 was paid successfully.")
    }));

    // A failed email can be retried from the admin log.
    let failed = create!(EmailLog {
        to_email: "retry@example.com",
        to_name: None::<String>,
        subject: "Retry me",
        body: "Retry body",
        status: "failed",
        error: Some("old error".to_owned()),
        sent_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    app.post(format!("/admin/email/logs/{}/retry", failed.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/email");
    let retried = EmailLog::query()
        .filter(EmailLog::id.eq(failed.id))
        .first_or_fail()
        .await?;
    assert_eq!(retried.status, "sent");
    assert!(retried.error.is_none());
    assert!(mock.commands().iter().any(|line| line == "RCPT TO:<retry@example.com>"));

    Ok(())
}

#[laravel::test]
async fn admins_edit_notification_templates_and_emails_use_them(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let owner = customer().await?;
    let mock = MockSmtp::start();

    app.post("/admin/email")
        .acting_as(&admin)
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", mock.port.to_string().as_str()),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    // Customers cannot edit templates.
    app.post("/admin/email/templates/monitoring")
        .acting_as(&owner)
        .form([("locale", "en"), ("subject", "Hack"), ("body", "Hack")])
        .await
        .assert_forbidden();

    // Unknown types return 404; empty fields fail validation.
    app.post("/admin/email/templates/unknown")
        .acting_as(&admin)
        .form([("locale", "en"), ("subject", "Hi"), ("body", "Body")])
        .await
        .assert_not_found();
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .from("/admin/email")
        .form([("locale", "en"), ("subject", "   "), ("body", "Body")])
        .await
        .assert_redirect_back_with_errors(&["subject"]);
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .from("/admin/email")
        .form([("locale", "en"), ("subject", "Subject"), ("body", "   ")])
        .await
        .assert_redirect_back_with_errors(&["body"]);

    // Defaults are shown before customization.
    let page = app.get("/admin/email").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("templates.1.key").and_then(|value| value.as_str()), Some("monitoring"));
    assert_eq!(page.prop("templates.1.translations.0.locale").and_then(|value| value.as_str()), Some("en"));
    assert_eq!(page.prop("templates.1.translations.0.is_custom").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(page.prop("templates.1.translations.0.subject").and_then(|value| value.as_str()), Some("{{title}}"));
    assert_eq!(page.prop("templates.1.translations.0.body").and_then(|value| value.as_str()), Some("{{body}}"));

    // Save a custom monitoring template through the admin form.
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .form([
            ("locale", "en"),
            ("subject", "[{{level}}] {{title}} for {{user_name}}"),
            ("body", "Hello {{user_name}},\n{{body}}\nType={{notification_type}}"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    let page = app.get("/admin/email").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("templates.1.translations.0.is_custom").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(
        page.prop("templates.1.translations.0.subject").and_then(|value| value.as_str()),
        Some("[{{level}}] {{title}} for {{user_name}}")
    );
    assert_eq!(page.prop("templates.0.translations.0.is_custom").and_then(|value| value.as_bool()), Some(false));

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Template Tenant",
        slug: format!("template-tenant-{}", owner.id),
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;

    notifications::notify_tenant_typed(
        tenant.id,
        notifications::TYPE_MONITORING,
        "Monitoring alert: cpu_percent",
        "CPU is 97% (critical threshold 95%).",
        "critical",
        Some("/websites"),
    )
    .await?;
    notifications::notify_tenant_typed(
        tenant.id,
        notifications::TYPE_BILLING,
        "Invoice paid",
        "Invoice INV-9 was paid.",
        "success",
        Some("/billing"),
    )
    .await?;

    let monitoring_email = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()) & EmailLog::subject.eq(format!("[critical] Monitoring alert: cpu_percent for {}", owner.name)))
        .first()
        .await?
        .expect("monitoring email with rendered template");
    assert_eq!(monitoring_email.status, "sent");
    assert!(monitoring_email.body.contains(&format!("Hello {},", owner.name)));
    assert!(monitoring_email.body.contains("CPU is 97% (critical threshold 95%)."));
    assert!(monitoring_email.body.contains("Type=monitoring"));

    // Billing still uses its default template.
    let billing_email = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()) & EmailLog::subject.eq("Invoice paid"))
        .first_or_fail()
        .await?;
    assert_eq!(billing_email.body, "Invoice INV-9 was paid.");

    let messages = mock.messages();
    assert!(messages.iter().any(|message| {
        message.contains(&format!("Subject: [critical] Monitoring alert: cpu_percent for {}", owner.name))
            && message.contains(&format!("Hello {},", owner.name))
            && message.contains("Type=monitoring")
    }));

    Ok(())
}

#[laravel::test]
async fn admins_reset_notification_email_templates_to_default(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let owner = customer().await?;
    let mock = MockSmtp::start();

    app.post("/admin/email")
        .acting_as(&admin)
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", mock.port.to_string().as_str()),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .form([
            ("locale", "en"),
            ("subject", "Custom: {{title}}"),
            ("body", "Custom body for {{user_name}}: {{body}}"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    let stored = EmailTemplate::query()
        .filter(EmailTemplate::notification_type.eq("monitoring") & EmailTemplate::locale.eq("en"))
        .first_or_fail()
        .await?;

    // Customers cannot reset templates, and unknown types return 404.
    app.post("/admin/email/templates/monitoring/reset")
        .acting_as(&owner)
        .form([("locale", "en")])
        .await
        .assert_forbidden();
    app.post("/admin/email/templates/unknown/reset")
        .acting_as(&admin)
        .form([("locale", "en")])
        .await
        .assert_not_found();
    assert!(
        EmailTemplate::query()
            .filter(EmailTemplate::id.eq(stored.id))
            .first()
            .await?
            .is_some()
    );

    // Resetting removes the custom row and restores the default template.
    app.post("/admin/email/templates/monitoring/reset")
        .acting_as(&admin)
        .form([("locale", "en")])
        .await
        .assert_redirect_to("/admin/email");
    assert!(
        EmailTemplate::query()
            .filter(EmailTemplate::id.eq(stored.id))
            .first()
            .await?
            .is_none()
    );

    let page = app.get("/admin/email").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("templates.1.translations.0.is_custom").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(page.prop("templates.1.translations.0.subject").and_then(|value| value.as_str()), Some("{{title}}"));
    assert_eq!(page.prop("templates.1.translations.0.body").and_then(|value| value.as_str()), Some("{{body}}"));

    // Resetting an already-default template is harmless.
    app.post("/admin/email/templates/monitoring/reset")
        .acting_as(&admin)
        .form([("locale", "en")])
        .await
        .assert_redirect_to("/admin/email");

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Reset Template Tenant",
        slug: format!("reset-template-tenant-{}", owner.id),
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;

    notifications::notify_tenant_typed(
        tenant.id,
        notifications::TYPE_MONITORING,
        "Monitoring alert: disk_percent",
        "Disk is 96%.",
        "warning",
        Some("/websites"),
    )
    .await?;

    let email = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()) & EmailLog::subject.eq("Monitoring alert: disk_percent"))
        .first_or_fail()
        .await?;
    assert_eq!(email.status, "sent");
    assert_eq!(email.body, "Disk is 96%.");

    Ok(())
}

#[laravel::test]
async fn notification_email_templates_are_localized_and_follow_user_locale(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let owner = customer().await?;
    let mut persian = customer().await?;
    update!(persian { locale: Some("fa_ir".to_owned()) }).await?;
    let mut german = customer().await?;
    update!(german { locale: Some("de".to_owned()) }).await?;
    let mock = MockSmtp::start();

    app.post("/admin/email")
        .acting_as(&admin)
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", mock.port.to_string().as_str()),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    // An unknown language is rejected and saves no template.
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .from("/admin/email")
        .form([("locale", "xx"), ("subject", "Bad"), ("body", "Bad")])
        .await
        .assert_redirect_back_with_errors(&["locale"]);
    assert_eq!(
        EmailTemplate::query()
            .filter(EmailTemplate::notification_type.eq("monitoring"))
            .count()
            .await?,
        0
    );

    // Save separate English and Persian templates for the same notification type.
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .form([
            ("locale", "en"),
            ("subject", "EN: {{title}}"),
            ("body", "EN body for {{user_name}}: {{body}}"),
        ])
        .await
        .assert_redirect_to("/admin/email");
    app.post("/admin/email/templates/monitoring")
        .acting_as(&admin)
        .form([
            ("locale", "fa_ir"),
            ("subject", "FA: {{title}}"),
            ("body", "FA body for {{user_name}}: {{body}}"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    assert_eq!(
        EmailTemplate::query()
            .filter(EmailTemplate::notification_type.eq("monitoring"))
            .count()
            .await?,
        2
    );

    let page = app.get("/admin/email").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("templates.1.translations.0.locale").and_then(|value| value.as_str()), Some("en"));
    assert_eq!(page.prop("templates.1.translations.0.is_custom").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("templates.1.translations.0.subject").and_then(|value| value.as_str()), Some("EN: {{title}}"));
    assert_eq!(page.prop("templates.1.translations.1.locale").and_then(|value| value.as_str()), Some("fa_ir"));
    assert_eq!(page.prop("templates.1.translations.1.is_custom").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("templates.1.translations.1.subject").and_then(|value| value.as_str()), Some("FA: {{title}}"));

    for (user, suffix) in [(&owner, "owner"), (&persian, "persian"), (&german, "german")] {
        create!(Tenant {
            parent_id: None,
            name: format!("Locale Tenant {suffix}"),
            slug: format!("locale-tenant-{suffix}-{}", user.id),
            owner_id: Some(user.id),
            status: "active",
        })
        .await?;
    }
    let owner_tenant = Tenant::query().filter(Tenant::owner_id.eq(owner.id)).first_or_fail().await?;
    let persian_tenant = Tenant::query().filter(Tenant::owner_id.eq(persian.id)).first_or_fail().await?;
    let german_tenant = Tenant::query().filter(Tenant::owner_id.eq(german.id)).first_or_fail().await?;

    notifications::notify_tenant_typed(
        owner_tenant.id,
        notifications::TYPE_MONITORING,
        "CPU high",
        "CPU is 97%.",
        "critical",
        None,
    )
    .await?;
    notifications::notify_tenant_typed(
        persian_tenant.id,
        notifications::TYPE_MONITORING,
        "CPU high",
        "CPU is 97%.",
        "critical",
        None,
    )
    .await?;
    notifications::notify_tenant_typed(
        german_tenant.id,
        notifications::TYPE_MONITORING,
        "CPU high",
        "CPU is 97%.",
        "critical",
        None,
    )
    .await?;

    // No saved locale uses English.
    let english_mail = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()) & EmailLog::subject.eq("EN: CPU high"))
        .first_or_fail()
        .await?;
    assert!(english_mail.body.contains(&format!("EN body for {}: CPU is 97%.", owner.name)));

    // The Persian user gets the Persian template.
    let persian_mail = EmailLog::query()
        .filter(EmailLog::to_email.eq(persian.email.as_str()) & EmailLog::subject.eq("FA: CPU high"))
        .first_or_fail()
        .await?;
    assert!(persian_mail.body.contains(&format!("FA body for {}: CPU is 97%.", persian.name)));

    // A language without its own template falls back to the English template.
    let german_mail = EmailLog::query()
        .filter(EmailLog::to_email.eq(german.email.as_str()) & EmailLog::subject.eq("EN: CPU high"))
        .first_or_fail()
        .await?;
    assert!(german_mail.body.contains(&format!("EN body for {}: CPU is 97%.", german.name)));

    let messages = mock.messages();
    assert!(messages.iter().any(|message| message.contains(&format!("To: <{}>", persian.email)) && message.contains("Subject: FA: CPU high")));
    assert!(messages.iter().any(|message| message.contains(&format!("To: <{}>", owner.email)) && message.contains("Subject: EN: CPU high")));

    // Resetting the Persian template keeps the English template and falls back to it.
    app.post("/admin/email/templates/monitoring/reset")
        .acting_as(&admin)
        .form([("locale", "fa_ir")])
        .await
        .assert_redirect_to("/admin/email");
    assert!(
        EmailTemplate::query()
            .filter(EmailTemplate::notification_type.eq("monitoring") & EmailTemplate::locale.eq("fa_ir"))
            .first()
            .await?
            .is_none()
    );
    assert!(
        EmailTemplate::query()
            .filter(EmailTemplate::notification_type.eq("monitoring") & EmailTemplate::locale.eq("en"))
            .first()
            .await?
            .is_some()
    );

    notifications::notify_tenant_typed(
        persian_tenant.id,
        notifications::TYPE_MONITORING,
        "CPU high again",
        "CPU is 99%.",
        "critical",
        None,
    )
    .await?;
    let fallback_mail = EmailLog::query()
        .filter(EmailLog::to_email.eq(persian.email.as_str()) & EmailLog::subject.eq("EN: CPU high again"))
        .first_or_fail()
        .await?;
    assert!(fallback_mail.body.contains(&format!("EN body for {}: CPU is 99%.", persian.name)));

    Ok(())
}

#[laravel::test]
async fn users_can_choose_which_notification_types_are_emailed(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let owner = customer().await?;
    let other = customer().await?;
    let mock = MockSmtp::start();

    app.post("/admin/email")
        .acting_as(&admin)
        .form([
            ("from_address", "panel@example.com"),
            ("host", "127.0.0.1"),
            ("port", mock.port.to_string().as_str()),
            ("encryption", "none"),
        ])
        .await
        .assert_redirect_to("/admin/email");

    let owner_tenant = create!(Tenant {
        parent_id: None,
        name: "Prefs Owner Tenant",
        slug: format!("prefs-owner-{}", owner.id),
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;
    let other_tenant = create!(Tenant {
        parent_id: None,
        name: "Prefs Other Tenant",
        slug: format!("prefs-other-{}", other.id),
        owner_id: Some(other.id),
        status: "active",
    })
    .await?;

    // Defaults: all email notification types are on.
    let page = app.get("/notifications").acting_as(&owner).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("emailPreferences.0.key").and_then(|value| value.as_str()), Some("billing"));
    assert_eq!(page.prop("emailPreferences.0.email_enabled").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("emailPreferences.1.email_enabled").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("emailPreferences.2.email_enabled").and_then(|value| value.as_bool()), Some(true));

    // Owner chooses monitoring emails only (billing and system unchecked).
    app.post("/notifications/preferences")
        .acting_as(&owner)
        .form([("monitoring", "1")])
        .await
        .assert_redirect_to("/notifications");

    notifications::notify_tenant_typed(
        owner_tenant.id,
        notifications::TYPE_BILLING,
        "Invoice paid",
        "Invoice INV-100 was paid.",
        "success",
        Some("/billing"),
    )
    .await?;
    notifications::notify_tenant_typed(
        owner_tenant.id,
        notifications::TYPE_MONITORING,
        "Monitoring alert: cpu_percent",
        "CPU is 97% (critical threshold 95%).",
        "critical",
        Some("/websites"),
    )
    .await?;
    notifications::notify_tenant(
        owner_tenant.id,
        "System maintenance",
        "Scheduled maintenance tonight.",
        "info",
        None,
    )
    .await?;

    // In-app notifications still exist for every type.
    assert_eq!(
        Notification::query()
            .filter(Notification::user_id.eq(owner.id))
            .count()
            .await?,
        3
    );
    let owner_emails = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()))
        .get()
        .await?;
    assert_eq!(owner_emails.len(), 1, "only monitoring should be emailed");
    assert_eq!(owner_emails[0].subject, "Monitoring alert: cpu_percent");
    assert_eq!(
        EmailLog::query()
            .filter(EmailLog::to_email.eq(owner.email.as_str()) & EmailLog::subject.eq("Invoice paid"))
            .count()
            .await?,
        0
    );

    // Another user keeps the default and still receives billing email.
    notifications::notify_tenant_typed(
        other_tenant.id,
        notifications::TYPE_BILLING,
        "Invoice paid",
        "Invoice INV-200 was paid.",
        "success",
        Some("/billing"),
    )
    .await?;
    let other_emails = EmailLog::query()
        .filter(EmailLog::to_email.eq(other.email.as_str()))
        .get()
        .await?;
    assert_eq!(other_emails.len(), 1);
    assert_eq!(other_emails[0].subject, "Invoice paid");

    // Owner switches to billing only; the next billing notification is emailed.
    app.post("/notifications/preferences")
        .acting_as(&owner)
        .form([("billing", "1")])
        .await
        .assert_redirect_to("/notifications");
    let page = app.get("/notifications").acting_as(&owner).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("emailPreferences.0.email_enabled").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("emailPreferences.1.email_enabled").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(page.prop("emailPreferences.2.email_enabled").and_then(|value| value.as_bool()), Some(false));

    notifications::notify_tenant_typed(
        owner_tenant.id,
        notifications::TYPE_BILLING,
        "Invoice paid",
        "Invoice INV-101 was paid.",
        "success",
        Some("/billing"),
    )
    .await?;
    notifications::notify_tenant_typed(
        owner_tenant.id,
        notifications::TYPE_MONITORING,
        "Monitoring alert: disk_percent",
        "Disk is 91% (warning threshold 85%).",
        "warning",
        Some("/websites"),
    )
    .await?;

    let owner_emails = EmailLog::query()
        .filter(EmailLog::to_email.eq(owner.email.as_str()))
        .order_by(EmailLog::id.asc())
        .get()
        .await?;
    assert_eq!(owner_emails.len(), 2);
    assert_eq!(owner_emails[0].subject, "Monitoring alert: cpu_percent");
    assert_eq!(owner_emails[1].subject, "Invoice paid");
    assert_eq!(owner_emails[1].body, "Invoice INV-101 was paid.");

    let messages = mock.messages();
    let owner_messages = messages
        .iter()
        .filter(|message| message.contains(&format!("To: <{}>", owner.email)))
        .count();
    assert_eq!(owner_messages, 2, "only the two allowed emails were sent to owner");
    assert!(messages.iter().any(|message| {
        message.contains(&format!("To: <{}>", owner.email))
            && message.contains("Subject: Monitoring alert: cpu_percent")
    }));

    Ok(())
}
