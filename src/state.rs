use crate::{config::Config, models::DevEmailLog, models::TaskResponse};
use moka::sync::Cache;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use uuid::Uuid;
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Config,
    pub email_logs: Arc<Mutex<Vec<DevEmailLog>>>,
    pub task_cache: Cache<Uuid, Vec<TaskResponse>>,
}
