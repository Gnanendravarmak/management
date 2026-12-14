use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
#[derive(Serialize, ToSchema)]
pub struct UserResponse {
    pub id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: String,
}
#[derive(Serialize, ToSchema)]
pub struct SeedResponse {
    pub message: String,
    pub users: Vec<UserResponse>,
}
#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}
#[derive(Serialize, ToSchema)]
pub struct ChallengeResponse {
    pub login_challenge_id: Uuid,
    pub message: String,
    pub expires_in_seconds: i64,
}
#[derive(Deserialize, ToSchema)]
pub struct VerifyRequest {
    pub login_challenge_id: Uuid,
    pub code: String,
}
#[derive(Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
}
#[derive(Deserialize, ToSchema)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: String,
}
fn default_status() -> String {
    "todo".into()
}
fn default_priority() -> String {
    "medium".into()
}
#[derive(Deserialize, ToSchema)]
pub struct AssignTasksRequest {
    pub task_ids: Vec<Uuid>,
}
#[derive(Serialize, Clone, ToSchema)]
pub struct TaskResponse {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assigned_to: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
#[derive(Serialize, ToSchema)]
pub struct AssignResponse {
    pub message: String,
    pub affected: usize,
}
#[derive(Serialize, Clone, ToSchema)]
pub struct DevEmailLog {
    pub recipient: String,
    pub code: String,
    pub login_challenge_id: Uuid,
    pub sent_at: DateTime<Utc>,
}
#[derive(Serialize, ToSchema)]
pub struct DevEmailResponse {
    pub development_only: bool,
    pub latest: Option<DevEmailLog>,
}
#[derive(Serialize, ToSchema)]
pub struct CurrentUser {
    pub email: String,
    pub role: String,
}
#[derive(Serialize, ToSchema)]
pub struct Summary {
    pub total_assigned_tasks: usize,
}
#[derive(Serialize, ToSchema)]
pub struct CacheMetadata {
    pub hit: bool,
}
#[derive(Serialize, ToSchema)]
pub struct MyTasksResponse {
    pub user: CurrentUser,
    pub tasks: Vec<TaskResponse>,
    pub summary: Summary,
    pub cache: CacheMetadata,
}
