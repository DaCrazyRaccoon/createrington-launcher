use super::*;

#[tokio::test]
async fn a_remove_plan_tells_what_needs_the_file_and_what_only_the_file_needed() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-remove-plan").await;
    sodium_with_lithium(&installer, &modrinth).await;
    installer
        .adding()
        .content_install(&modrinth, "iris-v1", None, &[])
        .await
        .unwrap();
    let remove = installer
        .manage()
        .content_remove_plan("mods/lithium.jar")
        .await
        .unwrap();
    assert_eq!(remove.needed_by, ["mods/sodium.jar"]);
    assert_eq!(remove.only_needed, ["mods/iris.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/sodium.jar")
        .await
        .unwrap();
    assert!(remove.needed_by.is_empty());
    assert_eq!(remove.only_needed, ["mods/lithium.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/iris.jar")
        .await
        .unwrap();
    assert_eq!(
        remove.needed_by,
        ["mods/lithium.jar"],
        "sodium only works with iris, it does not need it"
    );
    assert!(remove.only_needed.is_empty());
    assert_eq!(
        installer
            .manage()
            .content_remove_plan("mods/create.jar")
            .await
            .unwrap(),
        RemovePlan::default()
    );
    let missing = installer
        .manage()
        .content_remove(&["mods/sodium.jar".to_owned(), "mods/gone.jar".to_owned()])
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    assert!(instance.join("mods/sodium.jar").exists());
}

#[tokio::test]
async fn removing_the_last_added_file_removes_the_record_of_what_was_added() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-remove-all").await;
    sodium_with_lithium(&installer, &modrinth).await;
    installer
        .adding()
        .content_install(&modrinth, "iris-v1", None, &[])
        .await
        .unwrap();

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_remove(&[
            "mods/sodium.jar".to_owned(),
            "mods/lithium.jar.disabled".to_owned(),
            "mods/iris.jar".to_owned(),
        ])
        .await
        .unwrap();
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join("mods/lithium.jar.disabled").exists());
    assert!(!instance.join("added.json").exists());
}
