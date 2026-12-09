//! Tauri shell: managed state plus one thin command per user action. All behavior lives
//! in `meeting-core`'s `Service`; commands only lock it, pass the current time, and return.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use meeting_core::{
    AppError, GradeDto, HeadcountInput, HomeSummary, JsonStore, MeetingDto, Service, TotalsDto,
    Uuid,
};
use tauri::{Manager, Runtime, State};

/// Shared application state, guarded by a mutex because commands may run on any thread.
pub struct AppState(Mutex<Service>);

impl AppState {
    pub fn new(service: Service) -> Self {
        Self(Mutex::new(service))
    }

    fn service(&self) -> MutexGuard<'_, Service> {
        // A panic in another command must not make every later command panic too; the
        // service applies each change transactionally, so its state is still consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

// ----- settings -----

#[tauri::command]
fn list_grades(state: State<'_, AppState>) -> Vec<GradeDto> {
    state.service().list_grades()
}

#[tauri::command]
fn add_grade(state: State<'_, AppState>, name: String, rate: String) -> Result<GradeDto, AppError> {
    state.service().add_grade(&name, &rate)
}

#[tauri::command]
fn update_grade(
    state: State<'_, AppState>,
    id: Uuid,
    name: String,
    rate: String,
) -> Result<GradeDto, AppError> {
    state.service().update_grade(id, &name, &rate)
}

#[tauri::command]
fn delete_grade(state: State<'_, AppState>, id: Uuid) -> Result<(), AppError> {
    state.service().delete_grade(id)
}

// ----- meetings -----

#[tauri::command]
fn start_meeting(
    state: State<'_, AppState>,
    name: String,
    notes: String,
    headcount: Vec<HeadcountInput>,
) -> Result<MeetingDto, AppError> {
    state
        .service()
        .start_meeting(&name, &notes, &headcount, now_ms())
}

#[tauri::command]
fn adjust_headcount(
    state: State<'_, AppState>,
    id: Uuid,
    grade_id: Uuid,
    delta: i32,
) -> Result<MeetingDto, AppError> {
    state
        .service()
        .adjust_headcount(id, grade_id, delta, now_ms())
}

#[tauri::command]
fn pause_meeting(state: State<'_, AppState>, id: Uuid) -> Result<MeetingDto, AppError> {
    state.service().pause_meeting(id, now_ms())
}

#[tauri::command]
fn resume_meeting(state: State<'_, AppState>, id: Uuid) -> Result<MeetingDto, AppError> {
    state.service().resume_meeting(id, now_ms())
}

#[tauri::command]
fn finish_meeting(state: State<'_, AppState>, id: Uuid) -> Result<MeetingDto, AppError> {
    state.service().finish_meeting(id, now_ms())
}

#[tauri::command]
fn set_notes(state: State<'_, AppState>, id: Uuid, notes: String) -> Result<(), AppError> {
    state.service().set_notes(id, &notes)
}

/// Polled by the UI about every 250 ms while a meeting is running.
#[tauri::command]
fn get_active_totals(state: State<'_, AppState>) -> Option<TotalsDto> {
    state.service().active_totals(now_ms())
}

#[tauri::command]
fn get_active_meeting(state: State<'_, AppState>) -> Option<MeetingDto> {
    state.service().active_meeting(now_ms())
}

#[tauri::command]
fn get_meeting(state: State<'_, AppState>, id: Uuid) -> Result<MeetingDto, AppError> {
    state.service().get_meeting(id, now_ms())
}

#[tauri::command]
fn get_home_summary(state: State<'_, AppState>) -> HomeSummary {
    state.service().home_summary(now_ms())
}

/// Why stored data could not be loaded, if it could not; the UI shows this as a banner.
#[tauri::command]
fn get_storage_error(state: State<'_, AppState>) -> Option<String> {
    state.service().load_error().map(str::to_owned)
}

/// Registers every command. Shared by the real app and the mock-runtime tests.
fn with_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        list_grades,
        add_grade,
        update_grade,
        delete_grade,
        start_meeting,
        adjust_headcount,
        pause_meeting,
        resume_meeting,
        finish_meeting,
        set_notes,
        get_active_totals,
        get_active_meeting,
        get_meeting,
        get_home_summary,
        get_storage_error,
    ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    with_commands(tauri::Builder::default())
        .setup(|app| {
            let data_file = app.path().app_data_dir()?.join("data.json");
            let service = Service::load(Box::new(JsonStore::new(data_file)));
            app.manage(AppState::new(service));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    //! Drives the real command handlers through Tauri's mock IPC, so command names,
    //! camelCase argument mapping and error serialization are exercised as the frontend
    //! will use them.

    use super::*;
    use meeting_core::MemoryStore;
    use serde_json::{Value, json};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    struct Harness {
        // keeps the app alive for the webview
        _app: tauri::App<MockRuntime>,
        webview: WebviewWindow<MockRuntime>,
    }

    impl Harness {
        fn new(service: Service) -> Self {
            let app = with_commands(mock_builder())
                .manage(AppState::new(service))
                .build(mock_context(noop_assets()))
                .expect("build mock app");
            let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
                .build()
                .expect("build mock window");
            Self { _app: app, webview }
        }

        fn empty() -> Self {
            Self::new(Service::load(Box::new(MemoryStore::default())))
        }

        /// Invokes a command with a JSON args object; Ok is the JSON result, Err the JSON error.
        fn invoke(&self, cmd: &str, args: Value) -> Result<Value, Value> {
            let body = tauri::ipc::InvokeBody::Json(args);
            get_ipc_response(
                &self.webview,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: "tauri://localhost".parse().unwrap(),
                    body,
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.to_string(),
                },
            )
            .map(|b| b.deserialize::<Value>().unwrap())
        }

        fn ok(&self, cmd: &str, args: Value) -> Value {
            self.invoke(cmd, args)
                .unwrap_or_else(|e| panic!("{cmd} failed: {e}"))
        }
    }

    #[test]
    fn settings_commands_work_with_camel_case_ipc() {
        let h = Harness::empty();
        assert_eq!(h.ok("list_grades", json!({})), json!([]));

        let senior = h.ok("add_grade", json!({"name": "Senior", "rate": "135.50"}));
        assert_eq!(senior["name"], "Senior");
        assert_eq!(senior["rateCents"], 13_550);
        let id = senior["id"].clone();

        let updated = h.ok(
            "update_grade",
            json!({"id": id, "name": "Senior", "rate": "140"}),
        );
        assert_eq!(updated["rateCents"], 14_000);
        assert_eq!(h.ok("list_grades", json!({})).as_array().unwrap().len(), 1);

        h.ok("delete_grade", json!({"id": id}));
        assert_eq!(h.ok("list_grades", json!({})), json!([]));
    }

    #[test]
    fn invalid_settings_input_returns_structured_errors() {
        let h = Harness::empty();
        let err = h
            .invoke("add_grade", json!({"name": "X", "rate": "abc"}))
            .unwrap_err();
        assert_eq!(err["kind"], "invalid_rate");
        assert!(err["message"].as_str().unwrap().len() > 3);

        let err = h
            .invoke("add_grade", json!({"name": " ", "rate": "1"}))
            .unwrap_err();
        assert_eq!(err["kind"], "blank_grade_name");

        h.ok("add_grade", json!({"name": "Senior", "rate": "120"}));
        let err = h
            .invoke("add_grade", json!({"name": "senior", "rate": "1"}))
            .unwrap_err();
        assert_eq!(err["kind"], "duplicate_grade_name");
        assert_eq!(h.ok("list_grades", json!({})).as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_whole_meeting_through_the_commands() {
        let h = Harness::empty();
        let junior = h.ok("add_grade", json!({"name": "Junior", "rate": "60"}))["id"].clone();
        let senior = h.ok("add_grade", json!({"name": "Senior", "rate": "120"}))["id"].clone();

        assert!(h.ok("get_active_totals", json!({})).is_null());

        let m = h.ok(
            "start_meeting",
            json!({
                "name": "Weekly sync",
                "notes": "",
                "headcount": [{"gradeId": junior, "count": 3}, {"gradeId": senior, "count": 1}],
            }),
        );
        let id = m["id"].clone();
        assert_eq!(m["status"], "running");
        assert_eq!(m["burnCentsPerHour"], 30_000);

        let totals = h.ok("get_active_totals", json!({}));
        assert_eq!(totals["id"], id);
        assert_eq!(totals["status"], "running");
        assert!(totals["costCents"].as_i64().unwrap() >= 0);

        let m = h.ok(
            "adjust_headcount",
            json!({"id": id, "gradeId": senior, "delta": 1}),
        );
        assert_eq!(m["burnCentsPerHour"], 42_000);
        assert_eq!(h.ok("get_active_meeting", json!({}))["id"], id);

        let m = h.ok("pause_meeting", json!({"id": id}));
        assert_eq!(m["status"], "paused");
        let m = h.ok("resume_meeting", json!({"id": id}));
        assert_eq!(m["status"], "running");

        h.ok("set_notes", json!({"id": id, "notes": "decided to cancel"}));
        let m = h.ok("finish_meeting", json!({"id": id}));
        assert_eq!(m["status"], "finished");
        assert_eq!(m["notes"], "decided to cancel");

        assert!(h.ok("get_active_totals", json!({})).is_null());
        let details = h.ok("get_meeting", json!({"id": id}));
        let kinds: Vec<_> = details["timeline"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            kinds,
            [
                "started",
                "headcount",
                "headcount",
                "headcount",
                "paused",
                "resumed",
                "finished"
            ]
        );

        let home = h.ok("get_home_summary", json!({}));
        assert_eq!(home["finished"].as_array().unwrap().len(), 1);
        assert_eq!(home["finished"][0]["name"], "Weekly sync");
        assert!(home["active"].is_null());
        assert_eq!(home["totalCostCents"], home["finished"][0]["costCents"]);
    }

    #[test]
    fn meeting_errors_are_structured() {
        let h = Harness::empty();
        let err = h
            .invoke(
                "start_meeting",
                json!({"name": "x", "notes": "", "headcount": []}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "no_grades");

        let junior = h.ok("add_grade", json!({"name": "Junior", "rate": "60"}))["id"].clone();
        let err = h
            .invoke(
                "start_meeting",
                json!({"name": " ", "notes": "", "headcount": []}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "blank_meeting_name");

        let id = h.ok(
            "start_meeting",
            json!({"name": "x", "notes": "", "headcount": []}),
        )["id"]
            .clone();
        let err = h
            .invoke(
                "start_meeting",
                json!({"name": "y", "notes": "", "headcount": []}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "active_meeting_exists");
        let err = h
            .invoke(
                "adjust_headcount",
                json!({"id": id, "gradeId": junior, "delta": -1}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "negative_headcount");
        let err = h.invoke("resume_meeting", json!({"id": id})).unwrap_err();
        assert_eq!(err["kind"], "not_paused");
        let err = h
            .invoke(
                "get_meeting",
                json!({"id": "00000000-0000-0000-0000-000000000000"}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "meeting_not_found");
    }

    #[test]
    fn seeded_data_is_served_by_the_read_commands() {
        // 1h at $60 and 30 min at $120, both finished; plus a running meeting restored as paused
        let mut seed = meeting_core::Data::default();
        let junior = seed
            .add_grade("Junior", meeting_core::Cents(6_000))
            .unwrap()
            .id;
        let senior = seed
            .add_grade("Senior", meeting_core::Cents(12_000))
            .unwrap()
            .id;
        const MIN: i64 = 60_000;
        let a = seed.start_meeting("Monday", "", &[(junior, 1)], 0).unwrap();
        seed.meeting_mut(a).unwrap().finish(60 * MIN).unwrap();
        let b = seed
            .start_meeting("Tuesday", "", &[(senior, 1)], 1_000 * MIN)
            .unwrap();
        seed.meeting_mut(b).unwrap().finish(1_030 * MIN).unwrap();
        let c = seed
            .start_meeting("Left running", "", &[(junior, 1)], 2_000 * MIN)
            .unwrap();

        let store = MemoryStore::with(seed);
        let h = Harness::new(Service::load(Box::new(store)));

        let home = h.ok("get_home_summary", json!({}));
        assert_eq!(home["totalElapsedMs"], 90 * MIN);
        assert_eq!(home["totalCostCents"], 6_000 + 6_000);
        assert_eq!(home["finished"][0]["name"], "Tuesday", "newest first");
        assert_eq!(home["active"]["id"], json!(c));
        assert_eq!(home["active"]["status"], "paused", "restored as paused");

        let details = h.ok("get_meeting", json!({"id": b}));
        assert_eq!(details["grades"][1]["name"], "Senior");
        assert_eq!(details["grades"][1]["centsPerHour"], 12_000);
        assert!(h.ok("get_storage_error", json!({})).is_null());
    }

    #[test]
    fn corrupt_storage_is_surfaced_and_commands_refuse_to_change_anything() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let garbage = b"{ not json";
        std::fs::write(&path, garbage).unwrap();
        let h = Harness::new(Service::load(Box::new(JsonStore::new(&path))));

        let msg = h.ok("get_storage_error", json!({}));
        assert!(msg.as_str().unwrap().contains("data.json"), "{msg}");

        let err = h
            .invoke("add_grade", json!({"name": "Junior", "rate": "60"}))
            .unwrap_err();
        assert_eq!(err["kind"], "storage_unavailable");
        let err = h
            .invoke(
                "start_meeting",
                json!({"name": "x", "notes": "", "headcount": []}),
            )
            .unwrap_err();
        assert_eq!(err["kind"], "storage_unavailable");
        assert_eq!(h.ok("list_grades", json!({})), json!([]));
        assert_eq!(std::fs::read(&path).unwrap(), garbage);
    }
}
