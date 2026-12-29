use app::models::OtpCode;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

fn phone() -> String {
    format!("0912{:07}", rand_suffix())
}

fn rand_suffix() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    (SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() % 10_000_000) as u32
}

async fn latest_code(phone: &str) -> laravel::Result<OtpCode> {
    OtpCode::query()
        .filter(OtpCode::phone.eq(phone))
        .order_by(OtpCode::id.desc())
        .first_or_fail()
        .await
}

#[laravel::test]
async fn otp_send_and_verify_succeeds(app: Application) -> laravel::Result<()> {
    unsafe { std::env::set_var("APP_ENV", "testing") };
    let phone = phone();

    app.post("/otp/send")
        .form([("phone", phone.as_str())])
        .await
        .assert_ok();

    let record = latest_code(&phone).await?;

    app.post("/otp/verify")
        .form([("phone", phone.as_str()), ("code", record.code.as_str())])
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn otp_verify_rejects_expired_code(app: Application) -> laravel::Result<()> {
    let phone = phone();
    let now: Timestamp = laravel::now().into();
    let past = now.plus(ToSpan::minutes(-10));

    create!(OtpCode {
        phone: phone.clone(),
        code: "123456",
        expires_at: past,
        used: false,
    })
    .await?;

    app.post("/otp/verify")
        .header("accept", "application/json")
        .form([("phone", phone.as_str()), ("code", "123456")])
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn otp_verify_rejects_duplicate_verification(app: Application) -> laravel::Result<()> {
    unsafe { std::env::set_var("APP_ENV", "testing") };
    let phone = phone();

    app.post("/otp/send")
        .form([("phone", phone.as_str())])
        .await
        .assert_ok();

    let record = latest_code(&phone).await?;

    app.post("/otp/verify")
        .form([("phone", phone.as_str()), ("code", record.code.as_str())])
        .await
        .assert_ok();

    app.post("/otp/verify")
        .header("accept", "application/json")
        .form([("phone", phone.as_str()), ("code", record.code.as_str())])
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn otp_verify_requires_code(app: Application) -> laravel::Result<()> {
    let phone = phone();

    app.post("/otp/verify")
        .header("accept", "application/json")
        .form([("phone", phone.as_str())])
        .await
        .assert_status(422);

    Ok(())
}
