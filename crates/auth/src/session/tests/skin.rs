use super::*;

const WEARS_NEW: &str = r#"{"id":"abc","name":"Steve","skins":[{"id":"1","state":"ACTIVE","url":"http://textures.minecraft.net/texture/beef","variant":"SLIM"}]}"#;

fn steve_wearing_new() -> Profile {
    Profile {
        skin_url: Some("https://textures.minecraft.net/texture/beef".into()),
        skin_texture: Some("beef".into()),
        skin_variant: SkinVariant::Slim,
        ..steve()
    }
}

#[tokio::test]
async fn a_changed_skin_is_on_the_profile_and_in_the_list_of_accounts() {
    let (server, asked) = app_answering(vec![(200, WEARS_NEW)]).await;
    let accounts = MemoryAccounts::listing(&[steve()]);
    let auth = Setup::steve()
        .accounts(accounts.clone())
        .services(&server)
        .signed_in()
        .auth();

    let profile = auth.change_skin(b"png", SkinVariant::Slim).await.unwrap();

    assert_eq!(profile, steve_wearing_new());
    assert_eq!(auth.profile().await, Some(steve_wearing_new()));
    assert_eq!(
        lines_of(&asked),
        ["post /minecraft/profile/skins http/1.1 as minecraft-token"]
    );
    assert_eq!(
        accounts.saved().accounts,
        [Account::from(&steve_wearing_new())]
    );
}

#[tokio::test]
async fn an_answer_without_the_profile_is_followed_by_reading_it() {
    let (server, asked) = app_answering(vec![(200, ""), (200, WEARS_NEW)]).await;
    let auth = Setup::steve().services(&server).signed_in().auth();

    let profile = auth.change_skin(b"png", SkinVariant::Slim).await.unwrap();

    assert_eq!(profile, steve_wearing_new());
    assert_eq!(
        paths(&asked),
        ["post /minecraft/profile/skins", "get /minecraft/profile"]
    );
}

#[tokio::test]
async fn a_skin_minecraft_does_not_take_leaves_the_profile_as_it_was() {
    let (server, _asked) = app_answering(vec![(400, r#"{"errorMessage":"bad"}"#)]).await;
    let auth = Setup::steve().services(&server).signed_in().auth();

    let error = auth
        .change_skin(b"not a skin", SkinVariant::Classic)
        .await
        .unwrap_err();

    assert!(matches!(error, AuthError::SkinRefused), "{error:?}");
    assert_eq!(auth.profile().await, Some(steve()));
}

#[tokio::test]
async fn a_skin_changed_too_often_says_so() {
    let (server, _asked) = app_answering(vec![(429, "")]).await;
    let auth = Setup::steve().services(&server).signed_in().auth();

    let error = auth
        .change_skin(b"png", SkinVariant::Classic)
        .await
        .unwrap_err();

    assert!(matches!(error, AuthError::SkinTooOften), "{error:?}");
}

#[tokio::test]
async fn nobody_signed_in_has_no_skin_to_change() {
    let auth = Setup::nobody().auth();

    let error = auth
        .change_skin(b"png", SkinVariant::Classic)
        .await
        .unwrap_err();

    assert!(matches!(error, AuthError::SessionExpired), "{error:?}");
}
