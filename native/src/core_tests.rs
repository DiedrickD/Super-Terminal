use super::*;
use crate::store::tests::Scratch;

fn fixture() -> (Scratch, Engine) {
    let tmp = Scratch::new();
    let store = Store::load(tmp.0.clone(), &tmp.0).unwrap();
    let engine = Engine {
        signals: Signals::load(&store.base),
        journal: Arc::default(),
        proof: Proof::load(&store.base),
        used: HashSet::new(),
        again: false,
        recheck: HashSet::new(),
        told: HashSet::new(),
        handoffs: vec![],
        reminder: Instant::now(),
        asked: HashMap::new(),
        tools: HashMap::new(),
        warming: false,
        digest: Digest::load(&store.base),
        job: None,
        work: Work::load(&store.base, &store.user),
        shown: Value::Null,
        cache: Arc::default(),
        scanning: false,
        next_scan: Instant::now(),
        alerts: vec![],
        phone: Phone::new(),
        mobile: Mobile::load(&store.base),
        visible: String::new(),
        target: None,
        found: None,
        fresh: HashSet::new(),
        store,
        bin: Some(tmp.0.join("absent.exe")),
        sink: Sink::disconnected(),
        tx: mpsc::channel().0,
        smoke: true,
        version: String::new(),
        news: HashMap::new(),
        quota: HashMap::new(),
        attempts: HashMap::new(),
        tabs: HashMap::new(),
        opening: HashMap::new(),
        login: None,
        removing: HashMap::new(),
        keep: HashSet::new(),
        refreshing: HashMap::new(),
        queue: VecDeque::new(),
        dirty: None,
        auto_check: Instant::now(),
        connected: false,
    };
    (tmp, engine)
}
fn sample() -> Profile {
    Profile {
        id: Uuid::new_v4().to_string(),
        name: "Profil uji".into(),
        manual_date: "2027-05-05".into(),
        owner: "previous".into(),
        ..Default::default()
    }
}

#[test]
fn additional_terminals_do_not_require_codex_or_chatgpt() {
    let (_dir, mut app) = fixture();
    for status in ["checking", "signedOut", "other", "offline", "missing"] {
        if status == "missing" {
            app.bin = None;
        }
        app.news.insert("default".into(), json!({"status":status}));
        for kind in [
            "agent",
            "antigravity-login",
            "claude-login",
            "claude",
            "shell",
        ] {
            let account = if kind.starts_with("claude") {
                "claude"
            } else {
                "antigravity"
            };
            let id = Uuid::new_v4().to_string();
            let data = json!({"account":account,"id":id,"kind":kind});
            assert!(!app.plan(&data).unwrap().kind.is_codex());
        }
        for kind in ["agent", "codex", "claude", "cmd.exe", "claude --version"] {
            let data = json!({"account":"default","id":Uuid::new_v4().to_string(),"kind":kind});
            // Codex itself reports a slow check or a lost connection better than a refusal.
            let known = matches!(kind, "agent" | "codex");
            let open = known && matches!(status, "checking" | "offline");
            assert_eq!(app.plan(&data).is_ok(), open, "{status} {kind}");
        }
    }
    app.news.clear();
    app.refresh_all();
    assert_eq!(app.snapshot()["accounts"][0]["status"], "missing");
    assert!(app.queue.is_empty() && app.refreshing.is_empty());
    assert_eq!(app.snapshot()["accounts"].as_array().unwrap().len(), 3);
    assert!(app.start_login(&json!({})).is_err());
    assert!(app.remove("unknown".into(), 1, false, false).is_err());
}

