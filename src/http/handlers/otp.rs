use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{invalid, InvalidInput};
use serde::Serialize;

use crate::models::OtpCode;
use crate::support::sms::{generate_otp, MockSmsDriver, SmsDriver};

#[laravel::input]
#[validate(anyone)]
pub struct SendOtpForm {
    #[validate(required, max_length(32))]
    pub phone: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct VerifyOtpForm {
    #[validate(required, max_length(32))]
    pub phone: String,
    #[validate(required, max_length(12))]
    pub code: String,
}

#[derive(Serialize)]
pub struct OtpResult {
    pub ok: bool,
    pub message: String,
}

pub async fn send(
    Valid(form): Valid<SendOtpForm>,
) -> laravel::Result<Json<OtpResult>> {
    let code = generate_otp();
    let now: laravel::time::Timestamp = laravel::now().into();
    let expires: laravel::time::Timestamp = now + laravel::time::ToSpan::minutes(5);

    let driver: Box<dyn SmsDriver> = Box::new(MockSmsDriver);
    driver
        .send(&form.phone, &format!("Your OTP code is {}", code))
        .map_err(|e| laravel::abort(500))?;

    let _ = create!(OtpCode {
        phone: form.phone.clone(),
        code: code.clone(),
        expires_at: expires,
        used: false,
    })
    .await?;

    Ok(Json(OtpResult {
        ok: true,
        message: "OTP sent".to_string(),
    }))
}

pub async fn verify(
    Valid(form): Valid<VerifyOtpForm>,
) -> laravel::Result<Json<OtpResult>> {
    let now: laravel::time::Timestamp = laravel::now().into();
    let record = OtpCode::query()
        .filter(OtpCode::phone.eq(&form.phone))
        .filter(OtpCode::code.eq(&form.code))
        .filter(OtpCode::used.eq(false))
        .order_by(OtpCode::id.desc())
        .first()
        .await?;

    let Some(mut record) = record else {
        let mut errors = InvalidInput::new();
        errors.add("code", "Invalid or expired OTP.");
        return Err(errors.into());
    };

    if record.expires_at < now {
        let mut errors = InvalidInput::new();
        errors.add("code", "OTP expired.");
        return Err(errors.into());
    }

    update!(record { used: true }).await?;

    Ok(Json(OtpResult {
        ok: true,
        message: "OTP verified".to_string(),
    }))
}
