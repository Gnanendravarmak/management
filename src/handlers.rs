use crate::{
    auth::{authenticate, generate_otp, hash_secret, issue_token, require_admin, verify_secret},
    email::send_otp,
    error::AppError,
    models::*,
    state::AppState,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{Duration, Utc};
use sqlx::{postgres::PgRow, Row};
use std::collections::HashSet;
use uuid::Uuid;
fn task_from_row(r: &PgRow) -> Result<TaskResponse, AppError> {
    Ok(TaskResponse {
        id: r.try_get("id")?,
        title: r.try_get("title")?,
        description: r.try_get("description")?,
        status: r.try_get("status")?,
        priority: r.try_get("priority")?,
        assigned_to: r.try_get("assigned_to_email")?,
        created_by: r.try_get("created_by_email")?,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
    })
}
const TASK_SELECT:&str="SELECT t.id,t.title,t.description,t.status,t.priority,t.created_at,t.updated_at,a.email AS assigned_to_email,c.email AS created_by_email FROM tasks t LEFT JOIN users a ON a.id=t.assigned_to_id JOIN users c ON c.id=t.created_by_id";
pub async fn seed_users(State(s): State<AppState>) -> Result<Json<SeedResponse>, AppError> {
    if !s.config.is_development() {
        return Err(AppError::NotFound);
    }
    let specs = [
        (
            "Admin",
            s.config.admin_email.clone(),
            s.config.admin_password.clone(),
            "admin",
        ),
        (
            "James Bond",
            s.config.james_email.clone(),
            s.config.james_password.clone(),
            "staff",
        ),
    ];
    let mut users = Vec::new();
    for (name, email, password, role) in specs {
        let hash = hash_secret(&password)?;
        let r=sqlx::query("INSERT INTO users(id,full_name,email,hashed_password,role) VALUES($1,$2,$3,$4,$5) ON CONFLICT(email) DO UPDATE SET full_name=EXCLUDED.full_name,hashed_password=EXCLUDED.hashed_password,role=EXCLUDED.role,updated_at=NOW() RETURNING id,full_name,email,role").bind(Uuid::new_v4()).bind(name).bind(email.trim().to_lowercase()).bind(hash).bind(role).fetch_one(&s.db).await?;
        users.push(UserResponse {
            id: r.try_get("id")?,
            full_name: r.try_get("full_name")?,
            email: r.try_get("email")?,
            role: r.try_get("role")?,
        });
    }
    Ok(Json(SeedResponse {
        message: "Admin and James Bond users are ready".into(),
        users,
    }))
}

pub async fn login(
    State(s): State<AppState>,
    Json(b): Json<LoginRequest>,
) -> Result<Json<ChallengeResponse>, AppError> {
    if b.email.trim().is_empty() || b.password.is_empty() {
        return Err(AppError::BadRequest(
            "email and password are required".into(),
        ));
    }
    let r = sqlx::query("SELECT id,email,hashed_password FROM users WHERE lower(email)=lower($1)")
        .bind(b.email.trim())
        .fetch_optional(&s.db)
        .await?
        .ok_or(AppError::Unauthorized)?;
    let id: Uuid = r.try_get("id")?;
    let email: String = r.try_get("email")?;
    let hash: String = r.try_get("hashed_password")?;
    if !verify_secret(&b.password, &hash) {
        return Err(AppError::Unauthorized);
    }
    let code = generate_otp();
    let code_hash = hash_secret(&code)?;
    let challenge = Uuid::new_v4();
    let expires = Utc::now() + Duration::minutes(5);
    sqlx::query(
        "INSERT INTO login_challenges(id,user_id,code_hash,expires_at) VALUES($1,$2,$3,$4)",
    )
    .bind(challenge)
    .bind(id)
    .bind(&code_hash)
    .bind(expires)
    .execute(&s.db)
    .await?;
    if let Err(e) = send_otp(&s.config, &email, &code).await {
        let _ = sqlx::query("DELETE FROM login_challenges WHERE id=$1")
            .bind(challenge)
            .execute(&s.db)
            .await;
        return Err(e);
    }
    sqlx::query("INSERT INTO email_logs(id,challenge_id,recipient,code_hash) VALUES($1,$2,$3,$4)")
        .bind(Uuid::new_v4())
        .bind(challenge)
        .bind(&email)
        .bind(&code_hash)
        .execute(&s.db)
        .await?;
    if s.config.is_development() {
        let mut logs = s.email_logs.lock().map_err(|_| AppError::Internal)?;
        logs.push(DevEmailLog {
            recipient: email,
            code,
            login_challenge_id: challenge,
            sent_at: Utc::now(),
        });
        if logs.len() > 100 {
            logs.remove(0);
        }
    }
    Ok(Json(ChallengeResponse {
        login_challenge_id: challenge,
        message: "Verification code sent. No JWT is issued until 2FA succeeds.".into(),
        expires_in_seconds: 300,
    }))
}
pub async fn latest_email(State(s): State<AppState>) -> Result<Json<DevEmailResponse>, AppError> {
    if !s.config.is_development() {
        return Err(AppError::NotFound);
    }
    let latest = s
        .email_logs
        .lock()
        .map_err(|_| AppError::Internal)?
        .last()
        .cloned();
    Ok(Json(DevEmailResponse {
        development_only: true,
        latest,
    }))
}
pub async fn verify_2fa(
    State(s): State<AppState>,
    Json(b): Json<VerifyRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    if b.code.len() != 6 || !b.code.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Unauthorized);
    }
    let mut tx = s.db.begin().await?;
    let r=sqlx::query("SELECT c.user_id,c.code_hash,c.expires_at,c.attempts,c.consumed_at,u.email,u.role FROM login_challenges c JOIN users u ON u.id=c.user_id WHERE c.id=$1 FOR UPDATE").bind(b.login_challenge_id).fetch_optional(&mut *tx).await?.ok_or(AppError::Unauthorized)?;
    let uid: Uuid = r.try_get("user_id")?;
    let hash: String = r.try_get("code_hash")?;
    let exp: chrono::DateTime<Utc> = r.try_get("expires_at")?;
    let attempts: i16 = r.try_get("attempts")?;
    let consumed: Option<chrono::DateTime<Utc>> = r.try_get("consumed_at")?;
    let email: String = r.try_get("email")?;
    let role: String = r.try_get("role")?;
    if consumed.is_some() || exp <= Utc::now() {
        tx.rollback().await?;
        return Err(AppError::Unauthorized);
    }
    if attempts >= s.config.otp_max_attempts {
        tx.rollback().await?;
        return Err(AppError::TooManyAttempts);
    }
    if !verify_secret(&b.code, &hash) {
        sqlx::query("UPDATE login_challenges SET attempts=attempts+1 WHERE id=$1")
            .bind(b.login_challenge_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Err(if attempts + 1 >= s.config.otp_max_attempts {
            AppError::TooManyAttempts
        } else {
            AppError::Unauthorized
        });
    }
    let changed = sqlx::query(
        "UPDATE login_challenges SET consumed_at=NOW() WHERE id=$1 AND consumed_at IS NULL",
    )
    .bind(b.login_challenge_id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() != 1 {
        tx.rollback().await?;
        return Err(AppError::Unauthorized);
    }
    tx.commit().await?;
    let token = issue_token(&s, uid, &email, &role)?;
    Ok(Json(TokenResponse {
        access_token: token,
        token_type: "Bearer".into(),
        expires_in: s.config.jwt_ttl_minutes * 60,
    }))
}
pub async fn create_task(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(b): Json<CreateTaskRequest>,
) -> Result<(StatusCode, Json<TaskResponse>), AppError> {
    let u = authenticate(&h, &s)?;
    require_admin(&u)?;
    let title = b.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::BadRequest(
            "title must contain 1-200 characters".into(),
        ));
    }
    if b.description.chars().count() > 10000 {
        return Err(AppError::BadRequest("description is too long".into()));
    }
    if !["todo", "in_progress", "done"].contains(&b.status.as_str()) {
        return Err(AppError::BadRequest(
            "status must be todo, in_progress, or done".into(),
        ));
    }
    if !["low", "medium", "high"].contains(&b.priority.as_str()) {
        return Err(AppError::BadRequest(
            "priority must be low, medium, or high".into(),
        ));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO tasks(id,title,description,status,priority,created_by_id) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(title).bind(b.description).bind(b.status).bind(b.priority).bind(u.id).execute(&s.db).await?;
    let q = format!("{TASK_SELECT} WHERE t.id=$1");
    let r = sqlx::query(&q).bind(id).fetch_one(&s.db).await?;
    Ok((StatusCode::CREATED, Json(task_from_row(&r)?)))
}

