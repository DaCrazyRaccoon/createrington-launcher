use std::{sync::Arc, time::Instant};

use launcher_api::ErrorCode;

use super::{log_failure, Auth, Renewal, Session, SignInStep, Steps};
use crate::{
    app::{self, Admitted, AppAnswer},
    error::{AuthError, StoreError},
    membership::{plain_uuid, Membership},
    minecraft::{self, Profile},
};

enum Current {
    Valid(String, Profile),
    RanOut(String),
    Nobody,
}

impl Auth {
    /// The access token for calls to the main app, renewed when it has run out. A Minecraft
    /// session that has run out meanwhile is renewed first, with the stored refresh token.
    /// `None` while there is no app session: nobody is signed in, the player is not a member,
    /// or the app could not be asked. A player who is not a member is asked about again at
    /// the next restore, not at every call. After a renewal that ended without a session the
    /// app is asked again only after a growing hold, or at the next restore; until then this
    /// is `None`. An error means the app refuses this build, or that the sign-in has run out
    /// and the player has to sign in again.
    pub async fn app_access_token(&self) -> Result<Option<String>, AuthError> {
        Ok(self.app_access().await?.map(|(token, _)| token))
    }

    pub(super) async fn app_access(&self) -> Result<Option<(String, String)>, AuthError> {
        if let Some(access) = self.valid_app_access().await {
            return Ok(Some(access));
        }
        if !self.may_ask_for_a_session().await {
            return Ok(None);
        }
        let _flow = self.flow.lock().await;
        if let Some(access) = self.valid_app_access().await {
            return Ok(Some(access));
        }
        if !self.may_ask_for_a_session().await {
            return Ok(None);
        }
        let current = match self.session.read().await.as_ref() {
            Some(session) if session.is_valid() => {
                Current::Valid(session.access_token.clone(), session.profile.clone())
            }
            Some(session) => Current::RanOut(session.owner()),
            None => match self.active_uuid() {
                Some(uuid) => Current::RanOut(uuid),
                None => Current::Nobody,
            },
        };
        let renewed = match current {
            Current::Nobody => return Ok(None),
            Current::Valid(minecraft_token, profile) => {
                let app = self.join_app(&minecraft_token, &profile).await;
                self.attach_app(&profile.uuid, app).await.map(Some)
            }
            Current::RanOut(uuid) => {
                log::info!("the Minecraft session has run out, renewing it before the app session");
                let _steps = Steps(&self.step);
                let renewed = self.renew_account(&uuid).await;
                if renewed.is_err() {
                    self.hold_renewals(&uuid).await;
                }
                renewed
            }
        };
        match renewed {
            Ok(Some(_)) => Ok(self.valid_app_access().await),
            Ok(None) => {
                log::info!("the Minecraft session could not be renewed, a new sign-in is needed");
                Err(AuthError::SessionExpired)
            }
            Err(AuthError::AppUnavailable) => Ok(None),
            Err(error) => {
                log_failure("app session renewal", &error);
                Err(error)
            }
        }
    }

    async fn hold_renewals(&self, uuid: &str) {
        let uuid = plain_uuid(uuid);
        let mut session = self.session.write().await;
        match session.as_mut().filter(|session| session.owner() == uuid) {
            Some(session) => hold_renewal(&mut session.renewal),
            None => hold_renewal(self.roster().held.entry(uuid).or_default()),
        }
    }

    async fn may_ask_for_a_session(&self) -> bool {
        match self.session.read().await.as_ref() {
            Some(session) => {
                !matches!(
                    session.profile.membership,
                    Membership::NotAMember | Membership::Banned
                ) && !session.renewal.is_held()
            }
            None => {
                let roster = self.roster();
                roster
                    .list
                    .active
                    .as_ref()
                    .is_some_and(|active| !roster.held.get(active).is_some_and(Renewal::is_held))
            }
        }
    }

