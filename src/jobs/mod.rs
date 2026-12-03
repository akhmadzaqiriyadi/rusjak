use tokio_cron_scheduler::{Job, JobScheduler};

/// Starts background cron jobs (example: periodic heartbeat every 10 minutes).
pub async fn start_scheduler() -> Result<JobScheduler, String> {
    let scheduler = JobScheduler::new()
        .await
        .map_err(|e| format!("Failed to create JobScheduler: {e}"))?;

    let heartbeat = Job::new_async("0 */10 * * * *", |_uuid, _lock| {
        Box::pin(async move {
            tracing::debug!("rusjak background scheduler heartbeat");
        })
    })
    .map_err(|e| format!("Failed to create cron job: {e}"))?;

    scheduler
        .add(heartbeat)
        .await
        .map_err(|e| format!("Failed to add cron job: {e}"))?;

    scheduler
        .start()
        .await
        .map_err(|e| format!("Failed to start JobScheduler: {e}"))?;

    Ok(scheduler)
}
