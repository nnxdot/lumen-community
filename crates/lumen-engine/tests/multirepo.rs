//! Isolated local protocol integration. No provider, remote or shared project data.
mod common;
use common::*;
use lumen_proto::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn review_and_commit_are_bound_to_one_registered_checkout() {
    let mut h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let app = h.repo("app");
    let lib = h.repo("lib");
    let mut targets = vec![];
    for dir in [&app, &lib] {
        let project = c
            .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: Some("duplicate".into()) })
            .await
            .unwrap()
            .project;
        targets.push(RepoTarget { project_id: project.id, path: project.path });
    }
    let primary = targets[0].clone();
    let target = targets[1].clone();
    let id = c.create_thread(create(Some(&primary.project_id), Access::AcceptEdits, "hello")).await.unwrap();
    c.open_thread(&id).await.unwrap();
    ev.until_run_ends(&id).await;
    let query =
        ReposReviewParams { paths_only: false, id: id.clone(), primary: primary.clone(), target: target.clone() };
    let mut mismatch = query.clone();
    mismatch.target.path = primary.path.clone();
    assert!(c.call::<ReposReview>(mismatch).await.is_err());
    // The stand-in provider cannot be used for linked writes.
    assert!(
        c.call::<ReposSend>(ReposSendParams {
            id: id.clone(),
            primary: primary.clone(),
            agent_id: "fake".into(),
            model: String::new(),
            linked: vec![target.clone()],
            text: "work".into()
        })
        .await
        .is_err()
    );
    git(&lib, &["config", "user.name", "Test"]);
    git(&lib, &["config", "user.email", "test@example.invalid"]);
    git(&lib, &["config", "commit.gpgsign", "false"]);
    let path = "README.md";
    std::fs::write(app.join(path), "primary only").unwrap();
    std::fs::write(lib.join(path), "library only").unwrap();
    std::fs::write(lib.join("other"), "unrelated").unwrap();
    git(&lib, &["add", "other"]);
    let list = c.call::<ReposReview>(query.clone()).await.unwrap();
    let lines = c
        .call::<ReposLines>(ReposLinesParams {
            id: id.clone(),
            primary: primary.clone(),
            target: target.clone(),
            branch: list.branch.clone(),
            head: list.head.clone(),
            path: path.into(),
            from: 0,
        })
        .await
        .unwrap();
    assert!(lines.lines.iter().any(|l| l.text == "library only"));
    let commit = ReposCommitParams {
        id: id.clone(),
        primary: primary.clone(),
        target: target.clone(),
        branch: list.branch,
        head: list.head,
        files: vec![RepoSelection { path: path.into(), fingerprint: lines.fingerprint }],
        message: "Library".into(),
    };
    std::fs::write(lib.join(path), "changed after review").unwrap();
    assert!(c.call::<ReposCommit>(commit.clone()).await.is_err());
    std::fs::write(lib.join(path), "library only").unwrap();
    c.call::<ReposCommit>(commit).await.unwrap();
    let after = c.call::<ReposReview>(query.clone()).await.unwrap();
    assert_eq!(after.files.len(), 1);
    assert_eq!(after.files[0].path, "other");
    let app_changes = c.call::<ReposReview>(ReposReviewParams { target: primary, ..query.clone() }).await.unwrap();
    assert_eq!(app_changes.files[0].path, path);
    c.call::<ProjectRemove>(IdParams { id: target.project_id }).await.unwrap();
    assert!(c.call::<ReposReview>(query).await.is_err());
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quick_review_lists_the_same_paths_and_reads_a_single_diff() {
    let mut h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let dir = h.repo("many");
    let project = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let target = RepoTarget { project_id: project.id, path: project.path };
    let id = c.create_thread(create(Some(&target.project_id), Access::AcceptEdits, "hello")).await.unwrap();
    c.open_thread(&id).await.unwrap();
    ev.until_run_ends(&id).await;
    git(&dir, &["mv", "README.md", "renamed file.md"]);
    for n in 0..REVIEW_FILES + 5 {
        std::fs::write(dir.join(format!("file-{n:04}")), "one\ntwo\n").unwrap();
    }
    let query = ReposReviewParams { paths_only: true, id, primary: target.clone(), target };
    let start = std::time::Instant::now();
    let quick = c.call::<ReposReview>(query.clone()).await.unwrap();
    let quick_time = start.elapsed();
    let start = std::time::Instant::now();
    let full = c.call::<ReposReview>(ReposReviewParams { paths_only: false, ..query.clone() }).await.unwrap();
    eprintln!("Review of {} changes: paths {:?}, full {:?}", REVIEW_FILES + 6, quick_time, start.elapsed());
    assert!(quick.truncated && full.truncated);
    assert_eq!(quick.files.len(), REVIEW_FILES);
    assert_eq!(quick.files.len(), full.files.len());
    assert_eq!(quick.files[0].from.as_deref(), Some("README.md"));
    for (a, b) in quick.files.iter().zip(&full.files) {
        assert_eq!((&a.path, &a.from, a.status), (&b.path, &b.from, b.status));
        assert_eq!((a.add, a.del, a.lines), (0, 0, 0));
    }
    assert_eq!(full.files[1].add, 2);
    let lines = c
        .call::<ReposLines>(ReposLinesParams {
            id: query.id,
            primary: query.primary,
            target: query.target,
            branch: quick.branch,
            head: quick.head,
            path: quick.files[1].path.clone(),
            from: 0,
        })
        .await
        .unwrap();
    assert_eq!(lines.total, 3);
    assert_eq!(lines.lines[2].text, "two");
    h.shutdown().await;
}
