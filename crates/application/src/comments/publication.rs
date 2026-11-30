//! Publish one comment: validate references, choose a collision-free name and copy through a port.
use super::*;
pub fn publish_comment(
    store: &dyn CommentMediaStore,
    target: &PhotoTarget,
    take: &CapturedTake,
) -> Result<Comment, String> {
    publish_comment_with_progress(store, target, take, &|_| {})
}

pub fn publish_comment_with_progress(
    store: &dyn CommentMediaStore,
    target: &PhotoTarget,
    take: &CapturedTake,
    progress: &dyn Fn(SaveProgress),
) -> Result<Comment, String> {
    let recorded = crate::domain::comments::RecordedAt::parse(&take.recorded_at)?;
    // Validate all reference values before any adapter operation; read metadata only
    // after the adapter has checked regular files and containment.
    comment_candidate(target, take, &recorded, 0)?;
    progress(SaveProgress::Validating);
    store.validate(target, take)?;
    for suffix in 0..10000 {
        let (path, comment) = comment_candidate(target, take, &recorded, suffix)?;
        progress(SaveProgress::SelectingDestination);
        if store.exists(&path)? {
            continue;
        }
        store.copy_verified_with_progress(&take.path, &path, progress)?;
        return Ok(comment);
    }
    Err("Zu viele gleichzeitige Aufnahmen mit demselben Zeitstempel".into())
}
fn comment_candidate(
    target: &PhotoTarget,
    take: &CapturedTake,
    recorded: &crate::domain::comments::RecordedAt,
    suffix: usize,
) -> Result<(PathBuf, Comment), String> {
    let path = recorded.target(&target.root, suffix);
    let relative = path
        .strip_prefix(&target.root)
        .map_err(|e| e.to_string())?
        .to_str()
        .ok_or("Ungültiger Audiopfad")?
        .to_owned();
    let comment = Comment::new(
        take.id.clone(),
        LibraryFile::new(relative)?,
        target.file.clone(),
    )?;
    Ok((path, comment))
}
