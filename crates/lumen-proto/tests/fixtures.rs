//! Reads every file in `fixtures/protocol/` into its type and writes it back: the JSON must come
//! back unchanged. Every file must be known here, and every method and event must have a file.

use std::{fs, path::PathBuf};

use lumen_proto::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/protocol")
}

fn same<T: Serialize + DeserializeOwned>(name: &str, v: &Value) {
    let typed: T = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{name}: does not read: {e}"));
    let back = serde_json::to_value(&typed).unwrap();
    assert_eq!(&back, v, "{name}: written back differently");
}

fn object(name: &str, v: &Value) -> bool {
    let kind = name.split('.').next().unwrap();
    match kind {
        "engine-info" => same::<EngineInfo>(name, v),
        // THEMES.md
        "theme" => same::<Theme>(name, v),
        "theme-kept" => same::<ThemeKept>(name, v),
        "machine" => same::<Machine>(name, v),
        "agent" => same::<Agent>(name, v),
        "model" => same::<Model>(name, v),
        "project" => same::<Project>(name, v),
        "thread-shell" => same::<ThreadShell>(name, v),
        "attention" => same::<Attention>(name, v),
        "thread-detail" => same::<ThreadDetail>(name, v),
        "entry" => same::<Entry>(name, v),
        "step" => same::<Step>(name, v),
        "plan-row" => same::<PlanRow>(name, v),
        "queued-message" => same::<QueuedMessage>(name, v),
        "pending" => same::<Pending>(name, v),
        "review" => same::<Review>(name, v),
        "review-file" => same::<ReviewFile>(name, v),
        "diff-line" => same::<DiffLine>(name, v),
        "usage" => same::<Usage>(name, v),
        "alert" => same::<Alert>(name, v),
        "alert-settings" => same::<AlertSettings>(name, v),
        "snapshot" => same::<Snapshot>(name, v),
        "engine-file" => same::<EngineFile>(name, v),
        "device" => same::<Device>(name, v),
        "remote-state" => same::<RemoteState>(name, v),
        "relay-state" => same::<RelayState>(name, v),
        "attachment" => same::<Attachment>(name, v),
        "restore" => same::<Restore>(name, v),
        "slash-command" => same::<SlashCommand>(name, v),
        "git-state" => same::<GitState>(name, v),
        "branch" => same::<Branch>(name, v),
        "commit" => same::<Commit>(name, v),
        "saved-prompt" => same::<SavedPrompt>(name, v),
        "search-hit" => same::<SearchHit>(name, v),
        "worktree" => same::<Worktree>(name, v),
        "pull-request" => same::<PullRequest>(name, v),
        "terminal" => same::<Terminal>(name, v),
        "settings" => same::<Settings>(name, v),
        "about" => same::<About>(name, v),
        "acp-agent" => same::<AcpAgent>(name, v),
        "agent-instance" => same::<AgentInstance>(name, v),
        "project-icon" => same::<ProjectIcon>(name, v),
        "memory-note" => same::<MemoryNote>(name, v),
        "project-memory" => same::<ProjectMemory>(name, v),
        "memory-offer" => same::<MemoryOffer>(name, v),
        "push-state" => same::<PushState>(name, v),
        "push-mine" => same::<PushMine>(name, v),
        "push-message" => same::<PushMessage>(name, v),
        // LIVE.md (round 23)
        "live-set" => same::<LiveSet>(name, v),
        "account-state" => same::<AccountState>(name, v),
        "found-computer" => same::<FoundComputer>(name, v),
        "thread-preview" => same::<ThreadPreview>(name, v),
        "preview-check" => same::<PreviewCheck>(name, v),
        // BOTS.md
        "bot" => same::<Bot>(name, v),
        "bot-face" => same::<BotFace>(name, v),
        "bot-watch" => same::<BotWatch>(name, v),
        "bots-state" => same::<BotsState>(name, v),
        "bot-activity" => same::<BotActivity>(name, v),
        "access-notes" => same::<AccessNotes>(name, v),
        "spent" => same::<Spent>(name, v),
        "set-state" => same::<SetState>(name, v),
        "set-member" => same::<SetMember>(name, v),
        "reach" => same::<Reach>(name, v),
        "update-state" => same::<UpdateState>(name, v),
        "update-offer" => same::<UpdateOffer>(name, v),
        "update-download" => same::<UpdateDownload>(name, v),
        "schedule" => same::<Schedule>(name, v),
        "schedule-run" => same::<ScheduleRun>(name, v),
        "schedule-when" => same::<ScheduleWhen>(name, v),
        // AGENTSETUP.md
        "agent-job" => same::<AgentJob>(name, v),
        "agent-plan" => same::<AgentPlan>(name, v),
        // PROTOCOL-2.md, "Spend and budgets"
        "spend-report" => same::<SpendReport>(name, v),
        "thread-spend" => same::<ThreadSpend>(name, v),
        "budget" => same::<Budget>(name, v),
        // HEALTH.md
        "health-state" => same::<HealthState>(name, v),
        "health-run" => same::<HealthRun>(name, v),
        "backup-info" => same::<BackupInfo>(name, v),
        "crash-record" => same::<CrashRecord>(name, v),
        "cli-state" => same::<CliState>(name, v),
        _ => return false,
    }
    true
}