pub async fn assign_tasks(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(b): Json<AssignTasksRequest>,
) -> Result<Json<AssignResponse>, AppError> {
    let u = authenticate(&h, &s)?;
    require_admin(&u)?;
    if b.task_ids.len() != 3 {
        return Err(AppError::BadRequest(
            "Exactly three task_ids are required".into(),
        ));
    }
    let unique: HashSet<Uuid> = b.task_ids.iter().copied().collect();
    if unique.len() != 3 {
        return Err(AppError::BadRequest("Task IDs must be unique".into()));
    }
    let mut tx = s.db.begin().await?;
    let james: Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE lower(email)=lower($1) AND role='staff'")
            .bind(&s.config.james_email)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound)?;
    let ids: Vec<Uuid> = unique.into_iter().collect();
    let res=sqlx::query("UPDATE tasks SET assigned_to_id=$1,updated_at=NOW() WHERE id=ANY($2) AND assigned_to_id IS NULL").bind(james).bind(&ids).execute(&mut *tx).await?;
    if res.rows_affected() != 3 {
        tx.rollback().await?;
        return Err(AppError::Conflict(
            "All three tasks must exist and be unassigned; no partial assignment was made".into(),
        ));
    }
    tx.commit().await?;
    s.task_cache.invalidate(&james);
    Ok(Json(AssignResponse {
        message: "Exactly three tasks assigned to James Bond".into(),
        affected: 3,
    }))
}
pub async fn view_my_tasks(
    State(s): State<AppState>,
    h: HeaderMap,
) -> Result<Json<MyTasksResponse>, AppError> {
    let u = authenticate(&h, &s)?;
    let (tasks, hit) = if let Some(v) = s.task_cache.get(&u.id) {
        (v, true)
    } else {
        let q = format!("{TASK_SELECT} WHERE t.assigned_to_id=$1 ORDER BY t.created_at ASC");
        let rows = sqlx::query(&q).bind(u.id).fetch_all(&s.db).await?;
        let v = rows
            .iter()
            .map(task_from_row)
            .collect::<Result<Vec<_>, _>>()?;
        s.task_cache.insert(u.id, v.clone());
        (v, false)
    };
    Ok(Json(MyTasksResponse {
        user: CurrentUser {
            email: u.email,
            role: u.role,
        },
        summary: Summary {
            total_assigned_tasks: tasks.len(),
        },
        tasks,
        cache: CacheMetadata { hit },
    }))
}
