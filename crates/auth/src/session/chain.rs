use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{Auth, Session, SignInStep};
use crate::{
    error::{AuthError, XstsError},
    kept::{self, Kept},
    membership::plain_uuid,
    minecraft::{self, MinecraftToken, Profile},
    store::TokenStore,
    xbox::{self, UserToken, XstsToken},
};

const KEPT_MARGIN: Duration = Duration::from_secs(10 * 60);

pub(super) struct Chain {
    user: UserToken,
    xsts: XstsToken,
    minecraft: MinecraftToken,
}

impl Auth {
    pub(super) async fn kept_session(
        &self,
        uuid: &str,
    ) -> Result<Option<(MinecraftToken, Profile)>, AuthError> {
        if let Some(minecraft) = self.kept(&self.vault.minecraft(uuid)).await {
            self.reach(SignInStep::Profile);
            let profile = minecraft::profile(
                &self.http,
                &self.services.minecraft_profile,
                &minecraft.token,
            )
            .await;
            match profile {
                Ok(profile) if is_owned_by(&profile, uuid) => {
                    log::info!(
                        "signed in with the kept Minecraft token, only the profile was asked for"
                    );
                    let token = MinecraftToken {
                        access_token: minecraft.token,
                        lifetime: minecraft.left,
                    };
                    return Ok(Some((token, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => {
                    log::info!("the kept Minecraft token was refused, trying the one before it");
                    self.drop_kept(&self.vault.minecraft(uuid)).await;
                }
                Err(error) => return Err(error),
            }
        }
        if let Some(Kept {
            token,
            user_hash: Some(user_hash),
            left,
        }) = self.kept(&self.vault.xsts(uuid)).await
        {
            let xsts = XstsToken {
                token,
                user_hash,
                lifetime: left,
            };
            match self.with_xsts(&xsts).await {
                Ok((minecraft, profile)) if is_owned_by(&profile, uuid) => {
                    log::info!("signed in with the kept XSTS token");
                    return Ok(Some((minecraft, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => self.drop_kept(&self.vault.xsts(uuid)).await,
                Err(error) => return Err(error),
            }
        }
        if let Some(user) = self.kept(&self.vault.xbox(uuid)).await {
            match self.with_user_token(&user.token).await {
                Ok((xsts, minecraft, profile)) if is_owned_by(&profile, uuid) => {
                    log::info!("signed in with the kept Xbox Live token");
                    self.keep_xsts(uuid, &xsts).await;
                    return Ok(Some((minecraft, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => self.drop_kept(&self.vault.xbox(uuid)).await,
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }

    async fn kept(&self, store: &Arc<dyn TokenStore>) -> Option<Kept> {
        let entry = match self.with_store(store, |store| store.load()).await {
            Ok(entry) => entry?,
            Err(error) => {
                log::warn!("a kept sign-in token could not be read: {}", error.detail());
                return None;
            }
        };
        kept::read(&entry).filter(|kept| kept.left > KEPT_MARGIN)
    }

    async fn keep(
        &self,
        store: &Arc<dyn TokenStore>,
        token: &str,
        user_hash: Option<&str>,
        lifetime: Duration,
    ) {
        let Some(entry) = kept::entry(token, user_hash, lifetime) else {
            return;
        };
        if let Err(error) = self
            .with_store(store, move |store| store.save(&entry))
            .await
        {
            log::warn!("a sign-in token could not be kept: {}", error.detail());
        }
    }

    async fn keep_xbox(&self, uuid: &str, user: &UserToken) {
        let store = self.vault.xbox(uuid);
        self.keep(&store, &user.token, None, user.lifetime).await;
    }

    async fn keep_xsts(&self, uuid: &str, xsts: &XstsToken) {
        let store = self.vault.xsts(uuid);
        self.keep(&store, &xsts.token, Some(&xsts.user_hash), xsts.lifetime)
            .await;
    }

    async fn keep_minecraft(&self, uuid: &str, minecraft: &MinecraftToken) {
        let store = self.vault.minecraft(uuid);
        self.keep(&store, &minecraft.access_token, None, minecraft.lifetime)
            .await;
    }

    async fn drop_kept(&self, store: &Arc<dyn TokenStore>) {
        if let Err(error) = self.with_store(store, |store| store.clear()).await {
            log::warn!(
                "a refused sign-in token could not be removed: {}",
                error.detail()
            );
        }
    }

    async fn drop_kept_chain(
        &self,
        uuid: &str,
    ) -> Result<Option<(MinecraftToken, Profile)>, AuthError> {
        log::warn!("the kept sign-in tokens answered for another player, dropping them");
        for store in [
            self.vault.minecraft(uuid),
            self.vault.xsts(uuid),
            self.vault.xbox(uuid),
        ] {
            self.drop_kept(&store).await;
        }
        Ok(None)
    }

    pub(super) async fn derive_session(&self, microsoft_token: &str) -> Result<Session, AuthError> {
        let (minecraft, profile) = self.minecraft_session(microsoft_token).await?;
        self.admit(minecraft, profile).await
    }

    pub(super) async fn derive_unkept_session(
        &self,
        microsoft_token: &str,
    ) -> Result<(Session, Chain), AuthError> {
        let (chain, profile) = self.chain(microsoft_token).await?;
        let expires_at = Instant::now() + chain.minecraft.lifetime;
        let access_token = chain.minecraft.access_token.clone();
        let session = self.open_session(access_token, expires_at, profile).await?;
        Ok((session, chain))
    }

    pub(super) async fn keep_chain(&self, uuid: &str, chain: &Chain) {
        self.keep_xbox(uuid, &chain.user).await;
        self.keep_xsts(uuid, &chain.xsts).await;
        self.keep_minecraft(uuid, &chain.minecraft).await;
    }

    pub(super) async fn minecraft_session(
        &self,
        microsoft_token: &str,
    ) -> Result<(MinecraftToken, Profile), AuthError> {
        let (chain, profile) = self.chain(microsoft_token).await?;
        self.keep_xbox(&profile.uuid, &chain.user).await;
        self.keep_xsts(&profile.uuid, &chain.xsts).await;
        Ok((chain.minecraft, profile))
    }

    async fn chain(&self, microsoft_token: &str) -> Result<(Chain, Profile), AuthError> {
        self.reach(SignInStep::XboxLive);
        let user =
            xbox::authenticate(&self.http, &self.services.xbox_user, microsoft_token).await?;
        let (xsts, minecraft, profile) = self.with_user_token(&user.token).await?;
        let chain = Chain {
            user,
            xsts,
            minecraft,
        };
        Ok((chain, profile))
    }

    async fn with_user_token(
        &self,
        user_token: &str,
    ) -> Result<(XstsToken, MinecraftToken, Profile), AuthError> {
        self.reach(SignInStep::Xsts);
        let xsts = xbox::authorize(&self.http, &self.services.xbox_xsts, user_token).await?;
        let (minecraft, profile) = self.with_xsts(&xsts).await?;
        Ok((xsts, minecraft, profile))
    }

    async fn with_xsts(&self, xsts: &XstsToken) -> Result<(MinecraftToken, Profile), AuthError> {
        self.reach(SignInStep::Minecraft);
        let minecraft = minecraft::login(&self.http, &self.services.minecraft_login, xsts).await?;
        self.reach(SignInStep::Profile);
        let profile = minecraft::profile(
            &self.http,
            &self.services.minecraft_profile,
            &minecraft.access_token,
        )
        .await?;
        Ok((minecraft, profile))
    }

    pub(super) async fn admit(
        &self,
        minecraft: MinecraftToken,
        profile: Profile,
    ) -> Result<Session, AuthError> {
        self.keep_minecraft(&profile.uuid, &minecraft).await;
        let expires_at = Instant::now() + minecraft.lifetime;
        self.open_session(minecraft.access_token, expires_at, profile)
            .await
    }
}

fn is_owned_by(profile: &Profile, uuid: &str) -> bool {
    plain_uuid(&profile.uuid) == plain_uuid(uuid)
}

fn is_refusal(error: &AuthError) -> bool {
    matches!(
        error,
        AuthError::Service {
            status: 401 | 403,
            ..
        } | AuthError::Xsts(XstsError::Other(_))
    )
}