fn method_side<M: Method>(name: &str, side: &str, v: &Value) {
    if side == "params" { same::<M::Params>(name, v) } else { same::<M::Reply>(name, v) }
}

fn method(name: &str, v: &Value) -> bool {
    // method.<name>.<params|reply>[.variant].json
    let rest = name.strip_prefix("method.").unwrap().strip_suffix(".json").unwrap();
    let (m, side) = if let Some(i) = rest.find(".params") {
        (&rest[..i], "params")
    } else if let Some(i) = rest.find(".reply") {
        (&rest[..i], "reply")
    } else {
        return false;
    };
    macro_rules! dispatch {
        ($($ty:ident),+) => {
            match m {
                $(n if n == $ty::NAME => method_side::<$ty>(name, side, v),)+
                _ => return false,
            }
        };
    }
    dispatch!(
        Hello,
        Sync,
        AgentsRefresh,
        ProjectAdd,
        ProjectUpdate,
        ProjectRemove,
        ProjectIconGet,
        ProjectIconSet,
        ThreadCreate,
        ThreadOpen,
        ThreadClose,
        ReposSend,
        ReposReview,
        ReposLines,
        ReposCommit,
        ThreadContext,
        ThreadSend,
        ThreadStop,
        ThreadRetry,
        ThreadUpdate,
        ThreadUnqueue,
        ThreadDelete,
        PendingAnswer,
        ReviewGet,
        ReviewLines,
        ReviewViewed,
        ReviewSend,
        ReviewRevert,
        ReviewStage,
        FilesList,
        FilesRead,
        FilesWrite,
        FilesOpen,
        PathsCheck,
        PathsOpen,
        // GITHUB.md
        GitBranchList,
        GitSwitch,
        GitStashes,
        GitStash,
        GitHistory,
        GitShow,
        GitShowFile,
        GitConflicts,
        GitResolve,
        GitMergeEnd,
        GhPrs,
        GhPr,
        GhPrFile,
        GhPrAct,
        GhIssues,
        GhIssue,
        GhIssueComment,
        GhRepo,
        GhImage,
        GhPeekGet,
        GhStatusGet,
        GhSignInStart,
        GhSignInCancel,
        GhSignOut,
        PrWatchSet,
        ReviewBoardGet,
        ReviewLink,
        PendingGet,
        CloudGet,
        CloudToken,
        CloudOffersGet,
        CloudCreate,
        CloudPowerSet,
        CloudDelete,
        CloudForget,
        CloudRetry,
        CloudSignIn,
        CloudSubscriptionSet,
        CloudRefresh,
        CloudHostKeyGet,
        CloudSetUp,
        DeviceLab,
        MachineInspect,
        MachineQueue,
        MachineUpkeepGet,
        MachineRestart,
        UsageReset,
        UsageRefresh,
        AlertsGet,
        AlertsSet,
        Pair,
        RemoteGet,
        RemoteSet,
        RemotePairStart,
        RemotePairCancel,
        DeviceUpdate,
        DeviceRemove,
        DeviceLeave,
        DeviceTokenSaved,
        ThreadStep,
        ThreadEntries,
        ThreadSteer,
        ThreadRequeue,
        ThreadSendNow,
        ThreadFork,
        ThreadEditResend,
        ThreadRetryWith,
        ThreadExport,
        AttachmentBegin,
        AttachmentChunk,
        AttachmentEnd,
        AttachmentFromPath,
        AttachmentRead,
        ThreadFile,
        FilesSearch,
        PromptsList,
        PromptsPut,
        PromptsRemove,
        SearchThreads,
        ThreadUndo,
        ThreadRestoreUndo,
        ThreadUndoTurn,
        ThreadIsolate,
        ThreadMerge,
        ThreadDiscard,
        GitStateGet,
        GitBranches,
        GitLog,
        GitCommit,
        GitMessage,
        GitPush,
        GitPull,
        PrCreate,
        PrRefresh,
        SettingsGet,
        SettingsSet,
        AcpPut,
        AcpRemove,
        InstancePut,
        InstanceRemove,
        ProgramsFind,
        AgentEnv,
        AgentEnvSet,
        EngineCost,
        TerminalOpen,
        TerminalList,
        TerminalAttach,
        TerminalDetach,
        TerminalWrite,
        TerminalResize,
        TerminalAck,
        TerminalClear,
        TerminalClose,
        MemoryGet,
        MemorySet,
        MemoryPut,
        MemoryRemove,
        MemoryOrder,
        MemoryOfferAnswer,
        InboxDay,
        FolderRename,
        PushRegister,
        PushUnregister,
        PushGet,
        PushDevices,
        AccountGet,
        AccountSignin,
        AccountSigninCancel,
        AccountSignout,
        AccountDelete,
        AccountListSet,
        AccountProfile,
        AccountBusiness,
        AccountRefresh,
        AccountAskFor,
        AccountAskCancel,
        AccountAnswer,
        AccountJoinStart,
        AccountJoinApprove,
        AccountJoinSigned,
        AccountJoinRefuse,
        AccountJoinDismiss,
        SetHistory,
        RemoteRelayNew,
        RemoteLumenRelay,
        RemoteTailscale,
        SetRoutes,
        PreviewSet,
        PreviewCheckNow,
        PreviewOpen,
        PreviewClose,
        PreviewFetch,
        PreviewMore,
        PreviewWsOpen,
        PreviewWsSend,
        PreviewWsClose,
        PreviewWatch,
        PreviewAnswer,
        McpDiscover,
        McpApps,
        McpRevoke,
        McpAttach,
        McpList,
        McpPut,
        McpRemove,
        McpCheck,
        LiveGet,
        BotsGet,
        BotsPut,
        BotsRemove,
        BotsPause,
        BotSend,
        BotMention,
        BotFresh,
        BotActivityGet,
        BotSearch,
        BotSecret,
        BotSay,
        BotCall,
        SetGet,
        SetKey,
        SetPqKey,
        SetJoin,
        SetAnswer,
        SetFolders,
        SetMachine,
        RemotePairGuest,
        SetAsk,
        UpdateGet,
        UpdateSet,
        UpdateCheck,
        UpdateApply,
        UpdateSeen,
        UpdateReport,
        UpdateDownloadGet,
        ScheduleList,
        ScheduleCreate,
        ScheduleUpdate,
        SchedulePause,
        ScheduleRemove,
        ScheduleRunNow,
        ScheduleRuns,
        ScheduleNext,
        ChannelLumi,
        ChannelGet,
        ChannelPut,
        ChannelRemove,
        HookList,
        HookCreate,
        HookUpdate,
        HookRemove,
        BotRepos,
        AgentPlanGet,
        AgentInstall,
        AgentUpdate,
        AgentSignIn,
        AgentInput,
        AgentStop,
        AgentJobs,
        AgentPath,
        AgentAutoUpdate,
        AgentCheckLatest,
        SpendGet,
        SpendThread,
        SpendBudget,
        SpendOutsideSet,
        HealthGet,
        HealthCheckRun,
        HealthRepair,
        HealthSet,
        HealthReportGet,
        HealthClearCrashes,
        BackupMake,
        BackupLookGet,
        BackupRestore,
        BackupReset,
        BackupSave,
        BackupImport,
        EngineRestart,
        CliPath,
        ProjectHome,
        ProjectHomeSet,
        ProjectClone,
        ProjectMake,
        ProjectJobs,
        ProjectJobStop,
        ProjectScripts,
        ProjectSuggested,
        ProjectRun,
        ProjectGrants,
        ProjectGrantRemove,
        ProjectFromThread,
        ProjectMovePlanGet,
        ProjectMove,
        ProjectReceive,
        SideOpen,
        SideList,
        SideOpinion,
        SideRemove,
        ThreadGist,
        ImportSources,
        ImportPlanGet,
        ImportStart,
        ImportStop,
        ThemeList,
        ThemeFont,
        ThemeIconsGet,
        // ADDONS.md (round 19)
        AddonsList,
        AddonFilesGet,
        AddonCheck,
        AddonInstall,
        AddonWrite,
        AddonAllow,
        AddonEnable,
        AddonRevoke,
        AddonRemove,
        AddonExport,
        AddonSecret,
        AddonCall,
        AddonFetch,
        AddonStorage,
        AddonPost,
        AddonsExamples,
        AddonExampleInstall,
        AddonThreads,
        AddonThreadRead,
        AddonManage,
        AddonKeep,
        ThemeGet,
        ThemeSave,
        ThemeDelete,
        ThemeRestore,
        ThemeUse,
        ThemeReport,
        ThreadComment,
        PetList,
        PetSave,
        PetDelete,
        PetDraw,
        ComputerGet,
        ComputerSet,
        ComputerStop,
        ComputerPermOpen
    );
    true
}

