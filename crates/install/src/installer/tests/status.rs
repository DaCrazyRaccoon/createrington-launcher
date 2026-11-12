use super::*;

#[test]
fn status_serialises_for_the_ui() {
    let status = InstallStatus {
        running: true,
        step: Some(Step::Minecraft),
        waiting: Some(Waiting::Modpack),
        cancellable: true,
        progress: ProgressSnapshot {
            done: 1,
            total: 2,
            files_done: 3,
            files_total: 4,
        },
    };
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#"{"running":true,"step":"minecraft","waiting":"modpack","cancellable":true,"progress":{"done":1,"total":2,"filesDone":3,"filesTotal":4}}"#
    );
    assert_eq!(
        serde_json::to_string(&Waiting::Launcher).unwrap(),
        r#""launcher""#
    );
    assert_eq!(serde_json::to_string(&idle(0, 0).waiting).unwrap(), "null");
    assert_eq!(serde_json::to_string(&Step::Loader).unwrap(), r#""loader""#);
    assert_eq!(serde_json::to_string(&Step::Verify).unwrap(), r#""verify""#);
    assert_eq!(serde_json::to_string(&Step::Pack).unwrap(), r#""pack""#);
    assert_eq!(serde_json::to_string(&Step::Remove).unwrap(), r#""remove""#);
}