    pub(super) async fn remember(&self, uuid: &str, membership: Membership) {
        if !membership.is_definite() {
            return;
        }
        let uuid = uuid.to_owned();
        let store = Arc::clone(&self.membership_store);
        let result = tokio::task::spawn_blocking(move || store.remember(&uuid, membership))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)));
        if let Err(error) = result.and_then(|saved| saved) {
            log::warn!("the membership could not be remembered: {error}");
        }
    }

    pub(super) async fn remembered(&self, uuid: &str) -> Option<Membership> {
        let uuid = uuid.to_owned();
        let store = Arc::clone(&self.membership_store);
        let result = tokio::task::spawn_blocking(move || store.remembered(&uuid))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)));
        match result.and_then(|loaded| loaded) {
            Ok(remembered) => remembered,
            Err(error) => {
                log::warn!("the remembered membership could not be read: {error}");
                None
            }
        }
    }

    pub(super) async fn valid_app_access(&self) -> Option<(String, String)> {
        let session = self.session.read().await;
        let session = session.as_ref()?;
        session
            .app
            .as_ref()
            .filter(|app| app.is_valid())
            .map(|app| (app.access_token.clone(), session.owner()))
    }

    pub(super) async fn open_session(
        &self,
        access_token: String,
        expires_at: Instant,
        mut profile: Profile,
    ) -> Result<Session, AuthError> {
        self.reach(SignInStep::Membership);
        let admitted = self.join_app(&access_token, &profile).await?;
        profile.membership = admitted.membership;
        profile.app_reachable = admitted.reachable;
        Ok(Session {
            profile,
            access_token,
            expires_at,
            app: admitted.access,
            renewal: Renewal::after(admitted.reachable),
        })
    }

    /// Asks the app once more for the session it did not give, whatever hold the last failed
    /// renewal left. The player asked for it, so the hold starts over from its shortest when
    /// this fails too: the app coming back is noticed sooner, and each Try again is one request.
    pub(super) async fn resume(&self) -> Result<Option<Profile>, AuthError> {
        let (minecraft_token, profile) = {
            let mut session = self.session.write().await;
            let Some(session) = session
                .as_mut()
                .filter(|session| session.is_valid() && !session.profile.offline)
            else {
                return Ok(None);
            };
            if session.app.is_some() {
                return Ok(Some(session.profile.clone()));
            }
            session.renewal.answered();
            (session.access_token.clone(), session.profile.clone())
        };
        self.reach(SignInStep::Membership);
        let app = self.join_app(&minecraft_token, &profile).await;
        self.attach_app(&profile.uuid, app).await.map(Some)
    }

    pub(super) async fn attach_app(
        &self,
        uuid: &str,
        app: Result<Admitted, AuthError>,
    ) -> Result<Profile, AuthError> {
        let uuid = plain_uuid(uuid);
        match app {
            Ok(admitted) => {
                let profile = {
                    let mut session = self.session.write().await;
                    let session = session
                        .as_mut()
                        .filter(|session| session.owner() == uuid)
                        .ok_or(AuthError::SessionExpired)?;
                    session.profile.membership = admitted.membership;
                    session.profile.app_reachable = admitted.reachable;
                    session.app = admitted.access;
                    if admitted.reachable {
                        session.renewal.answered();
                    } else {
                        hold_renewal(&mut session.renewal);
                    }
                    session.profile.clone()
                };
                self.publish(Some(profile.membership));
                Ok(profile)
            }
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.run_out(&uuid).await?;
                } else if let Some(session) = self
                    .session
                    .write()
                    .await
                    .as_mut()
                    .filter(|session| session.owner() == uuid)
                {
                    hold_renewal(&mut session.renewal);
                }
                Err(error)
            }
        }
    }

    /// Asks the app about the player and keeps what it answered. While the app cannot be asked, the player keeps the verdict `profile` carries, else starts from the one remembered for the account, else as `Member` when the app gave them a session before, and anyone else as `Unknown`.
    async fn join_app(
        &self,
        minecraft_token: &str,
        profile: &Profile,
    ) -> Result<Admitted, AuthError> {
        let stored = self
            .with_store(&self.vault.app(&profile.uuid), |store| store.load())
            .await?
            .and_then(|entry| app::refresh_token_of(&entry, &profile.uuid));
        let remembered = if profile.membership.is_definite() {
            profile.membership
        } else {
            match self.remembered(&profile.uuid).await {
                Some(remembered) => remembered,
                None if stored.is_some() => Membership::Member,
                None => Membership::Unknown,
            }
        };
        let answer = match stored {
            Some(refresh_token) => match self.api.refresh(&refresh_token).await {
                Err(error) if error.code() == Some(ErrorCode::InvalidRefreshToken) => {
                    self.prove_identity(minecraft_token, profile).await?
                }
                result => result.into(),
            },
            None => self.prove_identity(minecraft_token, profile).await?,
        };
        if let AppAnswer::Member(session) = &answer {
            if !app::same_player(&session.player.minecraft_uuid, &profile.uuid) {
                log::error!("the app answered with the session of another player");
                return Err(AuthError::AppUnavailable);
            }
        }

        let admitted = app::admit(answer, remembered)?;
        match &admitted.access {
            Some(access) => {
                let entry = app::bind(&profile.uuid, &access.refresh_token);
                self.with_store(&self.vault.app(&profile.uuid), move |store| {
                    store.save(&entry)
                })
                .await?;
                log::info!("app session started for {}", profile.name);
            }
            None if admitted.membership.is_definite() => log::info!(
                "{} is let in without an app session ({:?})",
                profile.name,
                admitted.membership
            ),
            None => log::warn!(
                "{} is let in without an app session, the app gave no answer",
                profile.name
            ),
        }
        self.remember(&profile.uuid, admitted.membership).await;
        Ok(admitted)
    }

    async fn prove_identity(
        &self,
        minecraft_token: &str,
        profile: &Profile,
    ) -> Result<AppAnswer, AuthError> {
        let challenge = match self.api.challenge().await {
            Ok(challenge) => challenge,
            Err(error) => return Ok(error.into()),
        };
        let joined = minecraft::join(
            &self.http,
            &self.services.minecraft_join,
            minecraft_token,
            &profile.uuid,
            &challenge.server_id,
        )
        .await;
        match joined {
            Ok(()) => {}
            Err(error @ (AuthError::MultiplayerDisabled | AuthError::MultiplayerBanned)) => {
                return Err(error);
            }
            Err(error) => {
                log::warn!(
                    "could not join the app's challenge at Mojang: {}",
                    error.detail()
                );
                return Ok(AppAnswer::Unavailable);
            }
        }
        Ok(self
            .api
            .verify(&profile.name, &challenge.server_id)
            .await
            .into())
    }

    pub(super) async fn end_app_session(&self, uuid: &str) {
        let stored = self
            .with_store(&self.vault.app(uuid), |store| store.load())
            .await;
        let Ok(Some(entry)) = stored else {
            return;
        };
        let Some(refresh_token) = app::refresh_token_in(&entry) else {
            return;
        };
        if let Err(error) = self.api.logout(refresh_token).await {
            log::warn!("could not end the app session: {error}");
        }
    }
}

fn hold_renewal(renewal: &mut Renewal) {
    let hold = renewal.failed();
    log::info!(
        "the app gave no session, not asking again for {} s",
        hold.as_secs()
    );
}