fn event(name: &str, v: &Value) {
    let frame: EventFrame = serde_json::from_value(v.clone()).unwrap();
    let typed = Event::try_from(frame.clone()).unwrap_or_else(|e| panic!("{name}: does not read: {e}"));
    assert!(!matches!(typed, Event::Unknown { .. }), "{name}: not a known event");
    assert_eq!(typed.name(), frame.event);
    let back: Value = serde_json::from_str(&typed.to_frame_json(frame.seq)).unwrap();
    assert_eq!(&back, v, "{name}: written back differently");
}

fn frame(name: &str, v: &Value) {
    let text = v.to_string();
    if name.starts_with("frame.request") {
        same::<RequestFrame>(name, v);
    } else {
        match ServerFrame::parse(&text).unwrap() {
            ServerFrame::Reply(r) => assert_eq!(&serde_json::to_value(&r).unwrap(), v, "{name}"),
            ServerFrame::Event(_) => panic!("{name}: read as an event"),
        }
    }
}

#[test]
fn every_fixture_round_trips() {
    let mut names: Vec<String> = fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    assert!(names.len() > 90, "fixtures missing: {}", names.len());
    let mut methods_seen = std::collections::BTreeSet::new();
    let mut events_seen = std::collections::BTreeSet::new();
    for name in &names {
        let v: Value = serde_json::from_str(&fs::read_to_string(dir().join(name)).unwrap())
            .unwrap_or_else(|e| panic!("{name}: not JSON: {e}"));
        if let Some(rest) = name.strip_prefix("method.") {
            assert!(method(name, &v), "{name}: no such method");
            let m = &rest[..rest.find(".params").or(rest.find(".reply")).unwrap()];
            let side = if name.contains(".params") { "params" } else { "reply" };
            methods_seen.insert(format!("{m}.{side}"));
        } else if name.starts_with("event.") {
            event(name, &v);
            events_seen.insert(v["event"].as_str().unwrap().to_string());
        } else if name.starts_with("frame.") {
            frame(name, &v);
        } else {
            assert!(object(name, &v), "{name}: unknown fixture");
        }
    }
    for m in METHOD_NAMES {
        assert!(methods_seen.contains(&format!("{m}.params")), "no params fixture for {m}");
        assert!(methods_seen.contains(&format!("{m}.reply")), "no reply fixture for {m}");
    }
    for e in EVENT_NAMES {
        assert!(events_seen.contains(*e), "no fixture for event {e}");
    }
}