#[test]
fn closing_while_config_is_loading_does_not_leave_a_background_terminal() {
    let (_dir, mut app) = fixture();
    let id = Uuid::new_v4().to_string();
    let cancel = Cancel::default();
    app.opening.insert(
        id.clone(),
        Opening {
            data: json!({"id":id,"account":"default","kind":"codex"}),
            account: "default".into(),
            reply: 12,
            dir: app.store.config.folder.clone(),
            cancel: cancel.clone(),
        },
    );
    app.call(Call {
        id: 13,
        method: "close".into(),
        data: json!(id),
    })
    .unwrap();
    assert!(cancel.stopped());
    app.finish_open(id, 12, Ok(Ready::default()));
    assert!(app.opening.is_empty() && app.tabs.is_empty());
}

#[test]
fn choosing_a_ready_profile_and_checking_quota_do_not_launch_a_tab() {
    let (_dir, mut app) = fixture();
    let p = sample();
    let id = p.id.clone();
    app.store.config.profiles.push(p);
    app.identity(
        &id,
        json!({"status":"ready","email":"test@example.invalid"}),
    );
    app.checked(id.clone(), Ok(json!({"status":"ready"})));
    app.call(Call {
        id: 1,
        method: "choose".into(),
        data: json!(id),
    })
    .unwrap();
    assert_eq!(app.store.config.active, id);
    assert_eq!(app.running(&id), 0);
    assert!(app.opening.is_empty());
}

