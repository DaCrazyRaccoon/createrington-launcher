use super::*;

async fn steps_during<T>(
    auth: &Auth,
    run: impl Future<Output = T>,
) -> (T, Vec<Option<SignInStep>>) {
    let mut steps = auth.step.subscribe();
    let mut seen = Vec::new();
    tokio::pin!(run);
    loop {
        tokio::select! {
            biased;
            _ = steps.changed() => seen.push(*steps.borrow_and_update()),
            result = &mut run => {
                if steps.has_changed().unwrap() {
                    seen.push(*steps.borrow_and_update());
                }
                return (result, seen);
            }
        }
    }
}

#[tokio::test]
async fn restore_that_asks_nobody_reports_no_step() {
    let signed_out = Setup::nobody().auth();
    let (profile, steps) = steps_during(&signed_out, signed_out.restore()).await;
    assert_eq!(profile.unwrap(), None);
    assert_eq!(steps, []);

    let signed_in = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::default(),
        )
        .signed_in()
        .auth();
    let (profile, steps) = steps_during(&signed_in, signed_in.restore()).await;
    assert_eq!(profile.unwrap(), Some(steve()));
    assert_eq!(steps, []);
}

#[tokio::test]
async fn restore_that_only_asks_the_app_reports_the_membership_step() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store, app_store)
        .signed_in()
        .without_app_session()
        .auth();

    let (profile, steps) = steps_during(&auth, auth.restore()).await;

    assert!(profile.unwrap().is_some());
    assert_eq!(steps, [Some(SignInStep::Membership), None]);
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn restore_the_app_does_not_answer_leaves_no_step_behind() {
    let store = MemoryStore::holding("refresh-token");
    let auth = Setup::steve()
        .tokens(store, MemoryStore::default())
        .signed_in_as(steve_as(Membership::Unknown))
        .without_app_session()
        .auth();

    let (result, steps) = steps_during(&auth, auth.restore()).await;

    assert_eq!(result.unwrap(), Some(steve_offline(Membership::Unknown)));
    assert_eq!(steps, [Some(SignInStep::Membership), None]);
}

#[tokio::test]
async fn sign_in_reports_no_step_while_the_browser_is_open() {
    let auth = Arc::new(Setup::nobody().auth());
    let (flow, _) = waiting_sign_in(&auth).await;
    assert_eq!(auth.step(), None);

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    assert_eq!(auth.step(), None);
}

#[test]
fn steps_are_named_for_the_ui_in_kebab_case() {
    let names = [
        (SignInStep::Microsoft, "microsoft"),
        (SignInStep::XboxLive, "xbox-live"),
        (SignInStep::Xsts, "xsts"),
        (SignInStep::Minecraft, "minecraft"),
        (SignInStep::Profile, "profile"),
        (SignInStep::Membership, "membership"),
    ];
    for (step, name) in names {
        assert_eq!(serde_json::to_string(&step).unwrap(), format!("\"{name}\""));
    }
}