#[test]
fn unknown_fields_and_values_are_tolerated() {
    let t = dir().join("tolerant");
    let read = |n: &str| -> Value { serde_json::from_str(&fs::read_to_string(t.join(n)).unwrap()).unwrap() };

    let s: ThreadShell = serde_json::from_value(read("thread-shell.json")).unwrap();
    assert_eq!(s.run, RunState::Unknown);
    assert_eq!(s.access, Access::Unknown);
    assert_eq!(s.attention.kind, AttentionKind::Unknown);

    let e: Entry = serde_json::from_value(read("entry.agent.json")).unwrap();
    let Entry::Agent(a) = e else { panic!("not an agent entry") };
    assert_eq!(a.state, AgentEntryState::Unknown);
    assert_eq!(a.steps[0].kind, StepKind::Unknown);
    assert_eq!(a.steps[0].state, StepState::Unknown);
    assert_eq!(a.plan.unwrap()[0].state, PlanState::Unknown);

    let e: Entry = serde_json::from_value(read("entry.unknown-type.json")).unwrap();
    assert_eq!(e, Entry::Unknown);
    let p: Pending = serde_json::from_value(read("pending.unknown-type.json")).unwrap();
    assert_eq!(p, Pending::Unknown);

    let a: Agent = serde_json::from_value(read("agent.json")).unwrap();
    assert_eq!(a.access.full_access, AccessKind::Unknown);
    assert_eq!(a.problem, Some(AgentProblem::Unknown));
    assert_eq!(a.can, vec![AgentAbility::Unknown, AgentAbility::Steer]);

    let f: EventFrame = serde_json::from_value(read("event.unknown.json")).unwrap();
    assert!(matches!(Event::try_from(f).unwrap(), Event::Unknown { .. }));

    let r: ReviewFile = serde_json::from_value(read("review-file.json")).unwrap();
    assert_eq!(r.status, FileStatus::Unknown);
    let d: Device = serde_json::from_value(read("device.json")).unwrap();
    assert_eq!(d.os, DeviceOs::Unknown);
    let u: Usage = serde_json::from_value(read("usage.json")).unwrap();
    assert_eq!(u.windows[0].name, UsageWindowName::Unknown);
}

#[test]
fn absent_optionals_are_left_out() {
    let s = Step::new("s-1".into(), StepKind::Think, 1);
    assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"id":"s-1","kind":"think","state":"running","startedAt":1}"#);
    assert_eq!(serde_json::to_string(&Empty {}).unwrap(), "{}");
}
