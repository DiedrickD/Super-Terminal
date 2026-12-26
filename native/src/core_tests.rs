use super::*;
use crate::store::tests::Scratch;

fn fixture() -> (Scratch, Engine) {
    let tmp = Scratch::new();
    let store = Store::load(tmp.0.clone(), &tmp.0).unwrap();
    let engine = Engine {
        notulis: crate::notulis::Notulis::load(&store.base, true),
        store,
        bin: Some(tmp.0.join("absent.exe")),
        sink: Sink::disconnected(),
        tx: mpsc::channel().0,
        smoke: true,
        version: String::new(),
        news: HashMap::new(),
        attempts: HashMap::new(),
        tabs: HashMap::new(),
        opening: HashMap::new(),
        login: None,
        removing: HashMap::new(),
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
        let mut data = json!({"profile":"default","id":Uuid::new_v4().to_string(),"light":true});
        for kind in [
            "antigravity",
            "claude",
            "antigravity-continue",
            "claude-continue",
            "antigravity-login",
            "claude-login",
            "shell",
        ] {
            data["kind"] = json!(kind);
            assert!(!app.validate_open(&data).unwrap().is_codex());
        }
        for kind in ["codex", "resume", "cmd.exe", "claude --version"] {
            data["kind"] = json!(kind);
            assert!(app.validate_open(&data).is_err());
        }
    }
    app.news.clear();
    app.refresh_all();
    assert_eq!(app.snapshot()["profiles"][0]["status"], "missing");
    assert!(app.queue.is_empty() && app.refreshing.is_empty());
    assert!(app.start_login(&json!({})).is_err());
    assert!(app.remove("unknown".into(), 1, false).is_err());
}

#[test]
fn closing_while_config_is_loading_does_not_leave_a_background_terminal() {
    let (_dir, mut app) = fixture();
    let id = Uuid::new_v4().to_string();
    let cancel = Cancel::default();
    app.opening.insert(
        id.clone(),
        Opening {
            data: json!({"id":id,"profile":"default","kind":"codex"}),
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
    app.finish_open(id, 12, Ok(vec![]));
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
    assert_eq!(app.snapshot()["profiles"].as_array().unwrap().len(), 2);
    app.remove(id.clone(), 1, false).unwrap();
    assert!(cancel.stopped());
    assert!(app.remove(id.clone(), 2, false).is_err());
    app.finish_login(id, Err(anyhow::anyhow!("cancelled")));
    assert!(app.login.is_none() && app.removing.is_empty());
    assert_eq!(app.snapshot()["profiles"].as_array().unwrap().len(), 1);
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
    app.remove(id.clone(), 1, false).unwrap();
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
    assert!(app.remove("default".to_string(), 2, true).is_err());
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
    assert!(app.snapshot()["profiles"][1].get("owner").is_none());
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