#[test]
fn removing_an_unfinished_login_discards_the_draft_only() {
    let (_dir, mut app) = fixture();
    let original = fs::read(&app.store.file).unwrap();
    let p = sample();
    let id = p.id.clone();
    let cancel = Cancel::default();
    app.login = Some(Login {
        id: id.clone(),
        draft: Some(p),
        cancel: cancel.clone(),
        cancel_reply: None,
    });
    assert_eq!(app.snapshot()["accounts"].as_array().unwrap().len(), 4);
    app.remove(id.clone(), 1, false, false).unwrap();
    assert!(cancel.stopped());
    assert!(app.remove(id.clone(), 2, false, false).is_err());
    app.finish_login(id, Err(anyhow::anyhow!("cancelled")));
    assert!(app.login.is_none() && app.removing.is_empty());
    assert_eq!(app.snapshot()["accounts"].as_array().unwrap().len(), 3);
    assert_eq!(fs::read(&app.store.file).unwrap(), original);
}
#[test]
fn quota_check_is_cancelled_before_logout_and_cannot_reinsert_a_removed_account() {
    let (_dir, mut app) = fixture();
    let p = sample();
    let id = p.id.clone();
    app.store.config.profiles.push(p);
    app.store.config.active = id.clone();
    let check = Cancel::default();
    app.refreshing.insert(id.clone(), check.clone());
    app.remove(id.clone(), 1, false, false).unwrap();
    assert!(check.stopped());
    app.identity(
        &id,
        json!({"status":"ready","email":"test@example.invalid"}),
    );
    assert!(!app.news.contains_key(&id));
    app.refreshing.remove(&id);
    app.finish_logout(id.clone(), Ok(()));
    app.identity(
        &id,
        json!({"status":"ready","email":"test@example.invalid"}),
    );
    assert!(!app.news.contains_key(&id));
    assert_eq!(app.store.config.active, "default");
    assert_eq!(app.store.config.profiles.len(), 1);
    assert!(app.remove("default".to_string(), 2, true, false).is_err());
}
#[test]
fn signing_out_keeps_builtin_and_extra_profiles() {
    let (_dir, mut app) = fixture();
    let p = sample();
    let extra = p.id.clone();
    app.store.config.profiles.push(p);
    let builtin = ["default", "claude", "antigravity"].map(String::from);
    for id in builtin.into_iter().chain([extra.clone()]) {
        app.news.insert(id.clone(), json!({"status":"ready"}));
        let check = Cancel::default();
        app.refreshing.insert(id.clone(), check.clone());
        app.remove(id.clone(), 1, false, true).unwrap();
        assert!(check.stopped());
        app.finish_logout(id.clone(), Ok(()));
        assert_eq!(app.news[&id]["status"], "signedOut");
        assert!(app.removing.is_empty() && app.keep.is_empty());
    }
    assert!(app.store.index(&extra).is_ok());
}
#[test]
fn logout_clears_only_the_target_session_and_cached_quota() {
    let (_dir, mut app) = fixture();
    let id = String::from("claude");
    app.fresh.insert(id.clone());
    app.recheck.insert(id.clone());
    app.news.insert(
        id.clone(),
        json!({"status":"ready","email":"old@example.invalid"}),
    );
    app.keep_quota(id.clone(), json!("old@example.invalid"), json!({}));
    app.keep_quota("other".into(), json!("other@example.invalid"), json!({}));
    app.removing.insert(id.clone(), 1);
    app.keep.insert(id.clone());
    app.finish_logout(id.clone(), Ok(()));
    assert_eq!(app.news[&id], json!({"status":"signedOut"}));
    assert!(!app.fresh.contains(&id) && !app.recheck.contains(&id));
    assert!(!app.quota.contains_key(&id) && app.quota.contains_key("other"));
    let saved = fs::read(app.store.base.join("claude-quota.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&saved).unwrap(),
        json!(app.quota)
    );
}
#[test]
fn failed_logout_keeps_the_profile_and_its_history() {
    let (_dir, mut app) = fixture();
    let p = sample();
    let id = p.id.clone();
    let home = app.store.home(&id).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("history.jsonl"), "history").unwrap();
    app.store.config.profiles.push(p);
    app.store.save().unwrap();
    let original = fs::read(&app.store.file).unwrap();
    app.removing.insert(id.clone(), 3);
    app.finish_logout(id.clone(), Err(anyhow::anyhow!("offline")));
    assert!(app.store.index(&id).is_ok());
    assert_eq!(fs::read(&app.store.file).unwrap(), original);
    assert_eq!(
        fs::read_to_string(home.join("history.jsonl")).unwrap(),
        "history"
    );
}
#[test]
fn owner_changes_clear_only_the_affected_manual_date() {
    let (_dir, mut app) = fixture();
    let p = sample();
    let id = p.id.clone();
    app.store.config.profiles.push(p);
    app.store.config.profiles.push(sample());
    app.identity(
        &id,
        json!({"status":"ready","email":"other@example.invalid"}),
    );
    app.flush();
    assert!(app.store.config.profiles[1].manual_date.is_empty());
    assert_eq!(app.store.config.profiles[2].manual_date, "2027-05-05");
    assert!(
        !fs::read_to_string(&app.store.file)
            .unwrap()
            .contains("other@example.invalid")
    );
    assert!(app.snapshot()["accounts"][1].get("owner").is_none());
}
#[test]
fn refresh_queue_prioritises_the_selected_account_without_duplicates() {
    let (_dir, mut app) = fixture();
    let id = Uuid::new_v4().to_string();
    app.enqueue("default".to_owned(), false);
    app.enqueue(id.clone(), false);
    app.enqueue(id.clone(), true);
    assert_eq!(app.queue.len(), 2);
    assert_eq!(app.queue.front(), Some(&id));
}

