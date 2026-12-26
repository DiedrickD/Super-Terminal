use super::*;
use crate::{
    launcher::{Action, Agent},
    store::tests::Scratch,
};

fn ready() -> HashMap<String, Value> {
    HashMap::from([(
        "default".into(),
        json!({"status":"ready","email":"test@example.org"}),
    )])
}
fn configured(base: &Path) -> Notulis {
    let mut notes = Notulis::load(base, true);
    notes
        .configure(
            &json!({"account":"default","model":"custom-test","effort":"high","desktop":true}),
            &ready(),
            &Sink::disconnected(),
        )
        .unwrap();
    notes
}
fn task(topic: &str, id: &str) -> Task {
    Task {
        topic: topic.into(),
        tab: "tab".into(),
        source: "Codex".into(),
        turn: Turn::new("thread", id, "prompt", "answer").unwrap(),
        at: codex::now(),
    }
}
fn running(task: Task) -> Running {
    Running {
        key: Uuid::new_v4(),
        task,
        cancel: Cancel::default(),
    }
}

#[test]
fn disabled_sources_and_logins_never_register() {
    let dir = Scratch::new();
    let mut notes = Notulis::load(&dir.0, true);
    assert!(
        notes
            .register(Kind::Codex, "tab", "default")
            .unwrap()
            .is_none()
    );
    for config in [
        json!({"account":"absent"}),
        json!({"account":"default","model":"--xyz"}),
        json!({"account":"default","effort":"high --help"}),
    ] {
        assert!(
            notes
                .configure(&config, &ready(), &Sink::disconnected())
                .is_err()
        );
    }
    let mut notes = configured(&dir.0);
    for kind in [
        Kind::Shell,
        Kind::Agent(Agent::Claude, Action::Start),
        Kind::Agent(Agent::Antigravity, Action::Start),
        Kind::Agent(Agent::Claude, Action::Login),
    ] {
        assert!(notes.register(kind, "t", "default").unwrap().is_none());
    }
    assert!(
        notes
            .register(Kind::Resume, "tab", "default")
            .unwrap()
            .is_some()
    );
}
#[test]
fn incoming_turns_are_ordered_and_deduplicated_even_when_a_tab_closes() {
    let dir = Scratch::new();
    let store = Store::load(dir.0.clone(), &dir.0).unwrap();
    let mut notes = configured(&dir.0);
    notes.register(Kind::Codex, "a", "default").unwrap();
    notes.register(Kind::Resume, "b", "default").unwrap();
    for (tab, at, id) in [(0, 20, "two"), (1, 10, "one"), (1, 30, "one")] {
        store::write_file(
            &notes.inboxes[tab].dir.join(format!("{at}-x.json")),
            &task("session", id).turn,
        )
        .unwrap();
    }
    assert!(notes.collect(&store, &HashMap::new()));
    assert!(notes.inboxes.is_empty());
    assert_eq!(notes.queue.len(), 2);
    assert_eq!(notes.queue[0].turn.id, "one");
    assert_eq!(notes.queue[1].turn.id, "two");
}
#[test]
fn only_context_of_same_conversation_survives_restart_and_clear_cancels_late_writes() {
    let dir = Scratch::new();
    let mut notes = configured(&dir.0);
    let sink = Sink::disconnected();
    for (topic, id, summary) in [
        ("a", "1", Some("first")),
        ("b", "1", Some("other")),
        ("a", "2", None),
    ] {
        let run = running(task(topic, id));
        let key = run.key;
        notes.active = Some(run);
        assert!(!notes.enqueue(task(topic, id)));
        notes.finish(key, summary.map(String::from), &sink);
        assert!(!notes.enqueue(task(topic, id)));
    }
    drop(notes);
    let mut notes = Notulis::load(&dir.0, true);
    assert_eq!(notes.context("a"), "first\nanswer");
    assert_eq!(notes.context("b"), "other");
    assert!(notes.context("c").is_empty());
    assert_eq!(notes.book.config.model, "custom-test");
    assert!(notes.book.notes[0].fallback);
    assert!(notes.state(false).get("notes").is_none());
    assert_eq!(notes.state(true)["notes"][0]["summary"], "answer");
    let run = running(task("c", "3"));
    let cancel = run.cancel.clone();
    let key = run.key;
    notes.active = Some(run);
    notes.clear(&sink).unwrap();
    assert!(cancel.stopped());
    notes.finish(key, Some("late".into()), &sink);
    assert!(Notulis::load(&dir.0, true).book.notes.is_empty());
}
#[test]
fn removing_the_chosen_account_cancels_pending_work_and_unregisters_tabs() {
    let dir = Scratch::new();
    let mut notes = configured(&dir.0);
    notes.register(Kind::Codex, "x", "default").unwrap();
    let job = running(task("a", "1"));
    let cancel = job.cancel.clone();
    notes.active = Some(job);
    notes.enqueue(task("b", "2"));
    let sink = Sink::disconnected();
    notes.before_remove("unrelated", &sink).unwrap();
    assert!(!cancel.stopped());
    notes.before_remove("default", &sink).unwrap();
    assert!(cancel.stopped());
    assert!(notes.queue.is_empty() && notes.inboxes.is_empty());
    assert!(Notulis::load(&dir.0, true).book.config.account.is_empty());
}
#[test]
fn worker_receives_only_prompt_answer_and_previous_summary() {
    let turn = Turn::new("secret-thread-id", "id", "alfa", "beta").unwrap();
    let msg = worker::request(&turn, "gamma");
    for item in ["alfa", "beta", "gamma", "Pertanyaan"] {
        assert!(msg.contains(item))
    }
    assert!(!msg.contains("secret-thread-id"));
    let long = "🎯".repeat(40000);
    assert!(clip(&long, 100).chars().count() < 110);
}

#[test]
#[ignore = "Uses quota for one synthetic turn on the explicitly selected CODEX_HOME"]
fn live_notulis_example() {
    let home = PathBuf::from(std::env::var_os("CODEX_HOME").expect("Set CODEX_HOME explicitly"));
    let turn=Turn::new("sample","sample",
        "Tambahkan filter kota ke laporan. Apakah kolom telepon sudah disetujui?",
        "Filter kota sudah diterapkan dan tiga tes lulus. Persetujuan kolom telepon belum diterima.").unwrap();
    let result = worker::run(
        &codex::find().unwrap(),
        &home,
        &Config::default(),
        &turn,
        "Pengguna memilih format CSV. Berkas harus memakai UTF-8.",
        &Cancel::default(),
    )
    .unwrap();
    println!("{result}");
    assert!(result.contains("CSV") && result.to_lowercase().contains("telepon"));
}