fn conversation(provider: Provider, account: &str, id: &str, cwd: &Path) -> Session {
    Session {
        provider,
        account: account.into(),
        id: id.into(),
        cwd: cwd.into(),
        start: cwd.into(),
        goal: "tujuan".into(),
        prompts: vec!["prompt".into()],
        touched: vec![],
        recap: String::new(),
        answer: "jawaban".into(),
        answered: true,
        at: codex::now(),
        file: cwd.join("t.jsonl"),
    }
}
#[test]
fn resuming_uses_the_account_and_folder_that_own_the_conversation() {
    let (dir, mut app) = fixture();
    let repo = dir.0.join("repo");
    fs::create_dir(&repo).unwrap();
    let account = app
        .add_account(&json!({"provider":"claude","name":"Kerja"}))
        .unwrap();
    app.work.update(vec![
        conversation(Provider::Claude, &account, "satu", &repo),
        conversation(Provider::Codex, "default", "dua", &repo),
    ]);
    let id = Uuid::new_v4().to_string();
    let mut data = json!({"id":id,"account":account,"kind":"agent","session":"claude:satu"});
    let plan = app.plan(&data).unwrap();
    assert_eq!(plan.dir, repo);
    assert_eq!(plan.session.as_deref(), Some("satu"));
    assert!(plan.source.is_none());
    // Another account continues from a packet instead.
    data["session"] = json!("codex:dua");
    data["model"] = json!("opus");
    let plan = app.plan(&data).unwrap();
    assert!(plan.session.is_none() && plan.kind == Kind::Agent(Agent::Claude, Action::Start));
    assert_eq!(plan.source.as_ref().unwrap().id, "dua");
    assert_eq!(
        (plan.dir.clone(), plan.model.as_str()),
        (repo.clone(), "opus")
    );
    let text = app.packet(plan.source.as_ref().unwrap(), &plan.dir)();
    assert!(text.contains("jawaban") && text.contains("prompt"));
    data["model"] = json!("--help");
    assert!(app.plan(&data).is_err());
    let gone = conversation(Provider::Claude, &account, "tiga", &dir.0.join("hilang"));
    app.work.update(vec![gone]);
    let mut data = json!({"id":id,"account":account,"kind":"agent","session":"claude:tiga"});
    assert!(app.plan(&data).unwrap().source.is_some());
    data["session"] = json!("claude:tidak-ada");
    assert!(app.plan(&data).is_err());
    let data = json!({"id":id,"account":"claude","kind":"agent","folder":"C:\\Windows"});
    assert!(app.plan(&data).is_err());
}
#[test]
fn new_accounts_are_selected_only_after_signing_in() {
    let (_dir, mut app) = fixture();
    assert!(app.add_account(&json!({"provider":"antigravity"})).is_err());
    let id = app.add_account(&json!({"provider":"claude"})).unwrap();
    assert_eq!(app.store.config.profiles[1].name, "Claude Code 1");
    assert_eq!(app.store.config.claude, "claude");
    app.checked(id.clone(), Ok(json!({"status":"signedOut"})));
    assert_eq!(app.store.config.claude, "claude");
    app.checked(id.clone(), Ok(json!({"status":"ready"})));
    assert_eq!(app.store.config.claude, id);
    assert_eq!(app.store.config.active, "default");
    app.removing.insert(id.clone(), 1);
    app.finish_logout(id, Ok(()));
    assert_eq!(app.store.config.claude, "claude");
    assert!(app.remove("claude".into(), 1, false, false).is_err());
}
#[test]
fn api_accounts_are_configured_for_keys_and_rejected_drafts_disappear() {
    let (_dir, mut app) = fixture();
    let id = app
        .add_account(&json!({"provider":"codex","api":true}))
        .unwrap();
    let config = fs::read_to_string(app.store.home(&id).unwrap().join("config.toml")).unwrap();
    assert!(config.contains("forced_login_method = \"api\""));
    assert!(app.store.api(&id));
    app.handle(Event::KeyLogin(id.clone(), Err(anyhow::anyhow!("ditolak"))));
    assert!(app.store.index(&id).is_err());
}

#[test]
fn conversations_are_opened_again_only_once() {
    let (dir, _app) = fixture();
    let file = dir.0.join("lanjut.json");
    assert!(again(&dir.0).is_empty());
    fs::write(&file, r#"["claude:a","codex:b"]"#).unwrap();
    assert_eq!(again(&dir.0), ["claude:a", "codex:b"]);
    assert!(!file.exists() && again(&dir.0).is_empty());
    fs::write(&file, "rusak").unwrap();
    assert!(again(&dir.0).is_empty() && !file.exists());
}
